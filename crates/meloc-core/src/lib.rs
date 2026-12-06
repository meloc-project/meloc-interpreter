//! Core interpreter library for the Meloc specification (MVP).

pub mod error;
pub mod execution;
pub mod formula;
pub mod model;
pub mod native;
pub mod reader;
pub mod validation;
pub mod value;

pub use error::{DiagnosticKind, MelocDiagnostic, Result, Span};
pub use execution::{execute_module, ExecutionResult};
pub use formula::{evaluate_formula, EvalContext};
pub use model::{Input, Module, Output};
pub use native::{render_native_help, NativeDef, NativeKind, NATIVES};
pub use reader::{load_module, parse_module};
pub use validation::validate_module;
pub use value::RuntimeValue;

/// Crate version, kept in sync with the workspace package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
