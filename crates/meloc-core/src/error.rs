//! Diagnostics for the Meloc core library.
//!
//! Every error is a `MelocDiagnostic`: a Rust-style message with optional
//! `note`, `help` and source `span`.

use std::fmt;

/// Source location for a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: Option<String>,
    pub line: Option<usize>,   // 1-based
    pub column: Option<usize>, // 1-based
    pub snippet: Option<String>,
}

impl Span {
    pub fn new(line: Option<usize>, column: Option<usize>, snippet: Option<String>) -> Self {
        Self {
            file: None,
            line,
            column,
            snippet,
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }
}

/// Kind of diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    InvalidModule,
    MissingInput,
    UnknownInput,
    InvalidInput,
    TypeMismatch,
    RuleNotMet,
    /// A valid formula that fails because of the values themselves.
    Execution,
    NestedText,
}

/// Rust-style diagnostic: message + optional note + help + source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MelocDiagnostic {
    pub kind: DiagnosticKind,
    pub message: String,
    pub note: Option<String>,
    pub help: Option<String>,
    pub span: Option<Span>,
}

impl MelocDiagnostic {
    pub fn new(kind: DiagnosticKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            note: None,
            help: None,
            span: None,
        }
    }

    pub fn invalid_module(message: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::InvalidModule, message)
    }

    pub fn missing_input(name: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::MissingInput, name)
    }

    pub fn unknown_input(name: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::UnknownInput, name)
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::InvalidInput, message)
    }

    pub fn type_mismatch(message: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::TypeMismatch, message)
    }

    pub fn rule_not_met(message: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::RuleNotMet, message)
    }

    /// Reports an error found while evaluating the formula of `place`.
    pub(crate) fn during_execution(mut self, place: &str) -> Self {
        if self.kind != DiagnosticKind::RuleNotMet {
            self.kind = DiagnosticKind::Execution;
        }
        self.within(place)
    }

    /// Adds the property where the error was found to its message.
    pub(crate) fn within(mut self, place: &str) -> Self {
        self.message = format!("{place}: {}", self.message);
        self
    }

    pub fn nested_text(message: impl Into<String>) -> Self {
        Self::new(DiagnosticKind::NestedText, message)
    }

    pub fn diagnostic(kind: DiagnosticKind, message: impl Into<String>) -> Self {
        Self::new(kind, message)
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }
}

impl fmt::Display for MelocDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            DiagnosticKind::InvalidModule => write!(f, "Invalid module: {}", self.message)?,
            DiagnosticKind::MissingInput => write!(f, "Missing input '{}'", self.message)?,
            DiagnosticKind::UnknownInput => write!(f, "Unknown input '{}'", self.message)?,
            DiagnosticKind::InvalidInput => write!(f, "Invalid input: {}", self.message)?,
            DiagnosticKind::TypeMismatch => write!(f, "Type mismatch: {}", self.message)?,
            DiagnosticKind::RuleNotMet => write!(f, "Rule not met: {}", self.message)?,
            DiagnosticKind::Execution => write!(f, "Execution error: {}", self.message)?,
            DiagnosticKind::NestedText => write!(f, "Nested text parse error: {}", self.message)?,
        }
        if let Some(span) = &self.span {
            write!(f, "\n  --> ")?;
            if let Some(file) = &span.file {
                write!(f, "{file}:")?;
            }
            let line = span
                .line
                .map(|n| n.to_string())
                .unwrap_or_else(|| "?".to_string());
            let col = span
                .column
                .map(|n| n.to_string())
                .unwrap_or_else(|| "?".to_string());
            write!(f, "{line}:{col}")?;
            if let Some(snippet) = &span.snippet {
                write!(f, "\n   |\n   | {snippet}")?;
            }
        }
        if let Some(note) = &self.note {
            write!(f, "\nnote: {note}")?;
        }
        if let Some(help) = &self.help {
            write!(f, "\nhelp: {help}")?;
        }
        Ok(())
    }
}

impl std::error::Error for MelocDiagnostic {}

impl From<nested_text::Error> for MelocDiagnostic {
    fn from(err: nested_text::Error) -> Self {
        let span = err.lineno.map(|line| {
            Span::new(
                Some(line + 1),
                err.colno.map(|col| col + 1),
                err.line.clone(),
            )
        });
        let mut diag = MelocDiagnostic::nested_text(err.to_string());
        if let Some(span) = span {
            diag = diag.with_span(span);
        }
        diag
    }
}

/// Result alias used across the core library.
pub type Result<T> = std::result::Result<T, MelocDiagnostic>;
