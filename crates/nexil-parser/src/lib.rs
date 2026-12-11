//! Recursive-descent parser for the Kryth programming language.
//!
//! The parser turns the token stream from `nexil-lexer` into the tree in
//! `nexil-ast`. It is a transcription of `docs/spec/grammar.md` in the Kryth
//! repository, including the operator precedence table.
//!
//! What is parsed today:
//!
//! - items: `fn`, `import`, `const`, with `pub` and `pub(pkg)`;
//! - statements: `let`, `var`, assignment, expression statements;
//! - expressions: literals, paths, calls with named arguments, field access,
//!   indexing, unary and binary operators with the documented precedence,
//!   ranges, `if`/`else`, and blocks;
//! - types: paths with generic arguments, references, tuples and `()`.
//!
//! What is recognised but not parsed yet — the parser says so instead of
//! guessing: `struct`, `enum`, `impl`, `trait`, `match`, `try`, `async`, `loop`,
//! closures, attributes, and the `?` operator. Each is named in the diagnostic
//! with a pointer at `ROADMAP.md`.
//!
//! Error recovery is at statement boundaries: one bad statement produces one
//! diagnostic, and the parser resynchronises on the next newline rather than
//! reporting the same mistake ten times.

use nexil_ast::{
    Assign, BinaryOp, Block, ConstDecl, EnumDef, Expr, ExprKind, Field, Function, Ident, ImplBlock,
    ImportDecl, Item, ItemKind, LetStmt, Literal, MatchArm, Mutability, Param, Path, Pattern,
    PatternKind, Program, Stmt, StructDef, StructLiteralField, Type, TypeKind, UnaryOp, Variant,
    Visibility,
};
use nexil_diag::{Diagnostic, Span};
use nexil_lexer::{Token, TokenKind};

/// Parses a whole token stream.
///
/// Returns the tree it managed to build and every diagnostic it produced. A
/// caller should treat any diagnostic of severity `Error` as "do not continue",
/// but the tree is still there to inspect.
pub fn parse(tokens: Vec<Token>) -> (Program, Vec<Diagnostic>) {
    Parser::new(tokens).parse_program()
}

/// Words that are part of the language but not parsed yet.
const NOT_YET: [(&str, &str); 4] = [
    ("trait", "trait declarations"),
    ("try", "try/catch expressions"),
    ("async", "async functions"),
    ("mod", "module declarations"),
];

/// True when a single-segment pattern name should bind rather than name a
/// constant. A lower-case name binds; `UpperCamelCase` names a variant.
fn is_binding_name(name: &str) -> bool {
    match name.chars().next() {
        Some(first) => first.is_lowercase() || first == '_',
        None => false,
    }
}

struct Parser {
    tokens: Vec<Token>,
    /// True while parsing a condition or a loop subject, where `{` opens the
    /// block rather than a struct literal.
    restrict_struct: bool,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    last_end: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            restrict_struct: false,
            pos: 0,
            diagnostics: Vec::new(),
            last_end: 0,
        }
    }

    // ---------------------------------------------------------------- cursor

    fn peek(&self) -> &TokenKind {
        match self.tokens.get(self.pos) {
            Some(token) => &token.kind,
            None => &TokenKind::Eof,
        }
    }

    fn peek_at(&self, ahead: usize) -> &TokenKind {
        match self.tokens.get(self.pos + ahead) {
            Some(token) => &token.kind,
            None => &TokenKind::Eof,
        }
    }

    fn current_start(&self) -> usize {
        match self.tokens.get(self.pos) {
            Some(token) => token.start,
            None => self.last_end,
        }
    }

    fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.last_end.max(start))
    }

    fn advance(&mut self) {
        if let Some(token) = self.tokens.get(self.pos) {
            self.last_end = token.end;
            self.pos += 1;
        }
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek(), TokenKind::Eof)
    }

    fn check_punct(&self, text: &str) -> bool {
        matches!(self.peek(), TokenKind::Punct(found) if found == text)
    }

    fn check_word(&self, word: &str) -> bool {
        matches!(self.peek(), TokenKind::Ident(found) if found == word)
    }

    fn eat_punct(&mut self, text: &str) -> bool {
        if self.check_punct(text) {
            self.advance();
            return true;
        }
        false
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.check_word(word) {
            self.advance();
            return true;
        }
        false
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), TokenKind::Newline) {
            self.advance();
        }
    }

    fn skip_indent(&mut self) -> bool {
        if matches!(self.peek(), TokenKind::Indent) {
            self.advance();
            return true;
        }
        false
    }

    fn skip_dedent(&mut self) -> bool {
        if matches!(self.peek(), TokenKind::Dedent) {
            self.advance();
            return true;
        }
        false
    }

    // --------------------------------------------------------------- errors

    fn error_at(&mut self, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::error(message).at(span));
    }

    fn expected(&mut self, what: &str) -> Option<()> {
        let span = Span::empty(self.current_start());
        let found = self.peek().to_string();
        self.error_at(span, format!("expected {what}, found {found}"));
        None
    }

    /// Skips to the next statement boundary so one mistake is one diagnostic.
    fn recover(&mut self) {
        let mut depth = 0usize;
        while !self.at_eof() {
            match self.peek() {
                TokenKind::Newline if depth == 0 => {
                    self.advance();
                    return;
                }
                TokenKind::Dedent if depth == 0 => {
                    // Consume it: an unmatched Dedent that is not consumed would
                    // make the program loop retry the same token forever.
                    self.advance();
                    return;
                }
                TokenKind::Punct(text) if text == "{" || text == "(" || text == "[" => {
                    depth += 1;
                    self.advance();
                }
                TokenKind::Punct(text) if text == "}" || text == ")" || text == "]" => {
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                    depth -= 1;
                    self.advance();
                }
                _ => self.advance(),
            }
        }
    }

    // ------------------------------------------------------------- program

    fn parse_program(mut self) -> (Program, Vec<Diagnostic>) {
        let mut items = Vec::new();
        self.skip_newlines();
        while !self.at_eof() {
            match self.parse_item() {
                Some(item) => items.push(item),
                None => self.recover(),
            }
            self.skip_newlines();
        }
        (Program { items }, self.diagnostics)
    }

    fn parse_item(&mut self) -> Option<Item> {
        let start = self.current_start();
        if let TokenKind::Ident(word) = self.peek().clone() {
            if let Some((_, what)) = NOT_YET
                .iter()
                .find(|(keyword, _)| *keyword == word.as_str())
            {
                let message = format!("{what} are not parsed yet");
                self.error_at(Span::new(start, start + word.len()), message);
                return None;
            }
        }

        let visibility = self.parse_visibility();

        if self.eat_word("fn") {
            let function = self.parse_function(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Function(function),
                span: self.span_from(start),
            });
        }
        if self.eat_word("import") {
            let import = self.parse_import(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Import(import),
                span: self.span_from(start),
            });
        }
        if self.eat_word("struct") {
            let definition = self.parse_struct(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Struct(definition),
                span: self.span_from(start),
            });
        }
        if self.eat_word("enum") {
            let definition = self.parse_enum(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Enum(definition),
                span: self.span_from(start),
            });
        }
        if self.eat_word("impl") {
            let block = self.parse_impl(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Impl(block),
                span: self.span_from(start),
            });
        }
        if self.eat_word("const") {
            let constant = self.parse_const(start)?;
            return Some(Item {
                attributes: Vec::new(),
                visibility,
                kind: ItemKind::Const(constant),
                span: self.span_from(start),
            });
        }

        self.expected("an item: `fn`, `struct`, `enum`, `impl`, `import` or `const`")?;
        None
    }

    fn parse_visibility(&mut self) -> Visibility {
        if !self.eat_word("pub") {
            return Visibility::Private;
        }
        if self.eat_punct("(") {
            if self.eat_word("pkg") {
                if !self.eat_punct(")") {
                    let _ = self.expected("`)` after `pkg`");
                }
                return Visibility::Package;
            }
            let _ = self.expected("`pkg`");
            return Visibility::Package;
        }
        Visibility::Public
    }

    fn parse_ident(&mut self, what: &str) -> Option<Ident> {
        let start = self.current_start();
        match self.peek().clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Some(Ident::new(name, self.span_from(start)))
            }
            _ => {
                self.expected(what)?;
                None
            }
        }
    }

    fn parse_path(&mut self) -> Option<Path> {
        let start = self.current_start();
        let mut segments = vec![self.parse_ident("a name")?];
        // `::` also introduces an import list, as in `std.io::{println}`. Only
        // take it as a path separator when a name follows.
        while self.check_punct("::") && matches!(self.peek_at(1), TokenKind::Ident(_)) {
            self.advance();
            segments.push(self.parse_ident("a name after `::`")?);
        }
        Some(Path {
            segments,
            span: self.span_from(start),
        })
    }

    // -------------------------------------------------------------- items

    fn parse_function(&mut self, start: usize) -> Option<Function> {
        let name = self.parse_ident("a function name")?;
        let generics = self.parse_generic_names()?;
        let params = self.parse_params()?;
        let return_type = if self.eat_punct("->") {
            Some(self.parse_type()?)
        } else {
            None
        };

        let body = if self.check_punct("{") || self.check_punct(":") {
            Some(self.parse_block()?)
        } else {
            self.expected("a block")?;
            None
        };

        Some(Function {
            name,
            generics,
            params,
            return_type,
            body,
            span: self.span_from(start),
        })
    }

    fn parse_generic_names(&mut self) -> Option<Vec<Ident>> {
        let mut names = Vec::new();
        if !self.eat_punct("<") {
            return Some(names);
        }
        loop {
            names.push(self.parse_ident("a generic parameter")?);
            if self.eat_punct(":") {
                // Bounds are part of the grammar; parsing them is later work.
                self.parse_path()?;
            }
            if self.eat_punct(",") {
                continue;
            }
            break;
        }
        if !self.eat_punct(">") {
            self.expected("`>`")?;
        }
        Some(names)
    }

    fn parse_params(&mut self) -> Option<Vec<Param>> {
        if !self.eat_punct("(") {
            self.expected("`(` after the function name")?;
            return None;
        }
        let mut params = Vec::new();
        while !self.check_punct(")") {
            let start = self.current_start();
            let reference = if self.eat_punct("&") {
                if self.eat_word("mut") {
                    Some(Mutability::Mutable)
                } else {
                    Some(Mutability::Shared)
                }
            } else {
                None
            };
            let name = self.parse_ident("a parameter name")?;
            // `self`, `&self` and `&mut self` are receivers: the type comes from
            // the impl target, so no annotation is written.
            let ty = if name.name == "self" && !self.check_punct(":") {
                None
            } else {
                if !self.eat_punct(":") {
                    self.expected("`:` after the parameter name")?;
                    return None;
                }
                Some(self.parse_type()?)
            };
            let default = if self.eat_punct("=") {
                Some(self.parse_expression()?)
            } else {
                None
            };
            params.push(Param {
                name,
                ty,
                default,
                reference,
                span: self.span_from(start),
            });
            if !self.eat_punct(",") {
                break;
            }
        }
        if !self.eat_punct(")") {
            self.expected("`)`")?;
            return None;
        }
        Some(params)
    }

    fn parse_struct(&mut self, start: usize) -> Option<StructDef> {
        let name = self.parse_ident("a struct name")?;
        let generics = self.parse_generic_names()?;
        if !self.eat_punct("{") {
            self.expected("`{` after the struct name")?;
            return None;
        }
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check_punct("}") {
                break;
            }
            let field_start = self.current_start();
            let field_name = self.parse_ident("a field name")?;
            if !self.eat_punct(":") {
                self.expected("`:` after the field name")?;
                return None;
            }
            let ty = self.parse_type()?;
            fields.push(Field {
                name: field_name,
                ty,
                span: self.span_from(field_start),
            });
            let _ = self.eat_punct(",");
        }
        if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }
        Some(StructDef {
            name,
            generics,
            fields,
            span: self.span_from(start),
        })
    }

    fn parse_enum(&mut self, start: usize) -> Option<EnumDef> {
        let name = self.parse_ident("an enum name")?;
        let generics = self.parse_generic_names()?;
        if !self.eat_punct("{") {
            self.expected("`{` after the enum name")?;
            return None;
        }
        let mut variants = Vec::new();
        loop {
            self.skip_newlines();
            if self.check_punct("}") {
                break;
            }
            let variant_start = self.current_start();
            let variant_name = self.parse_ident("a variant name")?;
            let mut payload = Vec::new();
            if self.eat_punct("(") {
                while !self.check_punct(")") {
                    payload.push(self.parse_type()?);
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                if !self.eat_punct(")") {
                    self.expected("`)`")?;
                    return None;
                }
            }
            variants.push(Variant {
                name: variant_name,
                payload,
                span: self.span_from(variant_start),
            });
            let _ = self.eat_punct(",");
        }
        if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }
        Some(EnumDef {
            name,
            generics,
            variants,
            span: self.span_from(start),
        })
    }

    fn parse_impl(&mut self, start: usize) -> Option<ImplBlock> {
        let generics = self.parse_generic_names()?;
        let target = self.parse_type()?;
        // The grammar writes `impl Type : Trait`, not Rust's `impl Trait for Type`.
        let trait_path = if self.eat_punct(":") {
            Some(self.parse_path()?)
        } else {
            None
        };
        if !self.eat_punct("{") {
            self.expected("`{` after the impl target")?;
            return None;
        }
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.check_punct("}") {
                break;
            }
            let item_start = self.current_start();
            let _ = self.parse_visibility();
            if !self.eat_word("fn") {
                self.expected("a function inside the impl block")?;
                return None;
            }
            items.push(self.parse_function(item_start)?);
        }
        if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }
        Some(ImplBlock {
            generics,
            target,
            trait_path,
            items,
            span: self.span_from(start),
        })
    }

    fn parse_import(&mut self, start: usize) -> Option<ImportDecl> {
        let path = self.parse_path()?;
        let mut items = Vec::new();
        if self.check_punct("::") {
            self.advance();
            if self.eat_punct("{") {
                while !self.check_punct("}") {
                    items.push(self.parse_ident("an imported name")?);
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                if !self.eat_punct("}") {
                    self.expected("`}`")?;
                    return None;
                }
            }
        }
        let alias = if self.eat_word("as") {
            Some(self.parse_ident("an alias")?)
        } else {
            None
        };
        Some(ImportDecl {
            path,
            items,
            alias,
            span: self.span_from(start),
        })
    }

    fn parse_const(&mut self, start: usize) -> Option<ConstDecl> {
        let name = self.parse_ident("a constant name")?;
        let ty = if self.eat_punct(":") {
            Some(self.parse_type()?)
        } else {
            None
        };
        if !self.eat_punct("=") {
            self.expected("`=` in a constant declaration")?;
            return None;
        }
        let value = self.parse_expression()?;
        Some(ConstDecl {
            name,
            ty,
            value,
            span: self.span_from(start),
        })
    }

    // --------------------------------------------------------------- types

    fn parse_type(&mut self) -> Option<Type> {
        let start = self.current_start();

        if self.eat_punct("&") {
            let mutability = if self.eat_word("mut") {
                Mutability::Mutable
            } else {
                Mutability::Shared
            };
            let inner = self.parse_type()?;
            return Some(Type::new(
                TypeKind::Reference {
                    mutability,
                    inner: Box::new(inner),
                },
                self.span_from(start),
            ));
        }

        if self.eat_punct("(") {
            if self.eat_punct(")") {
                return Some(Type::new(TypeKind::Unit, self.span_from(start)));
            }
            let mut elements = vec![self.parse_type()?];
            while self.eat_punct(",") {
                elements.push(self.parse_type()?);
            }
            if !self.eat_punct(")") {
                self.expected("`)`")?;
                return None;
            }
            return Some(Type::new(TypeKind::Tuple(elements), self.span_from(start)));
        }

        let path = self.parse_path()?;
        let mut arguments = Vec::new();
        if self.eat_punct("<") {
            while !self.check_punct(">") {
                arguments.push(self.parse_type()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
            if !self.eat_punct(">") {
                self.expected("`>`")?;
                return None;
            }
        }
        Some(Type::new(
            TypeKind::Path(path, arguments),
            self.span_from(start),
        ))
    }

    // -------------------------------------------------------------- blocks

    fn parse_block(&mut self) -> Option<Block> {
        let start = self.current_start();
        if self.eat_punct("{") {
            return self.parse_block_body(start, false);
        }
        if self.eat_punct(":") {
            self.skip_newlines();
            if !self.skip_indent() {
                self.expected("an indented block after `:`")?;
                return None;
            }
            return self.parse_block_body(start, true);
        }
        self.expected("a block")?;
        None
    }

    fn at_block_end(&self, indented: bool) -> bool {
        if indented {
            matches!(self.peek(), TokenKind::Dedent | TokenKind::Eof)
        } else {
            self.check_punct("}") || self.at_eof()
        }
    }

    fn parse_block_body(&mut self, start: usize, indented: bool) -> Option<Block> {
        let mut statements = Vec::new();
        let mut tail = None;

        loop {
            self.skip_newlines();
            if self.at_block_end(indented) {
                break;
            }

            if self.check_word("let") || self.check_word("var") {
                let is_var = self.check_word("var");
                match self.parse_binding(is_var, indented) {
                    Some(statement) => statements.push(statement),
                    None => self.recover_in_block(indented),
                }
                continue;
            }

            let statement_start = self.current_start();
            let Some(expression) = self.parse_expression() else {
                self.recover_in_block(indented);
                continue;
            };

            if self.eat_punct("=") {
                match self.parse_expression() {
                    Some(value) => statements.push(Stmt::Assign(Assign {
                        target: expression,
                        value,
                        span: self.span_from(statement_start),
                    })),
                    None => self.recover_in_block(indented),
                }
                let _ = self.expect_statement_end(indented);
                continue;
            }

            // A newline before the closing brace still leaves this expression in
            // tail position, which is what makes implicit returns work.
            let saved = self.pos;
            self.skip_newlines();
            if self.at_block_end(indented) {
                tail = Some(Box::new(expression));
                break;
            }
            self.pos = saved;

            statements.push(Stmt::Expr(expression));
            let _ = self.expect_statement_end(indented);
        }

        if indented {
            let _ = self.skip_dedent();
        } else if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }

        Some(Block {
            statements,
            tail,
            span: self.span_from(start),
        })
    }

    /// Consumes the end of a statement. Returns false when the parser is lost.
    fn expect_statement_end(&mut self, indented: bool) -> Option<bool> {
        if matches!(self.peek(), TokenKind::Newline) {
            self.skip_newlines();
            return Some(true);
        }
        if self.at_block_end(indented) {
            return Some(true);
        }
        if matches!(self.peek(), TokenKind::Dedent) {
            return Some(true);
        }
        self.expected("the end of the statement")?;
        Some(false)
    }

    /// Skips to the end of the current statement without leaving the block.
    fn recover_in_block(&mut self, indented: bool) {
        while !self.at_eof() {
            if self.at_block_end(indented) || matches!(self.peek(), TokenKind::Newline) {
                return;
            }
            self.advance();
        }
    }

    fn parse_binding(&mut self, is_var: bool, indented: bool) -> Option<Stmt> {
        let start = self.current_start();
        self.advance();
        let pattern = self.parse_pattern()?;
        let ty = if self.eat_punct(":") {
            Some(self.parse_type()?)
        } else {
            None
        };
        if !self.eat_punct("=") {
            self.expected("`=` in a binding")?;
            return None;
        }
        let value = self.parse_expression()?;
        let _ = self.expect_statement_end(indented);
        let binding = LetStmt {
            pattern,
            ty,
            value,
            span: self.span_from(start),
        };
        Some(if is_var {
            Stmt::Var(binding)
        } else {
            Stmt::Let(binding)
        })
    }

    fn parse_pattern(&mut self) -> Option<Pattern> {
        let start = self.current_start();

        if self.eat_word("_") {
            return Some(Pattern::new(PatternKind::Wildcard, self.span_from(start)));
        }

        if self.check_punct("(") {
            self.advance();
            let mut elements = Vec::new();
            while !self.check_punct(")") {
                elements.push(self.parse_pattern()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
            if !self.eat_punct(")") {
                self.expected("`)`")?;
                return None;
            }
            return Some(Pattern::new(
                PatternKind::Tuple(elements),
                self.span_from(start),
            ));
        }

        if let Some(literal) = self.try_literal() {
            if self.check_punct("..") || self.check_punct("..=") {
                let inclusive = self.eat_punct("..=");
                if !inclusive {
                    let _ = self.eat_punct("..");
                }
                let Some(end) = self.try_literal() else {
                    self.expected("a literal after the range operator")?;
                    return None;
                };
                return Some(Pattern::new(
                    PatternKind::Range {
                        start: literal,
                        end,
                        inclusive,
                    },
                    self.span_from(start),
                ));
            }
            return Some(Pattern::new(
                PatternKind::Literal(literal),
                self.span_from(start),
            ));
        }

        let path = self.parse_path()?;

        if self.check_punct("(") {
            self.advance();
            let mut payload = Vec::new();
            while !self.check_punct(")") {
                payload.push(self.parse_pattern()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
            if !self.eat_punct(")") {
                self.expected("`)`")?;
                return None;
            }
            return Some(Pattern::new(
                PatternKind::Variant { path, payload },
                self.span_from(start),
            ));
        }

        // A single lower-case name binds; anything else names a constant or a
        // variant. Resolution would decide this properly; the case convention is
        // the provisional rule until then.
        if path.segments.len() == 1 && is_binding_name(&path.segments[0].name) {
            return Some(Pattern::new(
                PatternKind::Binding(path.segments[0].clone()),
                self.span_from(start),
            ));
        }

        Some(Pattern::new(PatternKind::Path(path), self.span_from(start)))
    }

    fn try_literal(&mut self) -> Option<Literal> {
        let literal = match self.peek() {
            TokenKind::Int(value) => Literal::Int(*value),
            TokenKind::Float(value) => Literal::Float(*value),
            TokenKind::Str(value) => Literal::Str(value.clone()),
            TokenKind::Char(value) => Literal::Char(*value),
            TokenKind::Ident(word) if word == "true" => Literal::Bool(true),
            TokenKind::Ident(word) if word == "false" => Literal::Bool(false),
            _ => return None,
        };
        self.advance();
        Some(literal)
    }

    // --------------------------------------------------------- expressions

    fn parse_expression(&mut self) -> Option<Expr> {
        self.parse_binary(0)
    }

    /// Parses an expression in a position where `{` must open a block.
    fn parse_condition(&mut self) -> Option<Expr> {
        let saved = self.restrict_struct;
        self.restrict_struct = true;
        let result = self.parse_expression();
        self.restrict_struct = saved;
        result
    }

    fn parse_binary(&mut self, min_precedence: u8) -> Option<Expr> {
        let mut left = self.parse_unary()?;

        while let Some((operator, precedence)) = self.binary_operator() {
            if precedence < min_precedence {
                break;
            }
            let is_range = matches!(operator, BinaryOp::Range | BinaryOp::RangeInclusive);
            self.advance();

            if is_range {
                let start_span = left.span;
                let left_boxed = Box::new(left);
                // `start..` with nothing after it is an open-ended range.
                let end = if self.starts_expression() {
                    Some(Box::new(self.parse_binary(precedence + 1)?))
                } else {
                    None
                };
                let span = match &end {
                    Some(right) => start_span.merge(right.span),
                    None => start_span,
                };
                left = Expr::new(
                    ExprKind::Range {
                        start: Some(left_boxed),
                        end,
                        inclusive: operator == BinaryOp::RangeInclusive,
                    },
                    span,
                );
                continue;
            }

            let right = self.parse_binary(precedence + 1)?;
            let span = left.span.merge(right.span);
            left = Expr::new(
                ExprKind::Binary {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }

        Some(left)
    }

    /// True when the next token can begin an expression.
    fn starts_expression(&self) -> bool {
        match self.peek() {
            TokenKind::Int(_)
            | TokenKind::Float(_)
            | TokenKind::Str(_)
            | TokenKind::Char(_)
            | TokenKind::Ident(_) => true,
            TokenKind::Punct(text) => {
                matches!(text.as_str(), "(" | "-" | "!" | "&" | "*" | ".." | "..=")
            }
            _ => false,
        }
    }

    /// The precedence table from `docs/spec/grammar.md`, highest level last.
    fn binary_operator(&self) -> Option<(BinaryOp, u8)> {
        let TokenKind::Punct(text) = self.peek() else {
            return None;
        };
        let pair = match text.as_str() {
            "||" => (BinaryOp::Or, 1),
            "&&" => (BinaryOp::And, 2),
            "==" => (BinaryOp::Eq, 3),
            "!=" => (BinaryOp::NotEq, 3),
            "<" => (BinaryOp::Less, 4),
            "<=" => (BinaryOp::LessEq, 4),
            ">" => (BinaryOp::Greater, 4),
            ">=" => (BinaryOp::GreaterEq, 4),
            ".." => (BinaryOp::Range, 5),
            "..=" => (BinaryOp::RangeInclusive, 5),
            "+" => (BinaryOp::Add, 6),
            "-" => (BinaryOp::Sub, 6),
            "*" => (BinaryOp::Mul, 7),
            "/" => (BinaryOp::Div, 7),
            "%" => (BinaryOp::Rem, 7),
            _ => return None,
        };
        Some(pair)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        let start = self.current_start();

        if self.eat_punct("-") {
            let operand = self.parse_unary()?;
            return Some(self.unary(UnaryOp::Negate, operand, start));
        }
        if self.eat_punct("!") {
            let operand = self.parse_unary()?;
            return Some(self.unary(UnaryOp::Not, operand, start));
        }
        if self.eat_punct("*") {
            let operand = self.parse_unary()?;
            return Some(self.unary(UnaryOp::Deref, operand, start));
        }
        if self.eat_punct("&") {
            let operator = if self.eat_word("mut") {
                UnaryOp::RefMut
            } else {
                UnaryOp::Ref
            };
            let operand = self.parse_unary()?;
            return Some(self.unary(operator, operand, start));
        }

        self.parse_postfix()
    }

    fn unary(&self, operator: UnaryOp, operand: Expr, start: usize) -> Expr {
        let span = self.span_from(start);
        Expr::new(
            ExprKind::Unary {
                operator,
                operand: Box::new(operand),
            },
            span,
        )
    }

    fn parse_postfix(&mut self) -> Option<Expr> {
        let mut expression = self.parse_primary()?;

        loop {
            if self.check_punct("(") {
                self.advance();
                let arguments = self.parse_arguments()?;
                let span = expression
                    .span
                    .merge(Span::new(self.last_end, self.last_end));
                expression = Expr::new(
                    ExprKind::Call {
                        callee: Box::new(expression),
                        arguments,
                    },
                    span,
                );
                continue;
            }
            if self.check_punct(".") {
                self.advance();
                let name = self.parse_ident("a field name")?;
                let span = expression.span.merge(name.span);
                expression = Expr::new(
                    ExprKind::Field {
                        base: Box::new(expression),
                        name,
                    },
                    span,
                );
                continue;
            }
            if self.check_punct("?") {
                self.advance();
                let span = expression
                    .span
                    .merge(Span::new(self.last_end, self.last_end));
                expression = Expr::new(ExprKind::Propagate(Box::new(expression)), span);
                continue;
            }
            if self.check_punct("[") {
                self.advance();
                let index = self.parse_expression()?;
                if !self.eat_punct("]") {
                    self.expected("`]`")?;
                    return None;
                }
                let span = expression
                    .span
                    .merge(Span::new(self.last_end, self.last_end));
                expression = Expr::new(
                    ExprKind::Index {
                        base: Box::new(expression),
                        index: Box::new(index),
                    },
                    span,
                );
                continue;
            }
            break;
        }

        Some(expression)
    }

    fn parse_arguments(&mut self) -> Option<Vec<nexil_ast::Argument>> {
        let mut arguments = Vec::new();
        while !self.check_punct(")") {
            let start = self.current_start();
            let name = match (self.peek().clone(), self.peek_at(1).clone()) {
                (TokenKind::Ident(name), TokenKind::Punct(text)) if text == "=" => {
                    self.advance();
                    self.advance();
                    Some(Ident::new(name, self.span_from(start)))
                }
                _ => None,
            };
            let value = self.parse_expression()?;
            arguments.push(nexil_ast::Argument {
                name,
                value,
                span: self.span_from(start),
            });
            if !self.eat_punct(",") {
                break;
            }
        }
        if !self.eat_punct(")") {
            self.expected("`)` after the arguments")?;
            return None;
        }
        Some(arguments)
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        let start = self.current_start();

        match self.peek().clone() {
            TokenKind::Int(value) => {
                self.advance();
                Some(Expr::new(ExprKind::Int(value), self.span_from(start)))
            }
            TokenKind::Float(value) => {
                self.advance();
                Some(Expr::new(ExprKind::Float(value), self.span_from(start)))
            }
            TokenKind::Str(value) => {
                self.advance();
                Some(Expr::new(ExprKind::Str(value), self.span_from(start)))
            }
            TokenKind::Char(value) => {
                self.advance();
                Some(Expr::new(ExprKind::Char(value), self.span_from(start)))
            }
            TokenKind::Ident(word) => {
                if word == "true" || word == "false" {
                    self.advance();
                    return Some(Expr::new(
                        ExprKind::Bool(word == "true"),
                        self.span_from(start),
                    ));
                }
                if word == "if" {
                    return self.parse_if(start);
                }
                if word == "for" {
                    return self.parse_for(start);
                }
                if word == "while" {
                    return self.parse_while(start);
                }
                if word == "loop" {
                    return self.parse_loop(start);
                }
                if word == "match" {
                    return self.parse_match(start);
                }
                if word == "break" {
                    self.advance();
                    let value = if self.starts_expression() {
                        Some(Box::new(self.parse_expression()?))
                    } else {
                        None
                    };
                    return Some(Expr::new(ExprKind::Break(value), self.span_from(start)));
                }
                if word == "continue" {
                    self.advance();
                    return Some(Expr::new(ExprKind::Continue, self.span_from(start)));
                }
                if let Some((_, what)) = NOT_YET
                    .iter()
                    .find(|(keyword, _)| *keyword == word.as_str())
                {
                    let message = format!("{what} are not parsed yet");
                    self.error_at(Span::new(start, start + word.len()), message);
                    return None;
                }
                let path = self.parse_path()?;
                if self.looks_like_struct_literal() {
                    return self.parse_struct_literal(start, path);
                }
                Some(Expr::new(ExprKind::Path(path), self.span_from(start)))
            }
            TokenKind::Punct(text) if text == ".." || text == "..=" => {
                let inclusive = text == "..=";
                self.advance();
                let end = if self.starts_expression() {
                    Some(Box::new(self.parse_binary(6)?))
                } else {
                    None
                };
                Some(Expr::new(
                    ExprKind::Range {
                        start: None,
                        end,
                        inclusive,
                    },
                    self.span_from(start),
                ))
            }
            TokenKind::Punct(text) if text == "(" => {
                self.advance();
                if self.eat_punct(")") {
                    return Some(Expr::new(ExprKind::Unit, self.span_from(start)));
                }
                let inner = self.parse_expression()?;
                if !self.eat_punct(")") {
                    self.expected("`)`")?;
                    return None;
                }
                Some(inner)
            }
            TokenKind::Punct(text) if text == "{" => {
                let block = self.parse_block()?;
                Some(Expr::new(ExprKind::Block(block), self.span_from(start)))
            }
            _ => {
                self.expected("an expression")?;
                None
            }
        }
    }

    fn looks_like_struct_literal(&self) -> bool {
        if self.restrict_struct || !self.check_punct("{") {
            return false;
        }
        // `Name {}` or `Name { field: value }`.
        matches!(self.peek_at(1), TokenKind::Punct(text) if text == "}")
            || (matches!(self.peek_at(1), TokenKind::Ident(_))
                && matches!(self.peek_at(2), TokenKind::Punct(text) if text == ":"))
    }

    fn parse_struct_literal(&mut self, start: usize, path: Path) -> Option<Expr> {
        if !self.eat_punct("{") {
            return None;
        }
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if self.check_punct("}") {
                break;
            }
            let field_start = self.current_start();
            let name = self.parse_ident("a field name")?;
            if !self.eat_punct(":") {
                self.expected("`:` after the field name")?;
                return None;
            }
            let value = self.parse_expression()?;
            fields.push(StructLiteralField {
                name,
                value,
                span: self.span_from(field_start),
            });
            if !self.eat_punct(",") {
                break;
            }
        }
        if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }
        Some(Expr::new(
            ExprKind::StructLiteral { path, fields },
            self.span_from(start),
        ))
    }

    fn parse_for(&mut self, start: usize) -> Option<Expr> {
        self.advance();
        let pattern = self.parse_pattern()?;
        if !self.eat_word("in") {
            self.expected("`in` after the loop pattern")?;
            return None;
        }
        let iterable = self.parse_condition()?;
        let body = self.parse_block()?;
        Some(Expr::new(
            ExprKind::For {
                pattern,
                iterable: Box::new(iterable),
                body,
            },
            self.span_from(start),
        ))
    }

    fn parse_while(&mut self, start: usize) -> Option<Expr> {
        self.advance();
        let condition = self.parse_condition()?;
        let body = self.parse_block()?;
        Some(Expr::new(
            ExprKind::While {
                condition: Box::new(condition),
                body,
            },
            self.span_from(start),
        ))
    }

    fn parse_loop(&mut self, start: usize) -> Option<Expr> {
        self.advance();
        let body = self.parse_block()?;
        Some(Expr::new(ExprKind::Loop { body }, self.span_from(start)))
    }

    fn parse_match(&mut self, start: usize) -> Option<Expr> {
        self.advance();
        let scrutinee = self.parse_condition()?;
        if !self.eat_punct("{") {
            self.expected("`{` after the match subject")?;
            return None;
        }
        let mut arms = Vec::new();
        loop {
            self.skip_newlines();
            if self.check_punct("}") || self.at_eof() {
                break;
            }
            let arm_start = self.current_start();
            let pattern = self.parse_pattern()?;
            let guard = if self.eat_word("if") {
                Some(self.parse_expression()?)
            } else {
                None
            };
            if !self.eat_punct("=>") {
                self.expected("`=>` after the pattern")?;
                return None;
            }
            let body = self.parse_expression()?;
            arms.push(MatchArm {
                pattern,
                guard,
                body,
                span: self.span_from(arm_start),
            });
            let _ = self.eat_punct(",");
        }
        if !self.eat_punct("}") {
            self.expected("`}`")?;
            return None;
        }
        Some(Expr::new(
            ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            self.span_from(start),
        ))
    }

    fn parse_if(&mut self, start: usize) -> Option<Expr> {
        self.advance();
        let condition = self.parse_condition()?;
        let then_block = self.parse_block()?;

        let else_branch = if self.eat_word("else") {
            if self.check_word("if") {
                let nested_start = self.current_start();
                Some(Box::new(self.parse_if(nested_start)?))
            } else {
                let block = self.parse_block()?;
                let span = block.span;
                Some(Box::new(Expr::new(ExprKind::Block(block), span)))
            }
        } else {
            None
        };

        Some(Expr::new(
            ExprKind::If {
                condition: Box::new(condition),
                then_block,
                else_branch,
            },
            self.span_from(start),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexil_lexer::Lexer;

    fn parse_source(source: &str) -> (Program, Vec<Diagnostic>) {
        let tokens = Lexer::new(source).tokenize().expect("source should lex");
        parse(tokens)
    }

    fn parse_ok(source: &str) -> Program {
        let (program, diagnostics) = parse_source(source);
        assert!(
            diagnostics.is_empty(),
            "expected no diagnostics, got {diagnostics:?}"
        );
        program
    }

    fn dump(source: &str) -> String {
        parse_ok(source).dump()
    }

    #[test]
    fn parses_a_minimal_main() {
        assert_eq!(dump("fn main() {\n}\n"), "(program (fn main (block)))");
    }

    #[test]
    fn parses_a_function_with_parameters_and_a_return_type() {
        assert_eq!(
            dump("fn add(a: Int, b: Int) -> Int {\n    a + b\n}\n"),
            "(program (fn add (params (a Int) (b Int)) (returns Int) (block (+ a b))))"
        );
    }

    #[test]
    fn parses_an_indented_block() {
        assert_eq!(
            dump("fn main():\n    let x = 1\n"),
            "(program (fn main (block (let x 1))))"
        );
    }

    #[test]
    fn respects_operator_precedence() {
        assert_eq!(
            dump("fn main() {\n    1 + 2 * 3\n}\n"),
            "(program (fn main (block (+ 1 (* 2 3)))))"
        );
        assert_eq!(
            dump("fn main() {\n    (1 + 2) * 3\n}\n"),
            "(program (fn main (block (* (+ 1 2) 3))))"
        );
        assert_eq!(
            dump("fn main() {\n    a || b && c\n}\n"),
            "(program (fn main (block (|| a (&& b c)))))"
        );
    }

    #[test]
    fn parses_a_range_as_a_range() {
        assert_eq!(
            dump("fn main() {\n    0..10\n}\n"),
            "(program (fn main (block (range 0 10))))"
        );
        assert_eq!(
            dump("fn main() {\n    0..=10\n}\n"),
            "(program (fn main (block (range= 0 10))))"
        );
    }

    #[test]
    fn parses_calls_with_named_arguments() {
        assert_eq!(
            dump("fn main() {\n    greet(name = \"Ada\")\n}\n"),
            "(program (fn main (block (call greet (name \"Ada\")))))"
        );
    }

    #[test]
    fn parses_field_access_and_indexing() {
        assert_eq!(
            dump("fn main() {\n    player.health\n}\n"),
            "(program (fn main (block (field player health))))"
        );
        assert_eq!(
            dump("fn main() {\n    items[0]\n}\n"),
            "(program (fn main (block (index items 0))))"
        );
    }

    #[test]
    fn parses_if_else_as_an_expression() {
        assert_eq!(
            dump("fn main() {\n    if a > b { a } else { b }\n}\n"),
            "(program (fn main (block (if (> a b) (block a) (block b)))))"
        );
    }

    #[test]
    fn parses_an_import_with_items() {
        assert_eq!(
            dump("import std::io::{println, read_line}\n"),
            "(program (import std::io))"
        );
    }

    #[test]
    fn parses_a_visibility_modifier() {
        let program = parse_ok("pub fn main() {\n}\n");
        assert_eq!(program.items[0].visibility, Visibility::Public);

        let program = parse_ok("pub(pkg) fn helper() {\n}\n");
        assert_eq!(program.items[0].visibility, Visibility::Package);
    }

    #[test]
    fn parses_a_reference_type_and_parameter() {
        assert_eq!(
            dump("fn total(items: &Vector<Int>) -> Int {\n    0\n}\n"),
            "(program (fn total (params (items &Vector<Int>)) (returns Int) (block 0)))"
        );
    }

    #[test]
    fn parses_an_assignment_statement() {
        assert_eq!(
            dump("fn main() {\n    x = 1\n}\n"),
            "(program (fn main (block (assign x 1))))"
        );
    }

    #[test]
    fn reports_a_missing_block_without_panicking() {
        let (_, diagnostics) = parse_source("fn main()\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("block"));
    }

    #[test]
    fn one_bad_statement_is_one_diagnostic() {
        let (_, diagnostics) = parse_source("fn main() {\n    let = 1\n    let y = 2\n}\n");
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn names_what_is_not_parsed_yet() {
        let (_, diagnostics) = parse_source("trait Display {\n}\n");
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("not parsed yet"));
    }

    #[test]
    fn parses_a_struct() {
        assert_eq!(
            dump("struct Player {\n    name: String,\n    health: Int,\n}\n"),
            "(program (struct Player (name String) (health Int)))"
        );
    }

    #[test]
    fn parses_an_impl_block() {
        assert_eq!(
            dump("impl Player {\n    fn new() -> Player {\n        Player { health: 100 }\n    }\n}\n"),
            "(program (impl Player (fn new (returns Player) (block (struct-literal Player (health 100))))))"
        );
    }

    #[test]
    fn parses_an_enum_and_a_match() {
        let source = "fn label(s: State) -> String {\n    match s {\n        State::On(n) => \"on\",\n        State::Off => \"off\",\n        _ => \"unknown\",\n    }\n}\n";
        assert_eq!(
            dump(source),
            "(program (fn label (params (s State)) (returns String) (block (match s (arm (State::On n) _ \"on\") (arm State::Off _ \"off\") (arm _ _ \"unknown\")))))"
        );
    }

    #[test]
    fn parses_a_match_guard() {
        let source = "fn f(x: Int) -> Int {\n    match x {\n        n if n > 0 => 1,\n        _ => 0,\n    }\n}\n";
        assert_eq!(
            dump(source),
            "(program (fn f (params (x Int)) (returns Int) (block (match x (arm n (> n 0) 1) (arm _ _ 0)))))"
        );
    }

    #[test]
    fn parses_an_empty_struct_literal() {
        assert_eq!(
            dump("fn main() {\n    let e = Empty {}\n}\n"),
            "(program (fn main (block (let e (struct-literal Empty)))))"
        );
    }

    #[test]
    fn a_condition_brace_opens_a_block_not_a_struct_literal() {
        assert_eq!(
            dump("fn main() {\n    if flag {\n        1\n    }\n}\n"),
            "(program (fn main (block (if flag (block 1)))))"
        );
    }

    #[test]
    fn parses_a_for_loop() {
        assert_eq!(
            dump("fn main() {\n    for n in 1..=20 {\n        println(n)\n    }\n}\n"),
            "(program (fn main (block (for n (range= 1 20) (block (call println n))))))"
        );
    }

    #[test]
    fn parses_a_while_loop_and_break() {
        assert_eq!(
            dump("fn main() {\n    while running {\n        break\n    }\n}\n"),
            "(program (fn main (block (while running (block (break))))))"
        );
    }

    #[test]
    fn parses_loop_and_continue() {
        assert_eq!(
            dump("fn main() {\n    loop {\n        continue\n    }\n}\n"),
            "(program (fn main (block (loop (block (continue))))))"
        );
    }

    #[test]
    fn parses_the_propagate_operator() {
        assert_eq!(
            dump("fn start() -> Int {\n    read_config()?\n}\n"),
            "(program (fn start (returns Int) (block (? (call read_config)))))"
        );
    }

    #[test]
    fn parses_a_break_with_a_value() {
        assert_eq!(
            dump("fn main() {\n    loop {\n        break 1\n    }\n}\n"),
            "(program (fn main (block (loop (block (break 1))))))"
        );
    }

    #[test]
    fn parses_a_selective_import() {
        assert_eq!(dump("import a::b::{c, d}\n"), "(program (import a::b))");
    }

    #[test]
    fn parses_ranges_with_omitted_bounds() {
        assert_eq!(
            dump("fn main() {\n    ..10\n}\n"),
            "(program (fn main (block (range _ 10))))"
        );
        assert_eq!(
            dump("fn main() {\n    0..\n}\n"),
            "(program (fn main (block (range 0 _))))"
        );
    }

    #[test]
    fn an_unmatched_closing_brace_does_not_hang() {
        let (_, diagnostics) = parse_source("}\nfn main() {\n}\n");
        assert!(!diagnostics.is_empty());
    }

    #[test]
    fn package_visibility_requires_its_closing_parenthesis() {
        let (_, diagnostics) = parse_source("pub(pkg fn helper() {\n}\n");
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    fn assert_parses(name: &str, source: &str) {
        let (program, diagnostics) = parse_source(source);
        assert!(diagnostics.is_empty(), "{name} produced {diagnostics:?}");
        assert!(!program.items.is_empty(), "{name} produced no items");
    }

    /// The parser is only useful if it reads the programs the language
    /// repository actually ships. These are those files, verbatim.
    #[test]
    fn parses_the_kryth_examples() {
        let hello = "// Example: illustrative, not normative.\nimport std::io::{println}\n\nfn main() {\n    println(\"hello from Kryth\")\n}\n";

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

        assert_parses("hello", hello);
        assert_parses("fizzbuzz", fizzbuzz);
        assert_parses("player", player);
    }

    #[test]
    fn parses_a_method_receiver() {
        assert_eq!(
            dump("impl Player {\n    fn hit(&mut self, n: Int) {\n        x\n    }\n}\n"),
            "(program (impl Player (fn hit (params (self _) (n Int)) (block x))))"
        );
    }

    #[test]
    fn parses_the_hello_conformance_case() {
        let source = "import std::io::{println}\n\nfn main() {\n    println(\"hello\")\n}\n";
        let (program, diagnostics) = parse_source(source);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(program.items.len(), 2);
    }
}
