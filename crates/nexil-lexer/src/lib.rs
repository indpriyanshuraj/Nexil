//! Tokeniser for the Kryth programming language.
//!
//! The lexer is a transcription of `docs/spec/lexical.md` in the Kryth
//! repository. It does not classify keywords: every word is an [`TokenKind::Ident`]
//! and the parser decides whether it is a keyword, because a keyword set is a
//! grammar concern and belongs with the grammar.
//!
//! This is a skeleton. Not yet implemented:
//!
//! - `INDENT`/`DEDENT` tokens for indentation blocks (Kryth decision 0001);
//! - raw strings, character literals, block comments, Unicode escapes;
//! - float exponents (`1.0e9`);
//! - interning of identifiers and punctuation.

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
    /// Punctuation and operators, as written.
    Punct(String),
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
            TokenKind::Punct(text) => write!(f, "`{text}`"),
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

/// A lexer over one source file.
pub struct Lexer<'src> {
    chars: Vec<(usize, char)>,
    pos: usize,
    len: usize,
    _src: &'src str,
}

impl<'src> Lexer<'src> {
    /// Creates a lexer for `src`. No work happens until [`Lexer::tokenize`].
    pub fn new(src: &'src str) -> Self {
        Self {
            chars: src.char_indices().collect(),
            pos: 0,
            len: src.len(),
            _src: src,
        }
    }

    /// Consumes the lexer and returns every token, ending with [`TokenKind::Eof`].
    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_trivia();
            let Some(&(start, ch)) = self.chars.get(self.pos) else {
                break;
            };
            let kind = if ch.is_alphabetic() || ch == '_' {
                self.lex_ident()
            } else if ch.is_ascii_digit() {
                self.lex_number(start)?
            } else if ch == '"' {
                self.lex_string()?
            } else {
                self.lex_punct(start)?
            };
            let end = self.byte_offset();
            tokens.push(Token { kind, start, end });
        }
        let end = self.byte_offset();
        tokens.push(Token {
            kind: TokenKind::Eof,
            start: end,
            end,
        });
        Ok(tokens)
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

    fn skip_trivia(&mut self) {
        loop {
            match self.peek(0) {
                Some(ch) if ch.is_whitespace() => self.pos += 1,
                Some('/') if self.peek(1) == Some('/') => {
                    while let Some(ch) = self.peek(0) {
                        if ch == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                _ => return,
            }
        }
    }

    fn lex_ident(&mut self) -> TokenKind {
        let mut name = String::new();
        while let Some(ch) = self.peek(0) {
            if ch.is_alphanumeric() || ch == '_' {
                name.push(ch);
                self.pos += 1;
            } else {
                break;
            }
        }
        TokenKind::Ident(name)
    }

    fn lex_number(&mut self, start: usize) -> Result<TokenKind, LexError> {
        let mut text = String::new();
        while let Some(ch) = self.peek(0) {
            if ch.is_ascii_digit() || ch == '_' {
                text.push(ch);
                self.pos += 1;
            } else {
                break;
            }
        }

        let mut is_float = false;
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
                    let Some(escaped) = self.peek(0) else { break };
                    self.pos += 1;
                    let decoded = match escaped {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        '\\' => '\\',
                        '"' => '"',
                        '\'' => '\'',
                        other => other,
                    };
                    value.push(decoded);
                }
                other => value.push(other),
            }
        }
        Err(LexError {
            message: "unterminated string literal".to_string(),
            offset: start,
        })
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
            return Ok(TokenKind::Punct(ch.to_string()));
        }
        Err(LexError {
            message: format!("unexpected character `{ch}`"),
            offset: start,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        Lexer::new(source)
            .tokenize()
            .expect("source should lex")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    #[test]
    fn lexes_a_let_binding() {
        let tokens = kinds("let x = 1");
        assert_eq!(
            tokens,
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
        let tokens = kinds("3.5");
        assert_eq!(tokens[0], TokenKind::Float(3.5));

        let tokens = kinds("value.field");
        assert_eq!(tokens[1], TokenKind::Punct(".".to_string()));
        assert_eq!(tokens[2], TokenKind::Ident("field".to_string()));
    }

    #[test]
    fn prefers_the_longest_operator() {
        let tokens = kinds("a..=b");
        assert_eq!(tokens[1], TokenKind::Punct("..=".to_string()));
    }

    #[test]
    fn decodes_escapes_in_strings() {
        assert_eq!(kinds(r#""a\tb""#)[0], TokenKind::Str("a\tb".to_string()));
    }

    #[test]
    fn skips_line_comments() {
        let tokens = kinds("// nothing here\n1");
        assert_eq!(tokens[0], TokenKind::Int(1));
    }

    #[test]
    fn reports_unterminated_strings() {
        let error = Lexer::new(r#""open"#).tokenize().expect_err("should fail");
        assert!(error.message.contains("unterminated"));
    }

    #[test]
    fn spans_are_byte_offsets() {
        let tokens = Lexer::new("ab cd").tokenize().expect("source should lex");
        assert_eq!(tokens[0].start, 0);
        assert_eq!(tokens[0].end, 2);
        assert_eq!(tokens[1].start, 3);
    }
}
