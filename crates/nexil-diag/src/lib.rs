//! Source spans and diagnostics.
//!
//! Every stage of the toolchain reports failure through this crate, so a message
//! looks the same whether it came from the lexer, the parser or the type
//! checker. Nothing here knows about the language: it deals in byte offsets and
//! words.
//!
//! Two rules from the specification are enforced by construction:
//!
//! - severity is always a word (`error`, `warning`, `note`), never only a
//!   colour, so output survives a monochrome terminal or a screen reader;
//! - every diagnostic that points at source carries a [`Span`], so a caller
//!   cannot print a location it does not have.

use std::fmt;

/// A byte range in one source file.
///
/// Offsets are byte offsets into the file, half-open: `start..end`. The end may
/// equal the start, which is how a position is expressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Span {
    /// Byte offset of the first byte.
    pub start: usize,
    /// Byte offset one past the last byte.
    pub end: usize,
}

impl Span {
    /// Creates a span from two byte offsets. The offsets are not checked
    /// against a file; [`SourceFile`] clamps them when it renders.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Creates an empty span at `at`, for diagnostics about a position rather
    /// than a range.
    pub const fn empty(at: usize) -> Self {
        Self { start: at, end: at }
    }

    /// Number of bytes covered.
    pub const fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// True when the span covers no bytes.
    pub const fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    /// True when `offset` falls inside the span.
    pub const fn contains(&self, offset: usize) -> bool {
        offset >= self.start && offset < self.end
    }

    /// The smallest span covering both.
    pub fn merge(self, other: Span) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}..{}", self.start, self.end)
    }
}

/// A source file held in memory, with the line index needed to turn a byte
/// offset into a human location.
#[derive(Debug, Clone)]
pub struct SourceFile {
    name: String,
    text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    /// Indexes `text`. The index is built once, so repeated rendering of many
    /// diagnostics over one file stays linear.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let mut line_starts = vec![0];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Self {
            name: name.into(),
            text,
            line_starts,
        }
    }

    /// The name shown in diagnostics, usually a path.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file contents.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Number of lines. A file that ends with a newline does not gain an empty
    /// final line.
    pub fn line_count(&self) -> usize {
        if self.text.is_empty() {
            return 1;
        }
        match self.text.ends_with('\n') {
            true => self.line_starts.len() - 1,
            false => self.line_starts.len(),
        }
    }

    /// One-based line and column for a byte offset.
    ///
    /// The column counts bytes, not characters. That is deliberate for now: it
    /// matches what a byte offset can express, and a terminal column is a later
    /// concern than a correct location. Offsets past the end are clamped.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.text.len());
        let line_index = match self.line_starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        let line_start = self.line_starts[line_index];
        (line_index + 1, offset - line_start + 1)
    }

    /// The text of a one-based line, without its line ending. Out-of-range
    /// lines return an empty string rather than panicking.
    pub fn line_text(&self, line: usize) -> &str {
        if line == 0 || line > self.line_starts.len() {
            return "";
        }
        let start = self.line_starts[line - 1];
        let end = match self.line_starts.get(line) {
            Some(offset) => *offset,
            None => self.text.len(),
        };
        self.text
            .get(start..end)
            .unwrap_or("")
            .trim_end_matches(['\n', '\r'])
    }

    /// The source text a span covers, clamped to the file and to character
    /// boundaries.
    pub fn span_text(&self, span: Span) -> &str {
        let start = span.start.min(self.text.len());
        let end = span.end.min(self.text.len()).max(start);
        self.text.get(start..end).unwrap_or("")
    }
}

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The program is invalid; compilation stops.
    Error,
    /// The program is valid but something is probably a mistake.
    Warning,
    /// Extra context attached to another diagnostic.
    Note,
}

impl Severity {
    /// The word printed before the message. Never a bare colour.
    pub const fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One message about one place in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious it is.
    pub severity: Severity,
    /// What is wrong, in words a user can act on.
    pub message: String,
    /// Where it is, if it is anywhere.
    pub span: Option<Span>,
    /// The short text printed under the caret, such as `expected an expression`.
    pub label: Option<String>,
    /// Longer explanations printed after the snippet.
    pub notes: Vec<String>,
}

impl Diagnostic {
    /// An error with no location yet.
    pub fn error(message: impl Into<String>) -> Self {
        Self::new(Severity::Error, message)
    }

    /// A warning with no location yet.
    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, message)
    }

    /// A note with no location yet.
    pub fn note(message: impl Into<String>) -> Self {
        Self::new(Severity::Note, message)
    }

    fn new(severity: Severity, message: impl Into<String>) -> Self {
        Self {
            severity,
            message: message.into(),
            span: None,
            label: None,
            notes: Vec::new(),
        }
    }

    /// Attaches the location this diagnostic points at.
    pub fn at(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Attaches the short text printed under the caret.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Appends an explanatory note.
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// True when this diagnostic points at a place in the file.
    pub fn has_location(&self) -> bool {
        self.span.is_some()
    }
}

/// Renders a diagnostic against the file it came from.
///
/// The shape is deliberately close to what people already read in `rustc` and
/// `cargo`:
///
/// ```text
/// error: unexpected character `~`
///  --> src/main.kryth:1:13
///   |
/// 1 | let x = 1 ~ 2
///   |             ^ unexpected character
/// ```
///
/// The gutter widens with the line number, so a file with 100 lines still lines
/// up. Long source lines are printed as they are: truncation needs a terminal
/// width, which this crate does not know.
pub fn render(file: &SourceFile, diagnostic: &Diagnostic) -> String {
    let mut out = String::new();
    out.push_str(diagnostic.severity.as_str());
    out.push_str(": ");
    out.push_str(&diagnostic.message);
    out.push('\n');

    let Some(span) = diagnostic.span else {
        for note in &diagnostic.notes {
            out.push_str("  = note: ");
            out.push_str(note);
            out.push('\n');
        }
        return out;
    };

    let start = span.start.min(file.text().len());
    let end = span.end.min(file.text().len()).max(start);
    let (line, column) = file.line_col(start);
    out.push_str(&format!(" --> {}:{}:{}\n", file.name(), line, column));

    let gutter = line.to_string().len();
    let pad = " ".repeat(gutter);
    out.push_str(&format!("{pad} |\n"));

    let text = file.line_text(line);
    out.push_str(&format!("{line} | {text}\n"));

    let line_start = start - (column - 1);
    let caret_column = column;
    let line_end = line_start + text.len();
    let caret_end = end.min(line_end).max(start);
    let caret_len = caret_end.saturating_sub(start).max(1);
    let caret = "^".repeat(caret_len);

    out.push_str(&format!(
        "{pad} | {}{}{}",
        " ".repeat(caret_column - 1),
        caret,
        match &diagnostic.label {
            Some(label) => format!(" {label}"),
            None => String::new(),
        }
    ));
    out.push('\n');

    for note in &diagnostic.notes {
        out.push_str(&format!("{pad} = note: {note}\n"));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SourceFile {
        SourceFile::new(
            "src/main.kryth",
            "fn main() {\n    let x = 1 ~ 2\n}\n",
        )
    }

    #[test]
    fn span_reports_its_length() {
        assert_eq!(Span::new(3, 8).len(), 5);
        assert!(Span::empty(4).is_empty());
        assert!(!Span::new(3, 8).is_empty());
    }

    #[test]
    fn span_merge_covers_both() {
        assert_eq!(Span::new(2, 5).merge(Span::new(9, 11)), Span::new(2, 11));
        assert_eq!(Span::new(9, 11).merge(Span::new(2, 5)), Span::new(2, 11));
    }

    #[test]
    fn line_col_is_one_based() {
        let file = sample();
        assert_eq!(file.line_col(0), (1, 1));
        assert_eq!(file.line_col(11), (1, 12));
        assert_eq!(file.line_col(12), (2, 1));
        assert_eq!(file.line_col(16), (2, 5));
    }

    #[test]
    fn line_col_clamps_past_the_end() {
        let file = sample();
        let (line, _) = file.line_col(10_000);
        assert!(line >= 3);
    }

    #[test]
    fn line_text_drops_the_line_ending() {
        let file = SourceFile::new("f", "a\r\nb\r\n");
        assert_eq!(file.line_text(1), "a");
        assert_eq!(file.line_text(2), "b");
        assert_eq!(file.line_text(3), "");
    }

    #[test]
    fn line_count_ignores_the_final_newline() {
        assert_eq!(SourceFile::new("f", "a\nb\n").line_count(), 2);
        assert_eq!(SourceFile::new("f", "a\nb").line_count(), 2);
        assert_eq!(SourceFile::new("f", "").line_count(), 1);
    }

    #[test]
    fn span_text_returns_the_covered_source() {
        let file = sample();
        assert_eq!(file.span_text(Span::new(16, 21)), "let x");
        assert_eq!(file.span_text(Span::new(0, 10_000)).len(), file.text().len());
    }

    #[test]
    fn severity_is_a_word() {
        assert_eq!(Severity::Error.as_str(), "error");
        assert_eq!(Severity::Warning.to_string(), "warning");
        assert_eq!(Severity::Note.as_str(), "note");
    }

    #[test]
    fn renders_a_caret_under_the_span() {
        let file = sample();
        let offset = file.text().find('~').expect("the sample has a tilde");
        let diagnostic = Diagnostic::error("unexpected character `~`")
            .at(Span::new(offset, offset + 1))
            .with_label("not an operator");

        let rendered = render(&file, &diagnostic);
        assert!(rendered.starts_with("error: unexpected character `~`\n"));
        assert!(rendered.contains("--> src/main.kryth:2:15"));
        assert!(rendered.contains("2 |     let x = 1 ~ 2"));
        assert!(rendered.contains("^ not an operator"));
    }

    #[test]
    fn renders_notes_under_the_snippet() {
        let file = sample();
        let diagnostic = Diagnostic::warning("shadowed binding")
            .at(Span::new(15, 16))
            .with_label("shadows the one above")
            .with_note("rename one of the bindings")
            .with_note("see the linter rule `shadow`");

        let rendered = render(&file, &diagnostic);
        assert!(rendered.starts_with("warning: shadowed binding\n"));
        assert_eq!(rendered.matches("= note: ").count(), 2);
        assert!(rendered.contains("rename one of the bindings"));
    }

    #[test]
    fn renders_a_file_level_diagnostic_without_a_snippet() {
        let file = sample();
        let diagnostic =
            Diagnostic::error("no `main` function").with_note("a binary package needs one");
        let rendered = render(&file, &diagnostic);

        assert!(rendered.starts_with("error: no `main` function\n"));
        assert!(!rendered.contains("-->"));
        assert!(rendered.contains("= note: a binary package needs one"));
    }

    #[test]
    fn an_empty_span_still_draws_a_caret() {
        let file = SourceFile::new("f", "abc");
        let diagnostic = Diagnostic::error("expected a name").at(Span::empty(3));
        let rendered = render(&file, &diagnostic);

        assert!(rendered.contains("--> f:1:4"));
        assert!(rendered.contains("^"));
    }

    #[test]
    fn the_gutter_widens_with_the_line_number() {
        let mut text = String::new();
        for _ in 0..11 {
            text.push_str("// filler\n");
        }
        text.push_str("oops");
        let file = SourceFile::new("f", text);
        let offset = file.text().len() - 4;
        let rendered = render(&file, &Diagnostic::error("bad").at(Span::new(offset, offset + 1)));

        assert!(rendered.contains(" --> f:12:1"));
        assert!(rendered.contains("12 | oops"));
    }

    #[test]
    fn a_multiline_span_marks_only_the_first_line() {
        let file = SourceFile::new("f", "one\ntwo\nthree\n");
        let rendered = render(
            &file,
            &Diagnostic::error("this block").at(Span::new(1, 11)),
        );

        assert!(rendered.contains("1 | one"));
        assert!(!rendered.contains("2 | two"));
    }
}
