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

macro_rules! error_codes {
    ($($variant:ident = $code:literal,)*) => {
        /// The stable code of an error, as listed in the specification (§9.1).
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ErrorCode {
            $($variant,)*
        }

        impl ErrorCode {
            pub const ALL: &[ErrorCode] = &[$(ErrorCode::$variant,)*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $code,)*
                }
            }
        }
    };
}

error_codes! {
    FormatInvalidEncoding = "format/invalid-encoding",
    FormatInvalidDocument = "format/invalid-document",
    FormatDuplicateKey = "format/duplicate-key",
    FormatNotADictionary = "format/not-a-dictionary",
    FormatFileNameMismatch = "format/file-name-mismatch",
    FieldMissing = "field/missing",
    FieldUnknown = "field/unknown",
    FieldEmpty = "field/empty",
    FieldIncompatible = "field/incompatible",
    FieldWrongShape = "field/wrong-shape",
    FieldInvalidOption = "field/invalid-option",
    FieldDoctypeNotFirst = "field/doctype-not-first",
    VersionInvalidDoctype = "version/invalid-doctype",
    VersionInvalidVersion = "version/invalid-version",
    VersionUnsupported = "version/unsupported",
    NameInvalid = "name/invalid",
    NameReserved = "name/reserved",
    NameDuplicate = "name/duplicate",
    DeclarationInvalidType = "declaration/invalid-type",
    DeclarationUnknownType = "declaration/unknown-type",
    DeclarationUnknownRule = "declaration/unknown-rule",
    DeclarationInvalidRuleValue = "declaration/invalid-rule-value",
    DeclarationIncompatibleRules = "declaration/incompatible-rules",
    DeclarationCircularDependency = "declaration/circular-dependency",
    DeclarationEndlessStructure = "declaration/endless-structure",
    SyntaxUnexpectedEnd = "syntax/unexpected-end",
    SyntaxUnexpectedToken = "syntax/unexpected-token",
    SyntaxUnterminatedText = "syntax/unterminated-text",
    SyntaxUnknownEscape = "syntax/unknown-escape",
    SyntaxInvalidInterpolation = "syntax/invalid-interpolation",
    SyntaxAmbiguousOperation = "syntax/ambiguous-operation",
    SyntaxMixedInputs = "syntax/mixed-inputs",
    SyntaxTooDeep = "syntax/too-deep",
    TypeMismatch = "type/mismatch",
    TypePossiblyNone = "type/possibly-none",
    TypeMixedTypes = "type/mixed-types",
    TypeNoTextForm = "type/no-text-form",
    TypeNotAValue = "type/not-a-value",
    TypeUnknownProperty = "type/unknown-property",
    TypeUnknownMember = "type/unknown-member",
    TypeUnknownOption = "type/unknown-option",
    TypeMissingOption = "type/missing-option",
    TypeUnknownConstructor = "type/unknown-constructor",
    TypeItNotAvailable = "type/it-not-available",
    TypeComparedWithItself = "type/compared-with-itself",
    TypeMissingInput = "type/missing-input",
    TypeUnknownInput = "type/unknown-input",
    TypeRepeatedInput = "type/repeated-input",
    TypeUnnamedInput = "type/unnamed-input",
    TypeTooManyInputs = "type/too-many-inputs",
    TypeMissingParentheses = "type/missing-parentheses",
    TypeUnexpectedParentheses = "type/unexpected-parentheses",
    InputMissing = "input/missing",
    InputUnknown = "input/unknown",
    InputRepeated = "input/repeated",
    InputInvalidValue = "input/invalid-value",
    InputTypeMismatch = "input/type-mismatch",
    ValueRuleNotMet = "value/rule-not-met",
    ValueDivisionByZero = "value/division-by-zero",
    ValueNotWhole = "value/not-whole",
    ValueOutOfRange = "value/out-of-range",
    ValuePositionNotFound = "value/position-not-found",
    ValueNoExactRoot = "value/no-exact-root",
    ValueNotANumber = "value/not-a-number",
    ValueNotAnAssertion = "value/not-an-assertion",
    ValueLimitExceeded = "value/limit-exceeded",
    ExampleNotMet = "example/not-met",
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error: its code, the place where it is, a message with its data, and
/// optionally a note, a help and a source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MelocDiagnostic {
    pub code: ErrorCode,
    /// Element with the error, such as `derived 'total'`.
    pub place: Option<String>,
    pub message: String,
    pub note: Option<String>,
    pub help: Option<String>,
    pub span: Option<Span>,
}

impl MelocDiagnostic {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            place: None,
            message: message.into(),
            note: None,
            help: None,
            span: None,
        }
    }

    /// Adds the element that contains the place of the error.
    pub fn within(mut self, outer: &str) -> Self {
        self.place = Some(match self.place {
            Some(inner) => format!("{outer}: {inner}"),
            None => outer.to_string(),
        });
        self
    }

    /// Every error has a place: the module itself when there is none closer.
    pub(crate) fn in_module(self) -> Self {
        if self.place.is_some() {
            return self;
        }
        self.within("module")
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
        write!(f, "error[{}]: ", self.code)?;
        if let Some(place) = &self.place {
            write!(f, "{place}: ")?;
        }
        f.write_str(&self.message)?;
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
        let code = if err.message.contains("duplicate key") {
            ErrorCode::FormatDuplicateKey
        } else if err.message.contains("top-level") {
            ErrorCode::FormatNotADictionary
        } else {
            ErrorCode::FormatInvalidDocument
        };
        let mut diag = MelocDiagnostic::new(code, err.message);
        if let Some(span) = span {
            diag = diag.with_span(span);
        }
        diag
    }
}

/// Result alias used across the core library.
pub type Result<T> = std::result::Result<T, MelocDiagnostic>;
