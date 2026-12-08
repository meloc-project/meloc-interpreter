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
pub use formula::{
    check_formula, evaluate_formula, evaluate_formula_with_explain, EvalContext, Evaluation,
};
pub use model::{Input, Module, Output, Static, StaticAccess};
pub use native::{render_native_help, NativeDef, NativeKind, NATIVES};
pub use reader::parse_module;
pub use validation::{validate_module, validate_module_with_statics};
pub use value::RuntimeValue;

/// Crate version, kept in sync with the workspace package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
