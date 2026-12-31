//! Internal representation of a Meloc module (MVP scope).

use crate::rules::Rules;

/// A single module input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    /// Natural name of the property.
    pub display_name: Option<String>,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
}

/// Access of static and derived properties: private unless declared as open.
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
    /// Natural name of the property.
    pub display_name: Option<String>,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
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
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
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
    /// Natural name of the property.
    pub display_name: Option<String>,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
}

/// A derived property calculated by a formula expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    pub name: String,
    /// Natural name of the property.
    pub display_name: Option<String>,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
    /// Raw type expression as written in the document.
    pub type_expr: String,
    pub rules: Rules,
    pub access: StaticAccess,
    pub calculation: Calculation,
}

/// How a derived property gets its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Calculation {
    /// Raw formula expression.
    Formula(String),
    ResultByOption(ResultByOption),
}

/// One result for each option of a select (spec §4.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultByOption {
    /// Name of the property that holds the option.
    pub property: String,
    /// Raw formula expressions by option, and by `none` if it is optional.
    pub results: Vec<(String, String)>,
}

impl Calculation {
    /// The formulas that the property depends on.
    pub(crate) fn formulas(&self) -> Vec<&str> {
        match self {
            Calculation::Formula(formula) => vec![formula],
            Calculation::ResultByOption(table) => std::iter::once(&table.property)
                .chain(table.results.iter().map(|(_, formula)| formula))
                .map(String::as_str)
                .collect(),
        }
    }
}

/// A named enumeration declared in the module's `selects` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select {
    pub name: String,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
    pub options: Vec<String>,
    /// Natural name of each option, if they have one.
    pub display_names: Option<Vec<(String, String)>>,
}

/// A user-defined structure declared in the module's `structures` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    pub name: String,
    /// What the element is for, in the words of its author.
    pub intention: Option<String>,
    pub properties: Vec<StructureProperty>,
}

/// A test that the module must pass: some inputs and the values that must be
/// calculated from them, by name and as raw formula expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub intention: Option<String>,
    pub inputs: Vec<(String, String)>,
    pub expected_derived: Vec<(String, String)>,
    pub expected_output: Option<String>,
}

/// Minimal internal representation of a Meloc module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub doctype: String,
    pub name: String,
    /// Natural name of the module.
    pub display_name: Option<String>,
    /// What the module is for, in the words of its author.
    pub intention: Option<String>,
    /// Version of the module itself.
    pub version: Option<String>,
    pub statics: Vec<Static>,
    pub inputs: Vec<Input>,
    pub output: Option<Output>,
    pub selects: Vec<Select>,
    pub structures: Vec<Structure>,
    pub derived: Vec<Derived>,
    pub tests: Vec<Test>,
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
