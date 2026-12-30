//! Internal representation of a Meloc module (MVP scope).

use crate::rules::Rules;

/// A single module input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
}

/// Access rule for static and derived properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticAccess {
    Open,
    Controlled,
    Private,
}

impl StaticAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            StaticAccess::Open => "open",
            StaticAccess::Controlled => "controlled",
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
    pub rules: Rules,
    pub access: StaticAccess,
    /// Raw formula expression used to compute the static value.
    pub value: String,
}

/// A module output declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
    /// Raw formula expression producing the output.
    pub formula: String,
}

/// A property of a user-defined structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureProperty {
    pub name: String,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
}

/// A derived property calculated by a formula expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    pub name: String,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
    pub access: StaticAccess,
    /// Raw formula expression producing the derived value.
    pub formula: String,
}

/// A named enumeration declared in the module's `selects` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select {
    pub name: String,
    pub options: Vec<String>,
}

/// A user-defined structure declared in the module's `structures` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    pub name: String,
    pub properties: Vec<StructureProperty>,
}

/// Minimal internal representation of a Meloc module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub doctype: String,
    pub name: String,
    /// Natural name of the module.
    pub display_name: Option<String>,
    /// Version of the module itself.
    pub version: Option<String>,
    pub statics: Vec<Static>,
    pub inputs: Vec<Input>,
    pub output: Option<Output>,
    pub selects: Vec<Select>,
    pub structures: Vec<Structure>,
    pub derived: Vec<Derived>,
}

impl Module {
    /// Version of the specification that the module follows, read from its
    /// `doctype`.
    pub fn meloc_version(&self) -> &str {
        self.doctype
            .split_once('@')
            .and_then(|(_, rest)| rest.split_once('/'))
            .map_or("", |(version, _)| version)
    }
}
