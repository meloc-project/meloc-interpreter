//! Core interpreter library for the Meloc specification (MVP).

pub mod coverage;
pub mod error;
pub mod execution;
pub mod formula;
pub mod model;
pub mod native;
pub mod reader;
pub mod rules;
pub mod validation;
pub mod value;

pub use coverage::{UntestedCase, untested_cases};
pub use error::{ErrorCode, MelocDiagnostic, Result, Span};
pub use execution::{ExecutionResult, execute_module};
pub use formula::{
    EvalContext, Evaluation, check_formula, evaluate_formula, evaluate_formula_with_explain,
};
pub use model::{
    Calculation, Derived, Input, Module, Output, ResultByOption, Select, Static, StaticAccess,
    Structure, StructureProperty, Test,
};
pub use native::{NATIVES, NativeDef, NativeKind, render_native_help};
pub use reader::{parse_module, parse_module_bytes};
pub use rules::Rules;
pub use validation::{SPEC_VERSION, validate_module, validate_module_with_statics};
pub use value::RuntimeValue;

/// Crate version, kept in sync with the workspace package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
