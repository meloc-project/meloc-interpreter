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

/// Access rule for static properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticAccess {
    Open,
    Private,
}

impl StaticAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            StaticAccess::Open => "open",
            StaticAccess::Private => "private",
        }
    }
}

/// An immutable static property declared inside a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Static {
    pub name: String,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub access: StaticAccess,
    /// Raw formula expression used to compute the static value.
    pub value: String,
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
    pub statics: Vec<Static>,
    pub inputs: Vec<Input>,
    pub output: Option<Output>,
}
