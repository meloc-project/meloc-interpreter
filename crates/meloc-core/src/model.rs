//! Internal representation of a Meloc module (MVP scope).

/// A single module input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    /// Raw formula expression used as the default value, if any.
    pub default_value: Option<String>,
}

/// A module output declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Raw type expression as written in the document.
    pub type_expr: String,
    /// Raw formula expression producing the output.
    pub formula: String,
}

/// Minimal internal representation of a Meloc module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub doctype: String,
    pub name: String,
    pub inputs: Vec<Input>,
    pub output: Option<Output>,
}