//! The Kryth syntax tree.
//!
//! This crate is data only. It holds no parser, no type checker and no
//! behaviour: the parser fills these nodes in, and every later stage reads
//! them. Keeping it free of logic is what lets the VM, the LLVM backend and the
//! language server share one description of a program.
//!
//! Two invariants hold throughout:
//!
//! - every node carries the [`Span`] it came from, so a diagnostic can always
//!   point at source;
//! - the tree records what was written, not what it means. Braces versus
//!   indentation, for example, are already gone: the lexer normalises blocks
//!   before the parser sees them (Kryth decision 0001), so a [`Block`] has no
//!   style.
//!
//! [`Program::dump`] renders the tree as an S-expression. It exists so tests can
//! assert on shape instead of on a hundred field accesses, and it is the
//! intended implementation of `nexil inspect --ast`.

use std::fmt::Write as _;

pub use nexil_diag::Span;

/// A name as written, with the span it occupies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    /// The name, without any `r#` prefix.
    pub name: String,
    /// Where it was written.
    pub span: Span,
}

impl Ident {
    /// Creates an identifier.
    pub fn new(name: impl Into<String>, span: Span) -> Self {
        Self {
            name: name.into(),
            span,
        }
    }
}

impl std::fmt::Display for Ident {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.name)
    }
}

/// Who can see an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// No modifier: visible in the declaring module only.
    Private,
    /// `pub`: visible everywhere.
    Public,
    /// `pub(pkg)`: visible inside the declaring package.
    Package,
}

/// An `@name(args)` attribute attached to an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// The attribute name, without the `@`.
    pub name: Ident,
    /// Argument source text, kept verbatim until attributes have a grammar.
    pub arguments: Vec<String>,
    /// The whole attribute, including `@`.
    pub span: Span,
}

/// A parsed source file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Top-level items, in source order.
    pub items: Vec<Item>,
}

/// A top-level declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Attributes that preceded it.
    pub attributes: Vec<Attribute>,
    /// Its visibility.
    pub visibility: Visibility,
    /// What it declares.
    pub kind: ItemKind,
    /// The whole declaration.
    pub span: Span,
}

/// The kinds of top-level declaration Kryth allows.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// `fn name(...) -> T { ... }`
    Function(Function),
    /// `struct Name { field: Type }`
    Struct(StructDef),
    /// `enum Name { Variant(Type) }`
    Enum(EnumDef),
    /// `impl Type { ... }`
    Impl(ImplBlock),
    /// `import a::b::{c}`
    Import(ImportDecl),
    /// `const NAME = expr`
    Const(ConstDecl),
}

/// A function or a method. A trait method has no body.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    /// The function name.
    pub name: Ident,
    /// Generic parameters, as names only until bounds are parsed.
    pub generics: Vec<Ident>,
    /// Parameters in order.
    pub params: Vec<Param>,
    /// The `-> T` clause, absent for a function that returns `Unit`.
    pub return_type: Option<Type>,
    /// The body, absent for a signature.
    pub body: Option<Block>,
    /// The whole function.
    pub span: Span,
}

/// One function parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// The binding name.
    pub name: Ident,
    /// The declared type. Absent for a method receiver, whose type comes from
    /// the `impl` target.
    pub ty: Option<Type>,
    /// The default value from `name: T = expr`.
    pub default: Option<Expr>,
    /// `&T` is `Some(Shared)`, `&mut T` is `Some(Mutable)`, a by-value
    /// parameter is `None`.
    pub reference: Option<Mutability>,
    /// The whole parameter.
    pub span: Span,
}

/// Whether a borrow allows mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mutability {
    /// `&T`
    Shared,
    /// `&mut T`
    Mutable,
}

/// A struct declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    /// The struct name.
    pub name: Ident,
    /// Generic parameters.
    pub generics: Vec<Ident>,
    /// Fields in declaration order.
    pub fields: Vec<Field>,
    /// The whole declaration.
    pub span: Span,
}

/// One struct field.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The field name.
    pub name: Ident,
    /// The field type.
    pub ty: Type,
    /// The whole field.
    pub span: Span,
}

/// An enum declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    /// The enum name.
    pub name: Ident,
    /// Generic parameters.
    pub generics: Vec<Ident>,
    /// Variants in declaration order.
    pub variants: Vec<Variant>,
    /// The whole declaration.
    pub span: Span,
}

/// One enum variant, with any payload types.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// The variant name.
    pub name: Ident,
    /// Payload types from `Variant(A, B)`; empty for a unit variant.
    pub payload: Vec<Type>,
    /// The whole variant.
    pub span: Span,
}

/// An `impl` block, with or without a trait.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    /// Generic parameters.
    pub generics: Vec<Ident>,
    /// The type being implemented.
    pub target: Type,
    /// `impl Trait for Type`: the trait path, when present.
    pub trait_path: Option<Path>,
    /// Associated functions and methods.
    pub items: Vec<Function>,
    /// The whole block.
    pub span: Span,
}

/// An `import` declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDecl {
    /// The path being imported.
    pub path: Path,
    /// Items from `::{a, b}`; empty when the whole path is imported.
    pub items: Vec<Ident>,
    /// The `as name` alias.
    pub alias: Option<Ident>,
    /// The whole declaration.
    pub span: Span,
}

/// A `const` declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDecl {
    /// The constant name.
    pub name: Ident,
    /// The declared type, when written.
    pub ty: Option<Type>,
    /// The initialiser.
    pub value: Expr,
    /// The whole declaration.
    pub span: Span,
}

/// A `::`-separated path, such as `std::io::println`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    /// The segments in order.
    pub segments: Vec<Ident>,
    /// The whole path.
    pub span: Span,
}

impl Path {
    /// The path as written, joined with `::`.
    pub fn as_string(&self) -> String {
        let mut out = String::new();
        for (index, segment) in self.segments.iter().enumerate() {
            if index > 0 {
                out.push_str("::");
            }
            out.push_str(&segment.name);
        }
        out
    }
}

/// A brace-delimited block, after the lexer has normalised indentation into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Statements in order.
    pub statements: Vec<Stmt>,
    /// The tail expression, which is the block's value.
    pub tail: Option<Box<Expr>>,
    /// The whole block.
    pub span: Span,
}

/// A statement inside a block.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// `let pattern = expr`
    Let(LetStmt),
    /// `var pattern = expr`
    Var(LetStmt),
    /// `target = value`
    Assign(Assign),
    /// An expression evaluated for its effect.
    Expr(Expr),
}

/// A `let` or `var` binding. The two differ only in mutability, which the
/// variant already carries.
#[derive(Debug, Clone, PartialEq)]
pub struct LetStmt {
    /// The pattern being bound.
    pub pattern: Pattern,
    /// The declared type, when written.
    pub ty: Option<Type>,
    /// The initialiser.
    pub value: Expr,
    /// The whole statement.
    pub span: Span,
}

/// An assignment to an existing place.
#[derive(Debug, Clone, PartialEq)]
pub struct Assign {
    /// What is being assigned to.
    pub target: Expr,
    /// The new value.
    pub value: Expr,
    /// The whole statement.
    pub span: Span,
}

/// An expression with its location.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    /// What kind of expression it is.
    pub kind: ExprKind,
    /// The whole expression.
    pub span: Span,
}

impl Expr {
    /// Creates an expression.
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// The kinds of expression Kryth allows.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// An integer literal.
    Int(i128),
    /// A floating point literal.
    Float(f64),
    /// `true` or `false`.
    Bool(bool),
    /// A string literal, with escapes already decoded.
    Str(String),
    /// A character literal.
    Char(char),
    /// `()`
    Unit,
    /// A name or path used as a value.
    Path(Path),
    /// `callee(args)`
    Call {
        /// What is being called.
        callee: Box<Expr>,
        /// The arguments.
        arguments: Vec<Argument>,
    },
    /// `left op right`
    Binary {
        /// The operator.
        operator: BinaryOp,
        /// The left operand.
        left: Box<Expr>,
        /// The right operand.
        right: Box<Expr>,
    },
    /// `op operand`
    Unary {
        /// The operator.
        operator: UnaryOp,
        /// The operand.
        operand: Box<Expr>,
    },
    /// `base.name`
    Field {
        /// The value being read from.
        base: Box<Expr>,
        /// The field name.
        name: Ident,
    },
    /// `base[index]`
    Index {
        /// The value being indexed.
        base: Box<Expr>,
        /// The index expression.
        index: Box<Expr>,
    },
    /// `start..end` or `start..=end`
    Range {
        /// The lower bound, absent in `..end`.
        start: Option<Box<Expr>>,
        /// The upper bound, absent in `start..`.
        end: Option<Box<Expr>>,
        /// True for `..=`.
        inclusive: bool,
    },
    /// `if cond { .. } else { .. }`, value-producing.
    If {
        /// The condition.
        condition: Box<Expr>,
        /// The then branch.
        then_block: Block,
        /// The `else` branch: a block or another `if`.
        else_branch: Option<Box<Expr>>,
    },
    /// `match scrutinee { arms }`
    Match {
        /// What is being matched.
        scrutinee: Box<Expr>,
        /// The arms in order.
        arms: Vec<MatchArm>,
    },
    /// `try { .. } catch e { .. }`
    Try {
        /// The guarded block.
        body: Block,
        /// The binding for the caught value, when named.
        binding: Option<Ident>,
        /// The handler block.
        handler: Block,
    },
    /// `for pattern in iterable { .. }`
    For {
        /// What each item is bound to.
        pattern: Pattern,
        /// What is being iterated.
        iterable: Box<Expr>,
        /// The loop body.
        body: Block,
    },
    /// `while condition { .. }`
    While {
        /// The condition.
        condition: Box<Expr>,
        /// The loop body.
        body: Block,
    },
    /// `loop { .. }`
    Loop {
        /// The loop body.
        body: Block,
    },
    /// `break` or `break value`
    Break(Option<Box<Expr>>),
    /// `continue`
    Continue,
    /// `expr?`: propagate an error or an absent value.
    Propagate(Box<Expr>),
    /// `Path { field: value }`
    StructLiteral {
        /// The type being constructed.
        path: Path,
        /// The fields, in source order.
        fields: Vec<StructLiteralField>,
    },
    /// A nested block used as a value.
    Block(Block),
}

/// One `field: value` in a struct literal.
#[derive(Debug, Clone, PartialEq)]
pub struct StructLiteralField {
    /// The field name.
    pub name: Ident,
    /// The value.
    pub value: Expr,
    /// The whole field.
    pub span: Span,
}

/// One argument at a call site.
#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    /// The parameter name for `name = value`.
    pub name: Option<Ident>,
    /// The value.
    pub value: Expr,
    /// The whole argument.
    pub span: Span,
}

/// One arm of a `match`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    /// The pattern to match.
    pub pattern: Pattern,
    /// The `if` guard, when present.
    pub guard: Option<Expr>,
    /// The arm body.
    pub body: Expr,
    /// The whole arm.
    pub span: Span,
}

/// A binary operator, after parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Rem,
    /// `==`
    Eq,
    /// `!=`
    NotEq,
    /// `<`
    Less,
    /// `<=`
    LessEq,
    /// `>`
    Greater,
    /// `>=`
    GreaterEq,
    /// `&&`
    And,
    /// `||`
    Or,
    /// `..`
    Range,
    /// `..=`
    RangeInclusive,
}

impl BinaryOp {
    /// The operator as written.
    pub const fn as_str(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Eq => "==",
            BinaryOp::NotEq => "!=",
            BinaryOp::Less => "<",
            BinaryOp::LessEq => "<=",
            BinaryOp::Greater => ">",
            BinaryOp::GreaterEq => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
            BinaryOp::Range => "..",
            BinaryOp::RangeInclusive => "..=",
        }
    }
}

/// A prefix operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `-`
    Negate,
    /// `!`
    Not,
    /// `*`
    Deref,
    /// `&`
    Ref,
    /// `&mut`
    RefMut,
}

impl UnaryOp {
    /// The operator as written.
    pub const fn as_str(self) -> &'static str {
        match self {
            UnaryOp::Negate => "-",
            UnaryOp::Not => "!",
            UnaryOp::Deref => "*",
            UnaryOp::Ref => "&",
            UnaryOp::RefMut => "&mut",
        }
    }
}

/// A type as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Type {
    /// What kind of type it is.
    pub kind: TypeKind,
    /// The whole type.
    pub span: Span,
}

impl Type {
    /// Creates a type.
    pub fn new(kind: TypeKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// The kinds of type Kryth allows.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    /// A named type, possibly with generic arguments, such as `Vector<Int>`.
    Path(Path, Vec<Type>),
    /// `&T` or `&mut T`
    Reference {
        /// Whether the borrow allows mutation.
        mutability: Mutability,
        /// The borrowed type.
        inner: Box<Type>,
    },
    /// `Array<T, N>`
    Array {
        /// The element type.
        element: Box<Type>,
        /// The length, when it is a literal.
        length: Option<Box<Expr>>,
    },
    /// `fn(A, B) -> C`
    Function {
        /// Parameter types.
        params: Vec<Type>,
        /// Return type, absent for `Unit`.
        returns: Option<Box<Type>>,
    },
    /// `(A, B)`
    Tuple(Vec<Type>),
    /// `()`
    Unit,
}

/// A pattern in a `let`, a parameter or a match arm.
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// What kind of pattern it is.
    pub kind: PatternKind,
    /// The whole pattern.
    pub span: Span,
}

impl Pattern {
    /// Creates a pattern.
    pub fn new(kind: PatternKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// The kinds of pattern Kryth allows.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    /// `_`
    Wildcard,
    /// A name that binds the matched value.
    Binding(Ident),
    /// A path, matched as a constant.
    Path(Path),
    /// A literal.
    Literal(Literal),
    /// `Path(inner, ..)` for a variant with a payload.
    Variant {
        /// The variant path.
        path: Path,
        /// The payload patterns.
        payload: Vec<Pattern>,
    },
    /// `a..=b`
    Range {
        /// The lower bound.
        start: Literal,
        /// The upper bound.
        end: Literal,
        /// True for `..=`.
        inclusive: bool,
    },
    /// `(a, b)`
    Tuple(Vec<Pattern>),
}

/// A literal value in an expression or a pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    /// An integer.
    Int(i128),
    /// A float.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// A string.
    Str(String),
    /// A character.
    Char(char),
}

impl Program {
    /// Renders the tree as an S-expression.
    ///
    /// The form is stable enough to assert on in tests and loose enough to
    /// change without breaking callers: it is a debugging and inspection
    /// format, not a serialisation format.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        out.push_str("(program");
        for item in &self.items {
            out.push(' ');
            dump_item(&mut out, item);
        }
        out.push(')');
        out
    }
}

fn dump_item(out: &mut String, item: &Item) {
    match &item.kind {
        ItemKind::Function(function) => dump_function(out, function),
        ItemKind::Struct(definition) => {
            let _ = write!(out, "(struct {}", definition.name.name);
            for field in &definition.fields {
                let _ = write!(out, " ({} ", field.name.name);
                dump_type(out, &field.ty);
                out.push(')');
            }
            out.push(')');
        }
        ItemKind::Enum(definition) => {
            let _ = write!(out, "(enum {}", definition.name.name);
            for variant in &definition.variants {
                let _ = write!(out, " ({})", variant.name.name);
            }
            out.push(')');
        }
        ItemKind::Impl(block) => {
            out.push_str("(impl ");
            dump_type(out, &block.target);
            for function in &block.items {
                out.push(' ');
                dump_function(out, function);
            }
            out.push(')');
        }
        ItemKind::Import(import) => {
            let _ = write!(out, "(import {}", import.path.as_string());
            if let Some(alias) = &import.alias {
                let _ = write!(out, " (as {})", alias.name);
            }
            out.push(')');
        }
        ItemKind::Const(constant) => {
            let _ = write!(out, "(const {}", constant.name.name);
            out.push(' ');
            dump_expr(out, &constant.value);
            out.push(')');
        }
    }
}

fn dump_function(out: &mut String, function: &Function) {
    let _ = write!(out, "(fn {}", function.name.name);
    if !function.params.is_empty() {
        out.push_str(" (params");
        for param in &function.params {
            let _ = write!(out, " ({} ", param.name.name);
            match &param.ty {
                Some(ty) => dump_type(out, ty),
                None => out.push('_'),
            }
            out.push(')');
        }
        out.push(')');
    }
    if let Some(returns) = &function.return_type {
        out.push_str(" (returns ");
        dump_type(out, returns);
        out.push(')');
    }
    if let Some(body) = &function.body {
        out.push(' ');
        dump_block(out, body);
    }
    out.push(')');
}

fn dump_block(out: &mut String, block: &Block) {
    out.push_str("(block");
    for statement in &block.statements {
        out.push(' ');
        match statement {
            Stmt::Let(binding) => {
                out.push_str("(let ");
                dump_pattern(out, &binding.pattern);
                out.push(' ');
                dump_expr(out, &binding.value);
                out.push(')');
            }
            Stmt::Var(binding) => {
                out.push_str("(var ");
                dump_pattern(out, &binding.pattern);
                out.push(' ');
                dump_expr(out, &binding.value);
                out.push(')');
            }
            Stmt::Assign(assignment) => {
                out.push_str("(assign ");
                dump_expr(out, &assignment.target);
                out.push(' ');
                dump_expr(out, &assignment.value);
                out.push(')');
            }
            Stmt::Expr(expression) => dump_expr(out, expression),
        }
    }
    if let Some(tail) = &block.tail {
        out.push(' ');
        dump_expr(out, tail);
    }
    out.push(')');
}

fn dump_expr(out: &mut String, expression: &Expr) {
    match &expression.kind {
        ExprKind::Int(value) => {
            let _ = write!(out, "{value}");
        }
        ExprKind::Float(value) => {
            let _ = write!(out, "{value}");
        }
        ExprKind::Bool(value) => {
            let _ = write!(out, "{value}");
        }
        ExprKind::Str(value) => {
            let _ = write!(out, "{value:?}");
        }
        ExprKind::Char(value) => {
            let _ = write!(out, "{value:?}");
        }
        ExprKind::Unit => out.push_str("()"),
        ExprKind::Path(path) => out.push_str(&path.as_string()),
        ExprKind::Call { callee, arguments } => {
            out.push_str("(call ");
            dump_expr(out, callee);
            for argument in arguments {
                out.push(' ');
                if let Some(name) = &argument.name {
                    let _ = write!(out, "({name} ");
                    dump_expr(out, &argument.value);
                    out.push(')');
                } else {
                    dump_expr(out, &argument.value);
                }
            }
            out.push(')');
        }
        ExprKind::Binary {
            operator,
            left,
            right,
        } => {
            let _ = write!(out, "({} ", operator.as_str());
            dump_expr(out, left);
            out.push(' ');
            dump_expr(out, right);
            out.push(')');
        }
        ExprKind::Unary { operator, operand } => {
            let _ = write!(out, "({} ", operator.as_str());
            dump_expr(out, operand);
            out.push(')');
        }
        ExprKind::Field { base, name } => {
            out.push_str("(field ");
            dump_expr(out, base);
            let _ = write!(out, " {})", name.name);
        }
        ExprKind::Index { base, index } => {
            out.push_str("(index ");
            dump_expr(out, base);
            out.push(' ');
            dump_expr(out, index);
            out.push(')');
        }
        ExprKind::Range {
            start,
            end,
            inclusive,
        } => {
            out.push_str(if *inclusive { "(range= " } else { "(range " });
            match start {
                Some(value) => dump_expr(out, value),
                None => out.push('_'),
            }
            out.push(' ');
            match end {
                Some(value) => dump_expr(out, value),
                None => out.push('_'),
            }
            out.push(')');
        }
        ExprKind::If {
            condition,
            then_block,
            else_branch,
        } => {
            out.push_str("(if ");
            dump_expr(out, condition);
            out.push(' ');
            dump_block(out, then_block);
            if let Some(branch) = else_branch {
                out.push(' ');
                dump_expr(out, branch);
            }
            out.push(')');
        }
        ExprKind::Match { scrutinee, arms } => {
            out.push_str("(match ");
            dump_expr(out, scrutinee);
            for arm in arms {
                // Three elements always: pattern, guard, body. An arm without a
                // guard prints `_`, so a guarded arm cannot be mistaken for an
                // unguarded one.
                out.push_str(" (arm ");
                dump_pattern(out, &arm.pattern);
                out.push(' ');
                match &arm.guard {
                    Some(guard) => dump_expr(out, guard),
                    None => out.push('_'),
                }
                out.push(' ');
                dump_expr(out, &arm.body);
                out.push(')');
            }
            out.push(')');
        }
        ExprKind::Try {
            body,
            binding,
            handler,
        } => {
            out.push_str("(try ");
            dump_block(out, body);
            if let Some(name) = binding {
                let _ = write!(out, " (catch {})", name.name);
            } else {
                out.push_str(" (catch)");
            }
            out.push(' ');
            dump_block(out, handler);
            out.push(')');
        }
        ExprKind::For {
            pattern,
            iterable,
            body,
        } => {
            out.push_str("(for ");
            dump_pattern(out, pattern);
            out.push(' ');
            dump_expr(out, iterable);
            out.push(' ');
            dump_block(out, body);
            out.push(')');
        }
        ExprKind::While { condition, body } => {
            out.push_str("(while ");
            dump_expr(out, condition);
            out.push(' ');
            dump_block(out, body);
            out.push(')');
        }
        ExprKind::Loop { body } => {
            out.push_str("(loop ");
            dump_block(out, body);
            out.push(')');
        }
        ExprKind::Break(value) => {
            out.push_str("(break");
            if let Some(value) = value {
                out.push(' ');
                dump_expr(out, value);
            }
            out.push(')');
        }
        ExprKind::Continue => out.push_str("(continue)"),
        ExprKind::Propagate(inner) => {
            out.push_str("(? ");
            dump_expr(out, inner);
            out.push(')');
        }
        ExprKind::StructLiteral { path, fields } => {
            out.push_str("(struct-literal ");
            out.push_str(&path.as_string());
            for field in fields {
                let _ = write!(out, " ({} ", field.name.name);
                dump_expr(out, &field.value);
                out.push(')');
            }
            out.push(')');
        }
        ExprKind::Block(block) => dump_block(out, block),
    }
}

fn dump_type(out: &mut String, ty: &Type) {
    match &ty.kind {
        TypeKind::Path(path, arguments) => {
            out.push_str(&path.as_string());
            if !arguments.is_empty() {
                out.push('<');
                for (index, argument) in arguments.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    dump_type(out, argument);
                }
                out.push('>');
            }
        }
        TypeKind::Reference { mutability, inner } => {
            out.push_str(match mutability {
                Mutability::Shared => "&",
                Mutability::Mutable => "&mut ",
            });
            dump_type(out, inner);
        }
        TypeKind::Array { element, length } => {
            out.push('[');
            dump_type(out, element);
            if length.is_some() {
                out.push_str("; N");
            }
            out.push(']');
        }
        TypeKind::Function { params, returns } => {
            out.push_str("(fn");
            for param in params {
                out.push(' ');
                dump_type(out, param);
            }
            if let Some(returns) = returns {
                out.push_str(" -> ");
                dump_type(out, returns);
            }
            out.push(')');
        }
        TypeKind::Tuple(elements) => {
            out.push('(');
            for (index, element) in elements.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                dump_type(out, element);
            }
            out.push(')');
        }
        TypeKind::Unit => out.push_str("()"),
    }
}

fn dump_pattern(out: &mut String, pattern: &Pattern) {
    match &pattern.kind {
        PatternKind::Wildcard => out.push('_'),
        PatternKind::Binding(name) => out.push_str(&name.name),
        PatternKind::Path(path) => out.push_str(&path.as_string()),
        PatternKind::Literal(literal) => match literal {
            Literal::Int(value) => {
                let _ = write!(out, "{value}");
            }
            Literal::Float(value) => {
                let _ = write!(out, "{value}");
            }
            Literal::Bool(value) => {
                let _ = write!(out, "{value}");
            }
            Literal::Str(value) => {
                let _ = write!(out, "{value:?}");
            }
            Literal::Char(value) => {
                let _ = write!(out, "{value:?}");
            }
        },
        PatternKind::Variant { path, payload } => {
            out.push('(');
            out.push_str(&path.as_string());
            for inner in payload {
                out.push(' ');
                dump_pattern(out, inner);
            }
            out.push(')');
        }
        PatternKind::Range {
            start,
            end,
            inclusive,
        } => {
            let open = match start {
                Literal::Int(value) => value.to_string(),
                Literal::Float(value) => value.to_string(),
                Literal::Bool(value) => value.to_string(),
                Literal::Str(value) => value.clone(),
                Literal::Char(value) => value.to_string(),
            };
            let close = match end {
                Literal::Int(value) => value.to_string(),
                Literal::Float(value) => value.to_string(),
                Literal::Bool(value) => value.to_string(),
                Literal::Str(value) => value.clone(),
                Literal::Char(value) => value.to_string(),
            };
            let operator = if *inclusive { "..=" } else { ".." };
            let _ = write!(out, "({open}{operator}{close})");
        }
        PatternKind::Tuple(elements) => {
            out.push_str("(tuple");
            for element in elements {
                out.push(' ');
                dump_pattern(out, element);
            }
            out.push(')');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident(name: &str, start: usize) -> Ident {
        Ident::new(name, Span::new(start, start + name.len()))
    }

    fn ty(name: &str, start: usize) -> Type {
        Type::new(
            TypeKind::Path(path(&[name], start), Vec::new()),
            Span::new(start, start + name.len()),
        )
    }

    fn path(segments: &[&str], start: usize) -> Path {
        let mut offset = start;
        let mut built = Vec::new();
        for (index, segment) in segments.iter().enumerate() {
            if index > 0 {
                offset += 2;
            }
            built.push(ident(segment, offset));
            offset += segment.len();
        }
        Path {
            segments: built,
            span: Span::new(start, offset),
        }
    }

    #[test]
    fn an_empty_program_dumps_as_a_bare_form() {
        assert_eq!(Program::default().dump(), "(program)");
    }

    #[test]
    fn a_function_dumps_its_signature_and_body() {
        let function = Function {
            name: ident("add", 3),
            generics: Vec::new(),
            params: vec![
                Param {
                    name: ident("a", 7),
                    ty: Some(ty("Int", 10)),
                    default: None,
                    reference: None,
                    span: Span::new(7, 13),
                },
                Param {
                    name: ident("b", 15),
                    ty: Some(ty("Int", 18)),
                    default: None,
                    reference: None,
                    span: Span::new(15, 21),
                },
            ],
            return_type: Some(ty("Int", 26)),
            body: Some(Block {
                statements: Vec::new(),
                tail: Some(Box::new(Expr::new(
                    ExprKind::Binary {
                        operator: BinaryOp::Add,
                        left: Box::new(Expr::new(
                            ExprKind::Path(path(&["a"], 36)),
                            Span::new(36, 37),
                        )),
                        right: Box::new(Expr::new(
                            ExprKind::Path(path(&["b"], 40)),
                            Span::new(40, 41),
                        )),
                    },
                    Span::new(36, 41),
                ))),
                span: Span::new(33, 44),
            }),
            span: Span::new(0, 44),
        };

        let program = Program {
            items: vec![Item {
                attributes: Vec::new(),
                visibility: Visibility::Public,
                kind: ItemKind::Function(function),
                span: Span::new(0, 44),
            }],
        };

        assert_eq!(
            program.dump(),
            "(program (fn add (params (a Int) (b Int)) (returns Int) (block (+ a b))))"
        );
    }

    #[test]
    fn a_struct_dumps_its_fields() {
        let program = Program {
            items: vec![Item {
                attributes: Vec::new(),
                visibility: Visibility::Private,
                kind: ItemKind::Struct(StructDef {
                    name: ident("Player", 7),
                    generics: Vec::new(),
                    fields: vec![Field {
                        name: ident("health", 18),
                        ty: ty("Int", 26),
                        span: Span::new(18, 29),
                    }],
                    span: Span::new(0, 31),
                }),
                span: Span::new(0, 31),
            }],
        };

        assert_eq!(program.dump(), "(program (struct Player (health Int)))");
    }

    #[test]
    fn a_path_joins_with_double_colons() {
        assert_eq!(
            path(&["std", "io", "println"], 0).as_string(),
            "std::io::println"
        );
        assert_eq!(path(&["Int"], 0).as_string(), "Int");
    }

    #[test]
    fn operators_render_as_written() {
        assert_eq!(BinaryOp::RangeInclusive.as_str(), "..=");
        assert_eq!(BinaryOp::And.as_str(), "&&");
        assert_eq!(UnaryOp::RefMut.as_str(), "&mut");
    }

    #[test]
    fn spans_survive_on_every_node() {
        let expression = Expr::new(ExprKind::Int(42), Span::new(10, 12));
        assert_eq!(expression.span, Span::new(10, 12));

        let pattern = Pattern::new(PatternKind::Wildcard, Span::new(4, 5));
        assert_eq!(pattern.span.len(), 1);

        let ty = Type::new(TypeKind::Unit, Span::empty(0));
        assert!(ty.span.is_empty());
    }

    #[test]
    fn a_match_arm_dumps_its_pattern_and_body() {
        let arm = MatchArm {
            pattern: Pattern::new(
                PatternKind::Range {
                    start: Literal::Int(90),
                    end: Literal::Int(100),
                    inclusive: true,
                },
                Span::new(20, 28),
            ),
            guard: None,
            body: Expr::new(ExprKind::Str("A".to_string()), Span::new(32, 35)),
            span: Span::new(20, 35),
        };

        let expression = Expr::new(
            ExprKind::Match {
                scrutinee: Box::new(Expr::new(
                    ExprKind::Path(path(&["score"], 10)),
                    Span::new(10, 15),
                )),
                arms: vec![arm],
            },
            Span::new(4, 37),
        );

        let block = Block {
            statements: vec![Stmt::Expr(expression)],
            tail: None,
            span: Span::new(0, 39),
        };
        let function = Function {
            name: ident("label", 3),
            generics: Vec::new(),
            params: Vec::new(),
            return_type: None,
            body: Some(block),
            span: Span::new(0, 39),
        };
        let program = Program {
            items: vec![Item {
                attributes: Vec::new(),
                visibility: Visibility::Private,
                kind: ItemKind::Function(function),
                span: Span::new(0, 39),
            }],
        };

        assert_eq!(
            program.dump(),
            "(program (fn label (block (match score (arm (90..=100) _ \"A\")))))"
        );
    }
}
