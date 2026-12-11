//! Tokeniser for the Kryth programming language.
//!
//! The lexer is a transcription of `docs/spec/lexical.md` and of the block
//! rules in `docs/spec/grammar.md`, both in the Kryth repository. It does not
//! classify keywords: every word is a [`TokenKind::Ident`] and the parser
//! decides, because a keyword set is a grammar concern.
//!
//! The interesting part is indentation. Kryth accepts brace blocks and
//! indentation blocks as two surface forms of the same construct (Kryth
//! decision 0001), and the parser must never learn which was written. So the
//! lexer normalises them here:
//!
//! - a line indented further than the enclosing block emits [`TokenKind::Indent`];
//! - a line indented less emits one [`TokenKind::Dedent`] per level closed;
//! - inside `(`, `[` and `{` the off-side rule is suspended, so newlines and
//!   indentation are insignificant there;
//! - blank lines and comment-only lines never change indentation;
//! - a line that continues an expression opens no block: a line ending in a
//!   binary operator, `,`, `=` or `::`, or a following line that starts with
//!   `.` or `?`, is part of the same statement;
//! - a line break inside a block comment ends the logical line, because Kryth
//!   ends statements at newlines, but it does not change indentation.
//!
//! Known limitations, all documented rather than guessed at:
//!
//! - `r#` raw strings are not accepted, only `r"..."`;
//! - columns count bytes, not display width.

use std::fmt;

/// A single lexical token, with its byte range in the source.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// What the token is.
    pub kind: TokenKind,
    /// Byte offset of the first byte of the token.
    pub start: usize,
    /// Byte offset one past the last byte of the token.
    pub end: usize,
}

/// The lexical categories the parser can see.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// An identifier or a keyword. The lexer does not distinguish them.
    Ident(String),
    /// An integer literal, without its separators.
    Int(i128),
    /// A floating point literal.
    Float(f64),
    /// A string literal, with escapes already decoded.
    Str(String),
    /// A character literal.
    Char(char),
    /// Punctuation and operators, as written.
    Punct(String),
    /// A block opened by indentation.
    Indent,
    /// A block closed by indentation.
    Dedent,
    /// The end of a logical line outside any bracket.
    Newline,
    /// The end of the source.
    Eof,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::Ident(name) => write!(f, "identifier `{name}`"),
            TokenKind::Int(value) => write!(f, "integer `{value}`"),
            TokenKind::Float(value) => write!(f, "float `{value}`"),
            TokenKind::Str(value) => write!(f, "string `{value}`"),
            TokenKind::Char(value) => write!(f, "character `{value}`"),
            TokenKind::Punct(text) => write!(f, "`{text}`"),
            TokenKind::Indent => write!(f, "an indented block"),
            TokenKind::Dedent => write!(f, "the end of an indented block"),
            TokenKind::Newline => write!(f, "the end of a line"),
            TokenKind::Eof => write!(f, "end of file"),
        }
    }
}

/// A lexical error, with the byte offset where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    /// What went wrong, in words a user can act on.
    pub message: String,
    /// Byte offset of the offending character.
    pub offset: usize,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}

impl std::error::Error for LexError {}

const PUNCTUATION: &str = "(){}[],:;.+-*/%<>=!&|?@";

/// Multi-character operators, longest first.
const OPERATORS: [&str; 12] = [
    "..=", "->", "=>", "::", "..", "==", "!=", "<=", ">=", "&&", "||", "+=",
];

/// A tab advances to the next multiple of this many columns.
const TAB_WIDTH: usize = 4;

/// Operators after which a line break continues the expression rather than
/// ending the statement. `:` is deliberately absent: it opens a block.
const CONTINUATION: [&str; 20] = [
    "+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=", "&&", "||", "=", "->", "=>", "::",
    ",", "(", "[",
];

fn decode_escape(escaped: char) -> char {
    match escaped {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        '0' => '\0',
        '\\' => '\\',
        '"' => '"',
        '\'' => '\'',
        other => other,
    }
}

/// A lexer over one source file.
pub struct Lexer<'src> {
    chars: Vec<(usize, char)>,
    pos: usize,
    len: usize,
    /// Indentation columns of the open blocks; always starts with `0`.
    indents: Vec<usize>,
    /// `(` and `[` nesting depth. Inside these, newlines are insignificant.
    depth: usize,
    /// `{` nesting depth. Inside braces the off-side rule is suspended, but a
    /// newline still ends a statement, which is what a brace block needs.
    braces: usize,
    _src: &'src str,
}

impl<'src> Lexer<'src> {
    /// Creates a lexer for `src`. No work happens until [`Lexer::tokenize`].
    pub fn new(src: &'src str) -> Self {
        Self {
            chars: src.char_indices().collect(),
            pos: 0,
            len: src.len(),
            indents: vec![0],
            depth: 0,
            braces: 0,
            _src: src,
        }
    }

    /// Consumes the lexer and returns every token, ending with [`TokenKind::Eof`].
    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        let mut at_line_start = true;

        loop {
            if at_line_start && self.depth == 0 && self.braces == 0 {
                self.open_and_close_blocks(&mut tokens)?;
                at_line_start = false;
            }

            if self.skip_trivia()? && self.depth == 0 {
                push_newline(&mut tokens, self.byte_offset());
                at_line_start = false;
            }

            match self.peek(0) {
                None => break,
                Some('\n') => {
                    self.pos += 1;
                    let continues =
                        continues_expression(&tokens) || self.next_line_starts_with_continuation();
                    // A brace block separates statements by newline even when the
                    // block sits inside a call. Outside braces, a newline only
                    // matters at bracket depth zero.
                    let significant = self.depth == 0 || self.braces > 0;
                    if significant && !continues {
                        push_newline(&mut tokens, self.byte_offset());
                    }
                    at_line_start = !continues && self.braces == 0 && self.depth == 0;
                }
                Some(_) => {
                    let start = self.byte_offset();
                    let kind = self.lex_one(start)?;
                    let end = self.byte_offset();
                    tokens.push(Token { kind, start, end });
                }
            }
        }

        // Close every block still open at the end of the file.
        let end = self.byte_offset();
        while self.indents.len() > 1 {
            self.indents.pop();
            tokens.push(Token {
                kind: TokenKind::Dedent,
                start: end,
                end,
            });
        }

        tokens.push(Token {
            kind: TokenKind::Eof,
            start: end,
            end,
        });
        Ok(tokens)
    }

    /// Measures the indentation of the next line that holds code.
    ///
    /// Blank lines and comment-only lines are skipped, so they cannot open or
    /// close a block. Returns `None` at the end of the file.
    fn measure_indentation(&mut self) -> Result<Option<usize>, LexError> {
        loop {
            let line_start = self.byte_offset();
            let mut column = 0usize;
            let mut saw_tab = false;
            let mut saw_space = false;

            while let Some(ch) = self.peek(0) {
                match ch {
                    ' ' => {
                        column += 1;
                        saw_space = true;
                        self.pos += 1;
                    }
                    '\t' => {
                        column = (column / TAB_WIDTH + 1) * TAB_WIDTH;
                        saw_tab = true;
                        self.pos += 1;
                    }
                    _ => break,
                }
            }

            if saw_tab && saw_space {
                return Err(LexError {
                    message: "mixed tabs and spaces in indentation".to_string(),
                    offset: line_start,
                });
            }

            match self.peek(0) {
                None => return Ok(None),
                // A CRLF line ending is one line ending: step over the CR and let
                // the LF case below do the work.
                Some('\r') if self.peek(1) == Some('\n') => {
                    self.pos += 1;
                }
                Some('\n') => {
                    self.pos += 1;
                }
                Some('/') if self.peek(1) == Some('/') => {
                    while let Some(ch) = self.peek(0) {
                        if ch == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                    if self.peek(0) == Some('\n') {
                        self.pos += 1;
                    }
                }
                Some('/') if self.peek(1) == Some('*') => {
                    self.skip_block_comment()?;
                    // Trailing spaces, and a CRLF ending, still make this a
                    // comment-only line: it must not open or close a block.
                    while matches!(self.peek(0), Some(' ') | Some('\t')) {
                        self.pos += 1;
                    }
                    match self.peek(0) {
                        None => return Ok(None),
                        Some('\r') if self.peek(1) == Some('\n') => self.pos += 2,
                        Some('\n') => self.pos += 1,
                        Some(_) => return Ok(Some(column)),
                    }
                }
                Some(_) => return Ok(Some(column)),
            }
        }
    }

    /// Emits the `Indent` and `Dedent` tokens implied by the next line.
    fn open_and_close_blocks(&mut self, tokens: &mut Vec<Token>) -> Result<(), LexError> {
        let Some(column) = self.measure_indentation()? else {
            return Ok(());
        };
        let open = *self.indents.last().unwrap_or(&0);

        if column > open {
            self.indents.push(column);
            let at = self.byte_offset();
            tokens.push(Token {
                kind: TokenKind::Indent,
                start: at,
                end: at,
            });
            return Ok(());
        }

        if column < open {
            while *self.indents.last().unwrap_or(&0) > column {
                self.indents.pop();
                let at = self.byte_offset();
                tokens.push(Token {
                    kind: TokenKind::Dedent,
                    start: at,
                    end: at,
                });
            }
            if *self.indents.last().unwrap_or(&0) != column {
                return Err(LexError {
                    message: format!("indentation of {column} does not match any open block"),
                    offset: self.byte_offset(),
                });
            }
        }

        Ok(())
    }

    fn byte_offset(&self) -> usize {
        match self.chars.get(self.pos) {
            Some(&(offset, _)) => offset,
            None => self.len,
        }
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).map(|&(_, ch)| ch)
    }

    /// Skips spaces, tabs and comments. Returns true when a block comment
    /// contained a line break, which ends the logical line.
    fn skip_trivia(&mut self) -> Result<bool, LexError> {
        let mut saw_newline = false;
        loop {
            match self.peek(0) {
                Some(' ') | Some('\t') | Some('\r') => self.pos += 1,
                Some('/') if self.peek(1) == Some('/') => {
                    while let Some(ch) = self.peek(0) {
                        if ch == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some('/') if self.peek(1) == Some('*') => {
                    if self.skip_block_comment()? {
                        saw_newline = true;
                    }
                }
                _ => return Ok(saw_newline),
            }
        }
    }

    /// True when the next line starts with something that continues the
    /// previous expression rather than beginning a new statement: a method call,
    /// a `?`, or a closing delimiter on its own line.
    fn next_line_starts_with_continuation(&self) -> bool {
        let mut ahead = 0;
        while matches!(self.peek(ahead), Some(' ') | Some('\t')) {
            ahead += 1;
        }
        matches!(
            self.peek(ahead),
            Some('.') | Some('?') | Some(')') | Some(']') | Some('}')
        )
    }

    /// Skips a `/* ... */` comment. Kryth block comments nest.
    ///
    /// Returns true when the comment contained a line break, so the caller can
    /// keep the statement boundary the source implies.
    fn skip_block_comment(&mut self) -> Result<bool, LexError> {
        let start = self.byte_offset();
        self.pos += 2;
        let mut depth = 1usize;
        let mut saw_newline = false;
        while let Some(ch) = self.peek(0) {
            if ch == '/' && self.peek(1) == Some('*') {
                depth += 1;
                self.pos += 2;
                continue;
            }
            if ch == '*' && self.peek(1) == Some('/') {
                depth -= 1;
                self.pos += 2;
                if depth == 0 {
                    return Ok(saw_newline);
                }
                continue;
            }
            if ch == '\n' {
                saw_newline = true;
            }
            self.pos += 1;
        }
        Err(LexError {
            message: "unterminated block comment".to_string(),
            offset: start,
        })
    }

    fn lex_one(&mut self, start: usize) -> Result<TokenKind, LexError> {
        let ch = self.peek(0).unwrap_or('\0');
        if ch.is_alphabetic() || ch == '_' {
            return self.lex_ident();
        }
        if ch.is_ascii_digit() {
            return self.lex_number(start);
        }
        if ch == '"' {
            return self.lex_string();
        }
        if ch == '\'' {
            return self.lex_char(start);
        }
        self.lex_punct(start)
    }

    fn lex_ident(&mut self) -> Result<TokenKind, LexError> {
        let mut name = String::new();
        while let Some(ch) = self.peek(0) {
            if ch.is_alphanumeric() || ch == '_' {
                name.push(ch);
                self.pos += 1;
            } else {
                break;
            }
        }
        if name == "r" && self.peek(0) == Some('"') {
            return self.lex_raw_string();
        }
        Ok(TokenKind::Ident(name))
    }

    /// `r"..."`: no escape processing, so a backslash is just a backslash.
    fn lex_raw_string(&mut self) -> Result<TokenKind, LexError> {
        let start = self.byte_offset();
        self.pos += 1;
        let mut value = String::new();
        while let Some(ch) = self.peek(0) {
            self.pos += 1;
            if ch == '"' {
                return Ok(TokenKind::Str(value));
            }
            value.push(ch);
        }
        Err(LexError {
            message: "unterminated raw string literal".to_string(),
            offset: start,
        })
    }

    fn lex_number(&mut self, start: usize) -> Result<TokenKind, LexError> {
        let mut text = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek(0) {
            if ch.is_ascii_digit() || ch == '_' {
                text.push(ch);
                self.pos += 1;
            } else {
                break;
            }
        }

        if self.peek(0) == Some('.') {
            if let Some(next) = self.peek(1) {
                if next.is_ascii_digit() {
                    is_float = true;
                    text.push('.');
                    self.pos += 1;
                    while let Some(ch) = self.peek(0) {
                        if ch.is_ascii_digit() || ch == '_' {
                            text.push(ch);
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                }
            }
        }

        // An exponent only counts when digits follow it, so `1.e` stays `1` `.` `e`.
        if matches!(self.peek(0), Some('e') | Some('E')) {
            let signed = matches!(self.peek(1), Some('+') | Some('-'));
            let digits_at = if signed { 2 } else { 1 };
            if self.peek(digits_at).is_some_and(|ch| ch.is_ascii_digit()) {
                is_float = true;
                text.push('e');
                self.pos += 1;
                if signed {
                    if let Some(sign) = self.peek(0) {
                        text.push(sign);
                        self.pos += 1;
                    }
                }
                while let Some(ch) = self.peek(0) {
                    if ch.is_ascii_digit() || ch == '_' {
                        text.push(ch);
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
            }
        }

        let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
        let invalid = || LexError {
            message: format!("invalid numeric literal `{text}`"),
            offset: start,
        };

        if is_float {
            cleaned
                .parse::<f64>()
                .map(TokenKind::Float)
                .map_err(|_| invalid())
        } else {
            cleaned
                .parse::<i128>()
                .map(TokenKind::Int)
                .map_err(|_| invalid())
        }
    }

    fn lex_string(&mut self) -> Result<TokenKind, LexError> {
        let start = self.byte_offset();
        self.pos += 1;
        let mut value = String::new();
        while let Some(ch) = self.peek(0) {
            self.pos += 1;
            match ch {
                '"' => return Ok(TokenKind::Str(value)),
                '\\' => {
                    let Some(escaped) = self.peek(0) else {
                        break;
                    };
                    self.pos += 1;
                    value.push(decode_escape(escaped));
                }
                other => value.push(other),
            }
        }
        Err(LexError {
            message: "unterminated string literal".to_string(),
            offset: start,
        })
    }

    fn lex_char(&mut self, start: usize) -> Result<TokenKind, LexError> {
        self.pos += 1;
        let Some(first) = self.peek(0) else {
            return Err(LexError {
                message: "unterminated character literal".to_string(),
                offset: start,
            });
        };
        self.pos += 1;
        let value = if first == '\\' {
            let Some(escaped) = self.peek(0) else {
                return Err(LexError {
                    message: "unterminated character literal".to_string(),
                    offset: start,
                });
            };
            self.pos += 1;
            decode_escape(escaped)
        } else {
            first
        };

        if self.peek(0) != Some('\'') {
            return Err(LexError {
                message: "a character literal holds exactly one character".to_string(),
                offset: start,
            });
        }
        self.pos += 1;
        Ok(TokenKind::Char(value))
    }

    fn lex_punct(&mut self, start: usize) -> Result<TokenKind, LexError> {
        let window: String = self
            .chars
            .iter()
            .skip(self.pos)
            .take(3)
            .map(|&(_, ch)| ch)
            .collect();

        for operator in OPERATORS {
            if window.starts_with(operator) {
                self.pos += operator.chars().count();
                return Ok(TokenKind::Punct(operator.to_string()));
            }
        }

        let Some(ch) = self.peek(0) else {
            return Err(LexError {
                message: "unexpected end of file".to_string(),
                offset: start,
            });
        };
        if PUNCTUATION.contains(ch) {
            self.pos += 1;
            match ch {
                '(' | '[' => self.depth += 1,
                ')' | ']' => self.depth = self.depth.saturating_sub(1),
                '{' => self.braces += 1,
                '}' => self.braces = self.braces.saturating_sub(1),
                _ => {}
            }
            return Ok(TokenKind::Punct(ch.to_string()));
        }
        Err(LexError {
            message: format!("unexpected character `{ch}`"),
            offset: start,
        })
    }
}

/// True when the last token leaves the expression open.
fn continues_expression(tokens: &[Token]) -> bool {
    match tokens.last() {
        Some(token) => match &token.kind {
            TokenKind::Punct(text) => CONTINUATION.contains(&text.as_str()),
            _ => false,
        },
        None => false,
    }
}

/// Emits a line break, never two in a row and never at the very start.
fn push_newline(tokens: &mut Vec<Token>, at: usize) {
    match tokens.last() {
        Some(last) if matches!(last.kind, TokenKind::Newline) => {}
        Some(_) => tokens.push(Token {
            kind: TokenKind::Newline,
            start: at,
            end: at,
        }),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(source: &str) -> Vec<Token> {
        Lexer::new(source).tokenize().expect("source should lex")
    }

    fn kinds(source: &str) -> Vec<TokenKind> {
        tokens(source).into_iter().map(|token| token.kind).collect()
    }

    /// A compact, readable rendering of the token stream, used by the tests
    /// that care about block structure rather than about literal values.
    fn outline(source: &str) -> String {
        tokens(source)
            .into_iter()
            .filter_map(|token| match token.kind {
                TokenKind::Ident(name) => Some(name),
                TokenKind::Int(value) => Some(value.to_string()),
                TokenKind::Float(value) => Some(value.to_string()),
                TokenKind::Str(value) => Some(format!("{value:?}")),
                TokenKind::Char(value) => Some(format!("{value:?}")),
                TokenKind::Punct(text) => Some(text),
                TokenKind::Indent => Some(">>".to_string()),
                TokenKind::Dedent => Some("<<".to_string()),
                TokenKind::Newline => Some("|".to_string()),
                TokenKind::Eof => None,
            })
            .collect::<Vec<String>>()
            .join(" ")
    }

    #[test]
    fn lexes_a_let_binding() {
        assert_eq!(
            kinds("let x = 1"),
            vec![
                TokenKind::Ident("let".to_string()),
                TokenKind::Ident("x".to_string()),
                TokenKind::Punct("=".to_string()),
                TokenKind::Int(1),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn strips_integer_separators() {
        assert_eq!(kinds("1_000_000")[0], TokenKind::Int(1_000_000));
    }

    #[test]
    fn distinguishes_float_from_field_access() {
        assert_eq!(kinds("3.5")[0], TokenKind::Float(3.5));

        let tokens = kinds("value.field");
        assert_eq!(tokens[1], TokenKind::Punct(".".to_string()));
        assert_eq!(tokens[2], TokenKind::Ident("field".to_string()));
    }

    #[test]
    fn lexes_float_exponents() {
        assert_eq!(kinds("1.0e9")[0], TokenKind::Float(1.0e9));
        assert_eq!(kinds("2.5e-3")[0], TokenKind::Float(2.5e-3));
        assert_eq!(kinds("1E6")[0], TokenKind::Float(1e6));
    }

    #[test]
    fn an_e_without_digits_is_not_an_exponent() {
        assert_eq!(
            kinds("1.e"),
            vec![
                TokenKind::Int(1),
                TokenKind::Punct(".".to_string()),
                TokenKind::Ident("e".to_string()),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn prefers_the_longest_operator() {
        let tokens = kinds("a..=b");
        assert_eq!(tokens[1], TokenKind::Punct("..=".to_string()));
    }

    #[test]
    fn decodes_escapes_in_strings() {
        let tokens = tokens(r#""a\tb""#);
        assert_eq!(tokens[0].kind, TokenKind::Str("a\tb".to_string()));
    }

    #[test]
    fn raw_strings_keep_backslashes() {
        let tokens = tokens(r#"r"a\tb""#);
        assert_eq!(tokens[0].kind, TokenKind::Str("a\\tb".to_string()));
    }

    #[test]
    fn lexes_character_literals() {
        assert_eq!(kinds("'a'")[0], TokenKind::Char('a'));
        assert_eq!(kinds(r"'\n'")[0], TokenKind::Char('\n'));
        assert_eq!(kinds(r"'\''")[0], TokenKind::Char('\''));
    }

    #[test]
    fn rejects_a_multi_character_literal() {
        let error = Lexer::new("'ab'").tokenize().expect_err("should fail");
        assert!(error.message.contains("exactly one character"));
    }

    #[test]
    fn skips_line_comments() {
        assert_eq!(kinds("// nothing here\n1")[0], TokenKind::Int(1));
    }

    #[test]
    fn skips_nested_block_comments() {
        assert_eq!(kinds("/* a /* b */ c */ 2")[0], TokenKind::Int(2));
    }

    #[test]
    fn reports_unterminated_comments_and_strings() {
        assert!(Lexer::new("/* open")
            .tokenize()
            .expect_err("should fail")
            .message
            .contains("unterminated block comment"));
        assert!(Lexer::new(r#""open"#)
            .tokenize()
            .expect_err("should fail")
            .message
            .contains("unterminated string literal"));
    }

    #[test]
    fn spans_are_byte_offsets() {
        let tokens = tokens("ab cd");
        assert_eq!(tokens[0].start, 0);
        assert_eq!(tokens[0].end, 2);
        assert_eq!(tokens[1].start, 3);
    }

    #[test]
    fn emits_a_newline_between_statements() {
        assert_eq!(outline("a\nb"), "a | b");
    }

    #[test]
    fn never_emits_two_newlines_in_a_row() {
        assert_eq!(outline("a\n\n\nb"), "a | b");
    }

    #[test]
    fn emits_indent_and_dedent_for_an_indented_block() {
        assert_eq!(outline("fn main():\n    x\n"), "fn main ( ) : | >> x | <<");
    }

    #[test]
    fn dedents_one_level_per_closed_block() {
        let source = "fn main():\n    if a:\n        b\n    c\n";
        assert_eq!(
            outline(source),
            "fn main ( ) : | >> if a : | >> b | << c | <<"
        );
    }

    #[test]
    fn brace_blocks_suspend_the_off_side_rule_but_not_newlines() {
        assert_eq!(outline("fn main() {\n    x\n}"), "fn main ( ) { | x }");
    }

    #[test]
    fn statements_inside_braces_are_separated_by_newlines() {
        assert_eq!(
            outline("fn main() {\n    let x = 1\n    x\n}"),
            "fn main ( ) { | let x = 1 | x }"
        );
    }

    #[test]
    fn newlines_inside_brackets_are_insignificant() {
        assert_eq!(outline("foo(\n  1,\n  2\n)"), "foo ( 1 , 2 )");
    }

    #[test]
    fn blank_lines_do_not_change_indentation() {
        assert_eq!(
            outline("fn a():\n    x\n\n    y\n"),
            "fn a ( ) : | >> x | y | <<"
        );
    }

    #[test]
    fn comment_only_lines_do_not_change_indentation() {
        assert_eq!(
            outline("fn a():\n    x\n// note\n    y\n"),
            "fn a ( ) : | >> x | y | <<"
        );
    }

    #[test]
    fn an_inconsistent_dedent_is_an_error() {
        let error = Lexer::new("fn a():\n    x\n  y\n")
            .tokenize()
            .expect_err("should fail");
        assert!(error.message.contains("does not match any open block"));
    }

    #[test]
    fn mixed_tabs_and_spaces_are_an_error() {
        let error = Lexer::new("fn a():\n \tx\n")
            .tokenize()
            .expect_err("should fail");
        assert!(error.message.contains("mixed tabs and spaces"));
    }

    #[test]
    fn a_tab_counts_to_the_next_multiple_of_four() {
        // One tab and four spaces are the same column, so this is one block.
        assert_eq!(
            outline("fn a():\n\tx\n    y\n"),
            "fn a ( ) : | >> x | y | <<"
        );
    }

    #[test]
    fn an_expression_continues_after_a_binary_operator() {
        assert_eq!(outline("let x = 1 +\n    2"), "let x = 1 + 2");
    }

    #[test]
    fn an_expression_continues_after_an_equals_sign() {
        assert_eq!(outline("let x =\n    5"), "let x = 5");
    }

    #[test]
    fn a_line_starting_with_a_dot_continues_the_expression() {
        assert_eq!(outline("foo\n    .bar"), "foo . bar");
    }

    #[test]
    fn a_colon_opens_a_block_rather_than_continuing() {
        assert_eq!(outline("fn a():\n    x"), "fn a ( ) : | >> x <<");
    }

    #[test]
    fn a_block_comment_line_does_not_change_indentation() {
        assert_eq!(
            outline("fn a():\n    x\n    /* note */\n    y\n"),
            "fn a ( ) : | >> x | y | <<"
        );
        assert_eq!(
            outline("fn a():\n    x\n/* note */\n    y\n"),
            "fn a ( ) : | >> x | y | <<"
        );
        assert_eq!(
            outline("fn a():\r\n    x\r\n    /* note */   \r\n    y\r\n"),
            "fn a ( ) : | >> x | y | <<"
        );
    }

    #[test]
    fn crlf_blank_lines_do_not_close_a_block() {
        assert_eq!(
            outline("fn a():\r\n    x\r\n\r\n    y\r\n"),
            "fn a ( ) : | >> x | y | <<"
        );
    }

    #[test]
    fn a_line_break_inside_a_block_comment_ends_the_statement() {
        assert_eq!(outline("a /* note\n*/ b"), "a | b");
    }

    #[test]
    fn a_block_nested_in_a_call_still_separates_statements() {
        assert_eq!(
            outline("consume({ let x = 1\n x })"),
            "consume ( { let x = 1 | x } )"
        );
    }

    #[test]
    fn a_multiline_call_inside_a_block_stays_one_statement() {
        assert_eq!(
            outline("fn f() {\n    foo(\n        1,\n        2\n    )\n}"),
            "fn f ( ) { | foo ( 1 , 2 ) }"
        );
    }

    #[test]
    fn every_open_block_is_closed_at_end_of_file() {
        let tokens = kinds("fn a():\n    if b:\n        c");
        let dedents = tokens
            .iter()
            .filter(|kind| matches!(kind, TokenKind::Dedent))
            .count();
        assert_eq!(dedents, 2);
    }
}
