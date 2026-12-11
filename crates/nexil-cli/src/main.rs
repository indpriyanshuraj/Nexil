//! The `nexil` command-line tool.
//!
//! Three commands exist: `version`, `lex` and `check`. `check` runs the whole
//! front end: lexer, parser and type checker. Everything else in the
//! CLI design (`run`, `build`, `fmt`, `lsp`, ...) is specified in
//! `docs/guide/cli.md` and arrives with the rest of the compiler.

use std::path::PathBuf;
use std::process::ExitCode;

use nexil_diag::{render, SourceFile};
use nexil_lexer::Lexer;

const USAGE: &str = "\
nexil - the Kryth toolchain

Usage:
  nexil <command> [options]

Commands:
  version            print the version and exit
  lex <file>         tokenise a Kryth source file and report the token count
  check <file>       lex, parse and type-check a file, and report every diagnostic
  help               print this message

The VM, native backends, package manager, formatter and language server are not
implemented yet. See ROADMAP.md.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    };

    match command {
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "version" | "--version" | "-V" => {
            println!("nexil {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "lex" => lex_command(&args[1..]),
        "check" => check_command(&args[1..]),
        other => {
            eprintln!("nexil: unknown command `{other}`");
            eprintln!();
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn lex_command(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("nexil lex: expected a file path");
        return ExitCode::FAILURE;
    };
    let path = PathBuf::from(path);

    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("nexil lex: cannot read {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };

    match Lexer::new(&source).tokenize() {
        Ok(tokens) => {
            println!("{} token(s)", tokens.len());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn check_command(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("nexil check: expected a file path");
        return ExitCode::FAILURE;
    };
    let path = PathBuf::from(path);

    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("nexil check: cannot read {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let file = SourceFile::new(path.display().to_string(), source.clone());

    let tokens = match Lexer::new(&source).tokenize() {
        Ok(tokens) => tokens,
        Err(error) => {
            let diagnostic = nexil_diag::Diagnostic::error(error.message)
                .at(nexil_diag::Span::empty(error.offset));
            print!("{}", render(&file, &diagnostic));
            return ExitCode::FAILURE;
        }
    };

    let (program, mut diagnostics) = nexil_parser::parse(tokens);
    if diagnostics.is_empty() {
        diagnostics = nexil_types::check(&program);
    }

    if diagnostics.is_empty() {
        println!(
            "{}: {} item(s), no errors",
            path.display(),
            program.items.len()
        );
        return ExitCode::SUCCESS;
    }

    for diagnostic in &diagnostics {
        print!("{}", render(&file, diagnostic));
    }
    eprintln!("{}: {} error(s)", path.display(), diagnostics.len());
    ExitCode::FAILURE
}
