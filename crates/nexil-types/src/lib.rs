//! Name resolution and type checking for Kryth.
//!
//! This is the first pass that reads the tree as a program rather than as
//! syntax. It answers three questions:
//!
//! 1. does every name refer to something that exists;
//! 2. does every expression have a type, and do the types agree where the
//!    specification says they must;
//! 3. does a function body produce the type its signature promised.
//!
//! What it does **not** do yet, and says so rather than guessing:
//!
//! - generics, traits and `impl` coherence;
//! - `match` exhaustiveness — arm types are checked, coverage is not;
//! - ownership, borrows and moves (that is the next pass, not this one);
//! - `?`, which needs `Result` and `Option` from the standard library.
//!
//! ## The `Unknown` type
//!
//! The standard library is not described to this crate, so `import`ed names
//! have no signature. A name introduced by an import is given [`Ty::Unknown`],
//! which is compatible with every other type and silences the checks it touches.
//! That keeps `println("hello")` from being reported as an error while the
//! library is still being designed. It is a deliberate hole, not an accident:
//! once `std.io` exists, imports resolve to real signatures and the hole closes.

use std::collections::{HashMap, HashSet};

use nexil_ast::{
    BinaryOp, Block, Expr, ExprKind, Function, ItemKind, Literal, MatchArm, Pattern, PatternKind,
    Program, Stmt, Type, TypeKind, UnaryOp,
};
use nexil_diag::{Diagnostic, Span};

/// A type the checker can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    /// `Int`, `Int8` … `Int64`, `UInt` … `UInt64`, `IntPtr`, `UIntPtr`.
    Integer(String),
    /// `Float32`, `Float64`.
    Float(String),
    /// `Bool`
    Bool,
    /// `Char`
    Char,
    /// `String`
    String,
    /// `Unit`
    Unit,
    /// A struct or enum declared in this program.
    Named(String),
    /// Not known: an import, a `?`, a borrow. Compatible with everything.
    Unknown,
}

impl Ty {
    /// The name a user would write.
    pub fn name(&self) -> String {
        match self {
            Ty::Integer(name) | Ty::Float(name) => name.clone(),
            Ty::Bool => "Bool".to_string(),
            Ty::Char => "Char".to_string(),
            Ty::String => "String".to_string(),
            Ty::Unit => "Unit".to_string(),
            Ty::Named(name) => name.clone(),
            Ty::Unknown => "an unknown type".to_string(),
        }
    }

    fn is_numeric(&self) -> bool {
        matches!(self, Ty::Integer(_) | Ty::Float(_))
    }

    /// Two types agree when they are equal, or when either is `Unknown`.
    fn compatible(&self, other: &Ty) -> bool {
        self == other || matches!(self, Ty::Unknown) || matches!(other, Ty::Unknown)
    }
}

/// A callable's parameter list and result.
#[derive(Debug, Clone)]
struct Signature {
    params: Vec<(String, Ty)>,
    /// How many leading parameters have no default. A call may supply fewer
    /// arguments than `params.len()`, but never fewer than this.
    required: usize,
    returns: Ty,
}

/// Checks one program.
pub struct Checker<'ast> {
    program: &'ast Program,
    functions: HashMap<String, Signature>,
    structs: HashMap<String, HashMap<String, Ty>>,
    enums: HashMap<String, Vec<String>>,
    constants: HashMap<String, Ty>,
    methods: HashMap<(String, String), Signature>,
    imported: HashSet<String>,
    locals: Vec<HashMap<String, Ty>>,
    diagnostics: Vec<Diagnostic>,
}

/// Resolves names and checks types. Returns every diagnostic, in source order.
pub fn check(program: &Program) -> Vec<Diagnostic> {
    let mut checker = Checker::new(program);
    checker.run();
    checker.diagnostics
}

impl<'ast> Checker<'ast> {
    fn new(program: &'ast Program) -> Self {
        Self {
            program,
            functions: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            constants: HashMap::new(),
            methods: HashMap::new(),
            imported: HashSet::new(),
            locals: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn run(&mut self) {
        self.collect();
        self.check_constants();
        for item in &self.program.items {
            match &item.kind {
                ItemKind::Function(function) => self.check_function(function, None),
                ItemKind::Impl(block) => {
                    let target = match &block.target.kind {
                        TypeKind::Path(path, _) if path.segments.len() == 1 => {
                            Some(path.segments[0].name.clone())
                        }
                        _ => None,
                    };
                    for function in &block.items {
                        self.check_function(function, target.as_deref());
                    }
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------- collection

    fn collect(&mut self) {
        for item in &self.program.items {
            match &item.kind {
                ItemKind::Function(function) => {
                    let name = function.name.name.clone();
                    self.functions.insert(name, self.signature(function));
                }
                ItemKind::Struct(definition) => {
                    let mut fields = HashMap::new();
                    for field in &definition.fields {
                        fields.insert(field.name.name.clone(), self.resolve_type(&field.ty));
                    }
                    self.structs.insert(definition.name.name.clone(), fields);
                }
                ItemKind::Enum(definition) => {
                    let variants = definition
                        .variants
                        .iter()
                        .map(|variant| variant.name.name.clone())
                        .collect();
                    self.enums.insert(definition.name.name.clone(), variants);
                }
                ItemKind::Const(constant) => {
                    let ty = match &constant.ty {
                        Some(ty) => self.resolve_type(ty),
                        None => Ty::Unknown,
                    };
                    self.constants.insert(constant.name.name.clone(), ty);
                }
                ItemKind::Impl(block) => {
                    let target = match &block.target.kind {
                        TypeKind::Path(path, _) if path.segments.len() == 1 => {
                            path.segments[0].name.clone()
                        }
                        _ => continue,
                    };
                    for function in &block.items {
                        let signature = self.signature(function);
                        self.methods
                            .insert((target.clone(), function.name.name.clone()), signature);
                    }
                }
                ItemKind::Import(import) => {
                    for name in &import.items {
                        self.imported.insert(name.name.clone());
                    }
                    if let Some(alias) = &import.alias {
                        self.imported.insert(alias.name.clone());
                    }
                }
            }
        }
    }

    fn signature(&self, function: &Function) -> Signature {
        let params = function
            .params
            .iter()
            .map(|param| {
                let ty = match &param.ty {
                    Some(ty) => self.resolve_type(ty),
                    None => Ty::Unknown,
                };
                (param.name.name.clone(), ty)
            })
            .collect();
        let returns = match &function.return_type {
            Some(ty) => self.resolve_type(ty),
            None => Ty::Unit,
        };
        let required = function
            .params
            .iter()
            .take_while(|param| param.default.is_none())
            .count();
        Signature {
            params,
            required,
            returns,
        }
    }

    fn resolve_type(&self, ty: &Type) -> Ty {
        match &ty.kind {
            TypeKind::Path(path, _) => match path.segments.last() {
                Some(segment) => {
                    primitive(&segment.name).unwrap_or_else(|| Ty::Named(segment.name.clone()))
                }
                None => Ty::Unknown,
            },
            TypeKind::Reference { inner, .. } => self.resolve_type(inner),
            TypeKind::Tuple(_) | TypeKind::Array { .. } | TypeKind::Function { .. } => Ty::Unknown,
            TypeKind::Unit => Ty::Unit,
        }
    }

    /// A constant's initialiser is checked like any other expression, against
    /// its annotation when it has one.
    fn check_constants(&mut self) {
        let items: Vec<_> = self
            .program
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Const(constant) => Some(constant.clone()),
                _ => None,
            })
            .collect();

        for constant in items {
            self.locals.push(HashMap::new());
            let found = self.check_expr(&constant.value);
            if let Some(ty) = &constant.ty {
                let declared = self.resolve_type(ty);
                self.expect(constant.value.span, &declared, &found);
            }
            self.locals.pop();
        }
    }

    // --------------------------------------------------------------- reporting

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::error(message).at(span));
    }

    fn mismatch(&mut self, span: Span, expected: &Ty, found: &Ty) {
        self.error(
            span,
            format!("expected {}, found {}", expected.name(), found.name()),
        );
    }

    /// Checks that `found` is acceptable where `expected` is required.
    fn expect(&mut self, span: Span, expected: &Ty, found: &Ty) {
        if !expected.compatible(found) {
            let (expected, found) = (expected.clone(), found.clone());
            self.mismatch(span, &expected, &found);
        }
    }

    // -------------------------------------------------------------- functions

    fn check_function(&mut self, function: &Function, receiver: Option<&str>) {
        let Some(body) = &function.body else {
            return;
        };
        let returns = match &function.return_type {
            Some(ty) => self.resolve_type(ty),
            None => Ty::Unit,
        };

        self.locals.push(HashMap::new());
        let receiver_ty = receiver.map(|target| Ty::Named(target.to_string()));

        for param in &function.params {
            let ty = match &param.ty {
                Some(ty) => self.resolve_type(ty),
                // A receiver's type is the impl target, and nothing else has an
                // unannotated parameter.
                None => receiver_ty.clone().unwrap_or(Ty::Unknown),
            };
            if let Some(default) = &param.default {
                let found = self.check_expr(default);
                self.expect(default.span, &ty, &found);
            }
            self.bind(&param.name.name, ty);
        }

        let found = self.check_block(body);
        self.expect(body.span, &returns, &found);
        self.locals.pop();
    }

    fn bind(&mut self, name: &str, ty: Ty) {
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name.to_string(), ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Ty> {
        self.locals.iter().rev().find_map(|scope| scope.get(name))
    }

    // ---------------------------------------------------------------- blocks

    fn check_block(&mut self, block: &Block) -> Ty {
        self.locals.push(HashMap::new());
        for statement in &block.statements {
            self.check_statement(statement);
        }
        let result = match &block.tail {
            Some(tail) => self.check_expr(tail),
            None => Ty::Unit,
        };
        self.locals.pop();
        result
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Let(binding) | Stmt::Var(binding) => {
                let value = self.check_expr(&binding.value);
                let declared = match &binding.ty {
                    Some(ty) => {
                        let declared = self.resolve_type(ty);
                        self.expect(binding.value.span, &declared, &value);
                        declared
                    }
                    None => value,
                };
                self.bind_pattern(&binding.pattern, declared);
            }
            Stmt::Assign(assignment) => {
                let target = self.check_expr(&assignment.target);
                let value = self.check_expr(&assignment.value);
                self.expect(assignment.value.span, &target, &value);
            }
            Stmt::Expr(expression) => {
                self.check_expr(expression);
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &Pattern, ty: Ty) {
        match &pattern.kind {
            PatternKind::Binding(name) => self.bind(&name.name, ty),
            PatternKind::Wildcard => {}
            _ => {}
        }
    }

    // ----------------------------------------------------------- expressions

    fn check_expr(&mut self, expression: &Expr) -> Ty {
        match &expression.kind {
            ExprKind::Int(_) => Ty::Integer("Int".to_string()),
            ExprKind::Float(_) => Ty::Float("Float64".to_string()),
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Str(_) => Ty::String,
            ExprKind::Char(_) => Ty::Char,
            ExprKind::Unit => Ty::Unit,

            ExprKind::Path(path) => self.check_path(path, expression.span),

            ExprKind::Call { callee, arguments } => {
                self.check_call(callee, arguments, expression.span)
            }

            ExprKind::Binary {
                operator,
                left,
                right,
            } => self.check_binary(*operator, left, right),

            ExprKind::Unary { operator, operand } => {
                let operand_ty = self.check_expr(operand);
                match operator {
                    UnaryOp::Negate => {
                        if !operand_ty.is_numeric() && operand_ty != Ty::Unknown {
                            let span = operand.span;
                            let found = operand_ty.name();
                            self.error(span, format!("`-` needs a number, found {found}"));
                        }
                        operand_ty
                    }
                    UnaryOp::Not => {
                        self.expect(operand.span, &Ty::Bool, &operand_ty);
                        Ty::Bool
                    }
                    // Borrows are checked by the ownership pass, not here.
                    UnaryOp::Deref | UnaryOp::Ref | UnaryOp::RefMut => Ty::Unknown,
                }
            }

            ExprKind::Field { base, name } => {
                let base_ty = self.check_expr(base);
                self.field_type(&base_ty, &name.name, expression.span)
            }

            ExprKind::Index { base, index } => {
                let base_ty = self.check_expr(base);
                let index_ty = self.check_expr(index);
                if !index_ty.is_numeric() && index_ty != Ty::Unknown {
                    self.error(index.span, "an index must be an integer");
                }
                // Element types arrive with the collection types.
                let _ = base_ty;
                Ty::Unknown
            }

            ExprKind::Range { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    let ty = self.check_expr(bound);
                    if !ty.is_numeric() && ty != Ty::Unknown {
                        self.error(bound.span, "a range bound must be a number");
                    }
                }
                Ty::Unknown
            }

            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                let condition_ty = self.check_expr(condition);
                self.expect(condition.span, &Ty::Bool, &condition_ty);

                let then_ty = self.check_block(then_block);
                match else_branch {
                    Some(branch) => {
                        let else_ty = self.check_expr(branch);
                        if !then_ty.compatible(&else_ty) {
                            let span = branch.span;
                            self.mismatch(span, &then_ty, &else_ty);
                        }
                        then_ty
                    }
                    // `if` without `else` has no value.
                    None => Ty::Unit,
                }
            }

            ExprKind::Match { scrutinee, arms } => {
                let scrutinee_ty = self.check_expr(scrutinee);
                self.check_match_arms(arms, &scrutinee_ty)
            }

            ExprKind::For {
                pattern,
                iterable,
                body,
            } => {
                self.check_expr(iterable);
                // Element types arrive with the collection types.
                self.locals.push(HashMap::new());
                self.bind_pattern(pattern, Ty::Unknown);
                self.check_block(body);
                self.locals.pop();
                Ty::Unit
            }

            ExprKind::While { condition, body } => {
                let condition_ty = self.check_expr(condition);
                self.expect(condition.span, &Ty::Bool, &condition_ty);
                self.check_block(body);
                Ty::Unit
            }

            ExprKind::Loop { body } => {
                self.check_block(body);
                Ty::Unit
            }

            ExprKind::Break(value) => {
                if let Some(value) = value {
                    self.check_expr(value);
                }
                Ty::Unit
            }

            ExprKind::Continue => Ty::Unit,

            // Needs Result and Option, which the standard library still owes.
            ExprKind::Propagate(inner) => {
                self.check_expr(inner);
                Ty::Unknown
            }

            // `try`/`catch` is in the grammar; the parser does not produce it
            // yet, so the checker only walks it.
            ExprKind::Try {
                body,
                binding,
                handler,
            } => {
                self.check_block(body);
                self.locals.push(HashMap::new());
                if let Some(name) = binding {
                    self.bind(&name.name, Ty::Unknown);
                }
                self.check_block(handler);
                self.locals.pop();
                Ty::Unknown
            }

            ExprKind::StructLiteral { path, fields } => {
                self.check_struct_literal(path, fields, expression.span)
            }

            ExprKind::Block(block) => self.check_block(block),
        }
    }

    fn check_path(&mut self, path: &nexil_ast::Path, span: Span) -> Ty {
        let name = path.as_string();

        if path.segments.len() == 1 {
            if let Some(ty) = self.lookup(&name) {
                return ty.clone();
            }
            if let Some(ty) = self.constants.get(&name) {
                return ty.clone();
            }
            if let Some(signature) = self.functions.get(&name) {
                return signature.returns.clone();
            }
            if self.imported.contains(&name) {
                return Ty::Unknown;
            }
            self.error(span, format!("unknown name `{name}`"));
            return Ty::Unknown;
        }

        // `Type::variant` for an enum variant is a value of that enum.
        if path.segments.len() == 2 {
            let type_name = &path.segments[0].name;
            let variant = &path.segments[1].name;
            if let Some(variants) = self.enums.get(type_name) {
                if variants.contains(variant) {
                    return Ty::Named(type_name.clone());
                }
            }
        }

        // A path into an imported module is not this crate's business yet.
        Ty::Unknown
    }

    fn check_call(&mut self, callee: &Expr, arguments: &[nexil_ast::Argument], span: Span) -> Ty {
        match &callee.kind {
            ExprKind::Path(path) if path.segments.len() == 1 => {
                let name = path.segments[0].name.clone();
                match self.functions.get(&name).cloned() {
                    Some(signature) => {
                        self.check_arguments(&signature, arguments);
                        signature.returns
                    }
                    None => {
                        if self.imported.contains(&name) {
                            return Ty::Unknown;
                        }
                        self.error(span, format!("unknown function `{name}`"));
                        Ty::Unknown
                    }
                }
            }

            // `Type::method(...)`: an associated function.
            ExprKind::Path(path) if path.segments.len() == 2 => {
                let key = (path.segments[0].name.clone(), path.segments[1].name.clone());
                match self.methods.get(&key).cloned() {
                    Some(signature) => {
                        self.check_arguments(&signature, arguments);
                        signature.returns
                    }
                    // `std::io::println` and friends: the library is not described.
                    None => Ty::Unknown,
                }
            }

            // `value.method(...)`
            ExprKind::Field { base, name } => {
                let base_ty = self.check_expr(base);
                if let Ty::Named(type_name) = &base_ty {
                    let key = (type_name.clone(), name.name.clone());
                    if let Some(signature) = self.methods.get(&key).cloned() {
                        let without_receiver = Signature {
                            params: signature.params.iter().skip(1).cloned().collect(),
                            required: signature.required.saturating_sub(1),
                            returns: signature.returns.clone(),
                        };
                        self.check_arguments(&without_receiver, arguments);
                        return signature.returns;
                    }
                }
                if let Ty::Named(type_name) = &base_ty {
                    if self.structs.contains_key(type_name) {
                        let message = format!("`{type_name}` has no method called `{}`", name.name);
                        self.error(name.span, message);
                    }
                }
                // A method on a library type, or on something unknown.
                for argument in arguments {
                    self.check_expr(&argument.value);
                }
                Ty::Unknown
            }

            _ => {
                self.check_expr(callee);
                for argument in arguments {
                    self.check_expr(&argument.value);
                }
                Ty::Unknown
            }
        }
    }

    fn check_arguments(&mut self, signature: &Signature, arguments: &[nexil_ast::Argument]) {
        let params = &signature.params;

        if arguments.len() < signature.required || arguments.len() > params.len() {
            let span = arguments
                .last()
                .map(|argument| argument.span)
                .unwrap_or_default();
            let message = if signature.required == params.len() {
                format!(
                    "this call takes {} argument(s), but {} were given",
                    params.len(),
                    arguments.len()
                )
            } else {
                format!(
                    "this call takes between {} and {} argument(s), but {} were given",
                    signature.required,
                    params.len(),
                    arguments.len()
                )
            };
            self.error(span, message);
        }

        let mut supplied: Vec<Option<usize>> = Vec::new();

        for (index, argument) in arguments.iter().enumerate() {
            let found = self.check_expr(&argument.value);

            let slot = match &argument.name {
                Some(name) => params.iter().position(|(param, _)| param == &name.name),
                None => Some(index).filter(|index| *index < params.len()),
            };

            match slot {
                Some(slot) => {
                    if let Some(previous) = supplied.iter().position(|seen| *seen == Some(slot)) {
                        let name = params[slot].0.clone();
                        let span = arguments[previous].span;
                        self.error(span, format!("`{name}` is given more than once"));
                    }
                    supplied.push(Some(slot));
                    let expected = params[slot].1.clone();
                    self.expect(argument.value.span, &expected, &found);
                }
                None => {
                    if let Some(name) = &argument.name {
                        let message = format!("there is no parameter called `{}`", name.name);
                        self.error(argument.span, message);
                    }
                }
            }
        }

        // A parameter with no default and no argument is a mistake, but only
        // report it when the counts already looked plausible: otherwise the
        // arity error above has said it better.
        if arguments.len() >= signature.required && arguments.len() <= params.len() {
            for (index, (name, _)) in params.iter().enumerate().take(signature.required) {
                if !supplied.contains(&Some(index)) {
                    let span = arguments
                        .last()
                        .map(|argument| argument.span)
                        .unwrap_or_default();
                    self.error(span, format!("argument `{name}` is missing"));
                }
            }
        }
    }

    fn check_binary(&mut self, operator: BinaryOp, left: &Expr, right: &Expr) -> Ty {
        let left_ty = self.check_expr(left);
        let right_ty = self.check_expr(right);

        use BinaryOp::*;
        match operator {
            Add | Sub | Mul | Div | Rem => {
                if !left_ty.is_numeric() && left_ty != Ty::Unknown {
                    let found = left_ty.name();
                    self.error(
                        left.span,
                        format!("`{operator:?}` needs numbers, found {found}"),
                    );
                    return Ty::Unknown;
                }
                if !left_ty.compatible(&right_ty) {
                    self.mismatch(right.span, &left_ty, &right_ty);
                }
                left_ty
            }
            Eq | NotEq | Less | LessEq | Greater | GreaterEq => {
                if !left_ty.compatible(&right_ty) {
                    self.mismatch(right.span, &left_ty, &right_ty);
                }
                Ty::Bool
            }
            And | Or => {
                self.expect(left.span, &Ty::Bool, &left_ty);
                self.expect(right.span, &Ty::Bool, &right_ty);
                Ty::Bool
            }
            Range | RangeInclusive => Ty::Unknown,
        }
    }

    fn field_type(&mut self, base: &Ty, name: &str, span: Span) -> Ty {
        match base {
            Ty::Named(type_name) => match self.structs.get(type_name) {
                Some(fields) => match fields.get(name) {
                    Some(ty) => ty.clone(),
                    None => {
                        let message = format!("`{type_name}` has no field called `{name}`");
                        self.error(span, message);
                        Ty::Unknown
                    }
                },
                None => Ty::Unknown,
            },
            Ty::Unknown => Ty::Unknown,
            other => {
                let found = other.name();
                self.error(span, format!("{found} has no fields"));
                Ty::Unknown
            }
        }
    }

    fn check_struct_literal(
        &mut self,
        path: &nexil_ast::Path,
        fields: &[nexil_ast::StructLiteralField],
        span: Span,
    ) -> Ty {
        let name = path
            .segments
            .last()
            .map(|segment| segment.name.clone())
            .unwrap_or_default();

        let Some(declared) = self.structs.get(&name).cloned() else {
            self.error(span, format!("there is no struct called `{name}`"));
            for field in fields {
                self.check_expr(&field.value);
            }
            return Ty::Unknown;
        };

        let mut seen = HashSet::new();
        for field in fields {
            if !seen.insert(field.name.name.clone()) {
                self.error(
                    field.span,
                    format!("field `{}` is given twice", field.name.name),
                );
            }
            let found = self.check_expr(&field.value);
            match declared.get(&field.name.name) {
                Some(expected) => {
                    let expected = expected.clone();
                    self.expect(field.value.span, &expected, &found);
                }
                None => self.error(
                    field.span,
                    format!("`{name}` has no field called `{}`", field.name.name),
                ),
            }
        }

        for field in declared.keys() {
            if !seen.contains(field) {
                self.error(span, format!("field `{field}` is missing"));
            }
        }

        Ty::Named(name)
    }

    fn check_match_arms(&mut self, arms: &[MatchArm], scrutinee: &Ty) -> Ty {
        let mut result: Option<Ty> = None;
        for arm in arms {
            self.locals.push(HashMap::new());
            // A binding pattern binds the matched value, so the guard and the
            // body can refer to it.
            self.bind_pattern(&arm.pattern, scrutinee.clone());
            if let Some(guard) = &arm.guard {
                let guard_ty = self.check_expr(guard);
                self.expect(guard.span, &Ty::Bool, &guard_ty);
            }
            let body = self.check_expr(&arm.body);
            self.locals.pop();

            match &result {
                None => result = Some(body),
                Some(expected) => {
                    if !expected.compatible(&body) {
                        let span = arm.body.span;
                        let expected = expected.clone();
                        self.mismatch(span, &expected, &body);
                    }
                }
            }
        }
        result.unwrap_or(Ty::Unit)
    }
}

fn primitive(name: &str) -> Option<Ty> {
    let ty = match name {
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32"
        | "UInt64" | "IntPtr" | "UIntPtr" => Ty::Integer(name.to_string()),
        "Float32" | "Float64" => Ty::Float(name.to_string()),
        "Bool" => Ty::Bool,
        "Char" => Ty::Char,
        "String" => Ty::String,
        "Unit" => Ty::Unit,
        _ => return None,
    };
    Some(ty)
}

/// The name of a literal's type, for tests and for later stages.
pub fn literal_type(literal: &Literal) -> Ty {
    match literal {
        Literal::Int(_) => Ty::Integer("Int".to_string()),
        Literal::Float(_) => Ty::Float("Float64".to_string()),
        Literal::Bool(_) => Ty::Bool,
        Literal::Str(_) => Ty::String,
        Literal::Char(_) => Ty::Char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexil_lexer::Lexer;

    fn check_source(source: &str) -> Vec<Diagnostic> {
        let tokens = Lexer::new(source).tokenize().expect("source should lex");
        let (program, parse_diagnostics) = nexil_parser::parse(tokens);
        assert!(
            parse_diagnostics.is_empty(),
            "source should parse: {parse_diagnostics:?}"
        );
        check(&program)
    }

    fn messages(source: &str) -> Vec<String> {
        check_source(source)
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect()
    }

    #[test]
    fn a_well_typed_program_has_no_diagnostics() {
        let source = "fn add(a: Int, b: Int) -> Int {\n    a + b\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn a_mismatched_binding_is_reported() {
        let messages = messages("fn main() {\n    let x: Int = \"text\"\n}\n");
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn an_unknown_name_is_reported() {
        let messages = messages("fn main() {\n    missing\n}\n");
        assert_eq!(messages, vec!["unknown name `missing`"]);
    }

    #[test]
    fn an_imported_name_is_unknown_rather_than_missing() {
        let source = "import std::io::{println}\n\nfn main() {\n    println(\"hello\")\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn a_wrong_argument_count_is_reported() {
        let messages =
            messages("fn f(a: Int) -> Int {\n    a\n}\n\nfn main() {\n    let _ = f(1, 2)\n}\n");
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("takes 1 argument"));
    }

    #[test]
    fn a_wrong_argument_type_is_reported() {
        let messages = messages(
            "fn f(a: Int) -> Int {\n    a\n}\n\nfn main() {\n    let _ = f(\"text\")\n}\n",
        );
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_named_argument_is_matched_by_name() {
        let source = concat!(
            "fn greet(name: String, greeting: String) -> String {\n    name\n}\n\n",
            "fn main() {\n    let _ = greet(greeting = \"hi\", name = \"Ada\")\n}\n",
        );
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn arithmetic_on_a_string_is_reported() {
        let messages = messages("fn main() {\n    \"a\" + 1\n}\n");
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("needs numbers"));
    }

    #[test]
    fn a_non_boolean_condition_is_reported() {
        let messages = messages("fn main() {\n    if 1 {\n        2\n    }\n}\n");
        assert_eq!(messages, vec!["expected Bool, found Int"]);
    }

    #[test]
    fn branches_of_an_if_must_agree() {
        let messages = messages("fn main() {\n    let x = if true { 1 } else { \"no\" }\n}\n");
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_body_must_match_the_declared_return_type() {
        let messages = messages("fn f() -> Int {\n    \"text\"\n}\n");
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_missing_return_value_is_reported() {
        let messages = messages("fn f() -> Int {\n    let x = 1\n}\n");
        assert_eq!(messages, vec!["expected Int, found Unit"]);
    }

    #[test]
    fn a_field_is_resolved_on_a_struct() {
        let source = "struct Player {\n    health: Int,\n}\n\nfn main() {\n    let p = Player { health: 100 }\n    let h: Int = p.health\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn an_unknown_field_is_reported() {
        let source = "struct Player {\n    health: Int,\n}\n\nfn main() {\n    let p = Player { health: 100 }\n    p.mana\n}\n";
        let messages = messages(source);
        assert_eq!(messages, vec!["`Player` has no field called `mana`"]);
    }

    #[test]
    fn a_missing_struct_field_is_reported() {
        let source = "struct Player {\n    health: Int,\n    name: String,\n}\n\nfn main() {\n    let p = Player { health: 100 }\n}\n";
        let messages = messages(source);
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("`name` is missing"));
    }

    #[test]
    fn a_field_type_is_checked_in_a_struct_literal() {
        let source = "struct Player {\n    health: Int,\n}\n\nfn main() {\n    let p = Player { health: \"full\" }\n}\n";
        assert_eq!(messages(source), vec!["expected Int, found String"]);
    }

    #[test]
    fn a_method_receiver_is_bound_to_the_impl_target() {
        let source = "struct Player {\n    health: Int,\n}\n\nimpl Player {\n    fn heal(&mut self, n: Int) {\n        self.health = self.health + n\n    }\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn a_method_call_resolves_through_the_impl_block() {
        let source = "struct Player {\n    health: Int,\n}\n\nimpl Player {\n    fn heal(&mut self, n: Int) {\n        self.health = self.health + n\n    }\n}\n\nfn main() {\n    let p = Player { health: 1 }\n    p.heal(1)\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn an_associated_function_resolves_through_the_impl_block() {
        let source = "struct Player {\n    health: Int,\n}\n\nimpl Player {\n    fn new() -> Player {\n        Player { health: 100 }\n    }\n}\n\nfn main() {\n    let p = Player::new()\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn an_enum_variant_is_a_value_of_its_enum() {
        let source =
            "enum State {\n    Off,\n    On,\n}\n\nfn main() {\n    let s: State = State::Off\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn match_arms_must_agree() {
        let source = "fn f(x: Int) -> Int {\n    match x {\n        1 => 1,\n        _ => \"no\",\n    }\n}\n";
        let messages = messages(source);
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_match_binding_is_visible_in_its_guard_and_body() {
        let source = "fn f(n: Int) -> Int {\n    match n {\n        value if value > 0 => value,\n        _ => 0,\n    }\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn a_constant_initialiser_is_checked() {
        let messages = messages("const LIMIT: Int = \"high\"\n");
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_default_argument_may_be_omitted() {
        let source = "fn f(n: Int = 1) -> Int {\n    n\n}\n\nfn main() {\n    let _ = f()\n}\n";
        assert_eq!(messages(source), Vec::<String>::new());
    }

    #[test]
    fn a_default_value_must_match_the_parameter() {
        let messages = messages("fn f(n: Int = \"one\") {\n}\n");
        assert_eq!(messages, vec!["expected Int, found String"]);
    }

    #[test]
    fn a_named_argument_given_twice_is_reported() {
        let messages =
            messages("fn f(a: Int, b: Int) {\n}\n\nfn main() {\n    f(a = 1, a = 2)\n}\n");
        assert!(
            messages.contains(&"`a` is given more than once".to_string()),
            "{messages:?}"
        );
        assert!(
            messages.contains(&"argument `b` is missing".to_string()),
            "{messages:?}"
        );
    }

    #[test]
    fn a_missing_method_on_a_known_type_is_reported() {
        let source = "struct Player {\n    health: Int,\n}\n\nfn main() {\n    let p = Player { health: 1 }\n    p.heal()\n}\n";
        let messages = messages(source);
        assert_eq!(messages, vec!["`Player` has no method called `heal`"]);
    }

    #[test]
    fn an_associated_function_cannot_see_self() {
        let source = "struct Player {\n    health: Int,\n}\n\nimpl Player {\n    fn new() -> Int {\n        self.health\n    }\n}\n";
        let messages = messages(source);
        assert_eq!(messages, vec!["unknown name `self`"]);
    }

    #[test]
    fn a_receiver_keeps_the_impl_target_type() {
        let source = "struct Player {\n    health: Int,\n}\n\nimpl Player {\n    fn heal(&mut self) {\n        self.missing\n    }\n}\n";
        let messages = messages(source);
        assert_eq!(messages, vec!["`Player` has no field called `missing`"]);
    }

    #[test]
    fn the_shipped_examples_type_check() {
        let hello =
            "import std::io::{println}\n\nfn main() {\n    println(\"hello from Kryth\")\n}\n";

        let fizzbuzz = concat!(
            "import std::io::{println}\n\n",
            "fn classify(n: Int) -> String {\n",
            "    if n % 15 == 0 {\n        \"FizzBuzz\"\n",
            "    } else if n % 3 == 0 {\n        \"Fizz\"\n",
            "    } else if n % 5 == 0 {\n        \"Buzz\"\n",
            "    } else {\n        n.to_string()\n    }\n}\n\n",
            "fn main() {\n    for n in 1..=20 {\n        println(classify(n))\n    }\n}\n",
        );

        let player = concat!(
            "import std::io::{println}\n\n",
            "struct Player {\n    name: String,\n    health: Int,\n}\n\n",
            "impl Player {\n",
            "    fn new(name: String) -> Player {\n",
            "        Player { name: name, health: 100 }\n    }\n\n",
            "    fn take_damage(&mut self, amount: Int) {\n",
            "        self.health = self.health - amount\n    }\n}\n\n",
            "fn main() {\n    var player = Player::new(\"Ada\")\n",
            "    player.take_damage(30)\n    println(player.health)\n}\n",
        );

        for (name, source) in [("hello", hello), ("fizzbuzz", fizzbuzz), ("player", player)] {
            let messages = messages(source);
            assert!(messages.is_empty(), "{name} produced {messages:?}");
        }
    }
}
