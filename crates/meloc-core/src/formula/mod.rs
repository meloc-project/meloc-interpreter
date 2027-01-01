//! Meloc formula language: lexer, parser, evaluator, native properties and functions.

pub(crate) mod alphabet;
pub mod evaluator;
pub mod lexer;
pub mod native;
pub(crate) mod order;
pub mod parser;
pub(crate) mod types;

pub use evaluator::{
    EvalContext, Evaluation, check_formula, evaluate_formula, evaluate_formula_with_explain,
    parse_rational, rat,
};
