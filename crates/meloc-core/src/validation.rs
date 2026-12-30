//! Validation for Meloc modules (MVP scope).

use crate::error::{MelocDiagnostic, Result};
use crate::formula::types::{Type, TypeEnv, formula_type};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Module, Structure};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;

const RESERVED_WORDS: &[&str] = &[
    "and", "else", "if", "it", "no", "none", "not", "or", "some", "then", "yes",
];

/// Checks the type of a formula without evaluating it (spec §6.8). `place` is
/// the property and `field` the name of the field that holds the formula.
pub(crate) fn check_formula_type(
    place: &str,
    field: &str,
    source: &str,
    type_expr: &str,
    env: &TypeEnv,
) -> Result<()> {
    let actual = formula_type(source, env).map_err(|mut err| {
        err.message = format!("{place}: {}", err.message);
        err
    })?;
    if !Type::parse(type_expr).accepts(&actual) {
        return Err(MelocDiagnostic::type_mismatch(format!(
            "{place}: {field} '{source}' is type [{actual}], but '{type_expr}' was expected"
        )));
    }
    Ok(())
}

pub fn resolve_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    let mut statics = BTreeMap::new();
    let structures: BTreeMap<String, Structure> = module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect();
    let mut env = TypeEnv::new(&structures);
    for property in &module.statics {
        check_formula_type(
            &format!("static '{}'", property.name),
            "value",
            &property.value,
            &property.type_expr,
            &env,
        )?;
        env.declare(&property.name, &property.type_expr);
        let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone(), structures.clone());
        let value = evaluate_formula(&property.value, &ctx).map_err(|_| {
            MelocDiagnostic::invalid_module(format!(
                "static '{}': invalid value formula '{}'",
                property.name, property.value
            ))
        })?;
        if !value_matches_type(&value, &property.type_expr) {
            let actual = runtime_type_name(&value);
            return Err(MelocDiagnostic::type_mismatch(format!(
                "static '{}': value '{}' is type [{actual}], but '{}' was expected",
                property.name, property.value, property.type_expr
            )));
        }
        statics.insert(property.name.clone(), value);
    }
    Ok(statics)
}

pub fn validate_module(module: &Module) -> Result<()> {
    let _statics = validate_module_with_statics(module)?;
    Ok(())
}

pub fn validate_module_with_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    validate_doctype(&module.doctype)?;
    validate_safe_name(&module.name, "module name")?;

    // Structure names are collected first so property type expressions can
    // reference other structures (forward references allowed, anidación).
    let mut structure_names = std::collections::BTreeSet::new();
    let structures_map: BTreeMap<String, Structure> = module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect();
    for structure in &module.structures {
        if !structure_names.insert(structure.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "duplicate structure name '{}'",
                structure.name
            )));
        }
    }

    let mut property_names = std::collections::BTreeSet::new();
    for property in &module.statics {
        validate_safe_name(&property.name, "static name")?;
        if !property_names.insert(property.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "duplicate property name '{}'",
                property.name
            )));
        }
        validate_type_expr_with_structures(&property.type_expr, &structure_names)?;
        if property.value.trim().is_empty() {
            return Err(MelocDiagnostic::invalid_module(
                "static value must not be empty",
            ));
        }
    }

    let statics = resolve_statics(module)?;

    // Default values only see statics; derived formulas also see the inputs and
    // the deriveds above them.
    let mut static_env = TypeEnv::new(&structures_map);
    for property in &module.statics {
        static_env.declare(&property.name, &property.type_expr);
    }
    let mut env = static_env.clone();

    let mut input_names = std::collections::BTreeSet::new();
    for input in &module.inputs {
        validate_safe_name(&input.name, "input name")?;
        if !input_names.insert(input.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "duplicate input name '{}'",
                input.name
            )));
        }
        if !property_names.insert(input.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "property name '{}' is already used by a static",
                input.name
            )));
        }
        validate_type_expr_with_structures(&input.type_expr, &structure_names)?;
        env.declare(&input.name, &input.type_expr);
        let optional = input.type_expr.trim().ends_with('?');
        match &input.default_value {
            Some(default_value) => {
                if default_value.trim().is_empty() {
                    return Err(MelocDiagnostic::invalid_module(
                        "input default-value must not be empty",
                    ));
                }
                if !optional && !is_structure_type(&input.type_expr, &structure_names) {
                    return Err(MelocDiagnostic::invalid_module(
                        "default-value is not allowed for a non-optional type",
                    ));
                }
                check_formula_type(
                    &format!("input '{}'", input.name),
                    "default-value",
                    default_value,
                    &input.type_expr,
                    &static_env,
                )?;
                validate_default_value_type(
                    &input.name,
                    &input.type_expr,
                    default_value,
                    &statics,
                    &structures_map,
                )?;
            }
            None => {
                if optional {
                    return Err(MelocDiagnostic::invalid_module(
                        "optional input requires a default-value",
                    ));
                }
            }
        }
    }

    let mut derived_names = std::collections::BTreeSet::new();
    for derived in &module.derived {
        validate_safe_name(&derived.name, "derived name")?;
        if !derived_names.insert(derived.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "duplicate derived name '{}'",
                derived.name
            )));
        }
        if !property_names.insert(derived.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "property name '{}' is already used",
                derived.name
            )));
        }
        validate_type_expr_with_structures(&derived.type_expr, &structure_names)?;
        if derived.formula.trim().is_empty() {
            return Err(MelocDiagnostic::invalid_module(
                "derived formula must not be empty",
            ));
        }
        check_formula_type(
            &format!("derived '{}'", derived.name),
            "formula",
            &derived.formula,
            &derived.type_expr,
            &env,
        )?;
        env.declare(&derived.name, &derived.type_expr);
    }

    if let Some(output) = &module.output {
        validate_type_expr_with_structures(&output.type_expr, &structure_names)?;
        if output.formula.trim().is_empty() {
            return Err(MelocDiagnostic::invalid_module(
                "output formula must not be empty",
            ));
        }
        check_formula_type(
            "output",
            "formula",
            &output.formula,
            &output.type_expr,
            &env,
        )?;
    }

    // Validate each structure: safe names, no duplicate properties, valid
    // property types and access rules.
    let type_keywords = ["assertion", "number", "text", "list", "repeated-list"];
    for structure in &module.structures {
        validate_safe_name(&structure.name, "structure name")?;
        if type_keywords.contains(&structure.name.as_str())
            || RESERVED_WORDS.contains(&structure.name.as_str())
        {
            return Err(MelocDiagnostic::invalid_module(format!(
                "structure name '{}' is reserved",
                structure.name
            )));
        }
        let mut property_names = std::collections::BTreeSet::new();
        for prop in &structure.properties {
            validate_safe_name(&prop.name, "structure property name")?;
            if !property_names.insert(prop.name.clone()) {
                return Err(MelocDiagnostic::invalid_module(format!(
                    "duplicate property name '{}' in structure '{}'",
                    prop.name, structure.name
                )));
            }
            validate_type_expr_with_structures(&prop.type_expr, &structure_names)?;
        }
    }

    // A declared structure must be used by at least one input, static or
    // output type (or referenced from a formula); otherwise it is dead
    // weight and is rejected.
    if !module.structures.is_empty() {
        let mut used_structure_names = std::collections::BTreeSet::new();
        let collect_used = |source: &str, used: &mut std::collections::BTreeSet<String>| {
            for name in &structure_names {
                if source
                    .split(['.', '?', '(', ')', ',', ' ', '\t', '\n', '"'])
                    .any(|token| token == *name)
                {
                    used.insert(name.clone());
                }
            }
        };
        // Type expressions at module level.
        for input in &module.inputs {
            collect_used(&input.type_expr, &mut used_structure_names);
        }
        for static_ in &module.statics {
            collect_used(&static_.type_expr, &mut used_structure_names);
        }
        if let Some(output) = &module.output {
            collect_used(&output.type_expr, &mut used_structure_names);
        }
        // Type expressions inside structure properties.
        for structure in &module.structures {
            for prop in &structure.properties {
                collect_used(&prop.type_expr, &mut used_structure_names);
            }
        }
        // Formulas: output, static values, input defaults.
        if let Some(output) = &module.output {
            collect_used(&output.formula, &mut used_structure_names);
        }
        for static_ in &module.statics {
            collect_used(&static_.value, &mut used_structure_names);
        }
        for input in &module.inputs {
            if let Some(default) = &input.default_value {
                collect_used(default, &mut used_structure_names);
            }
        }
        let unused: Vec<_> = structure_names
            .difference(&used_structure_names)
            .cloned()
            .collect();
        if !unused.is_empty() {
            return Err(MelocDiagnostic::invalid_module(format!(
                "structure(s) declared but not used: {}",
                unused.join(", ")
            )));
        }
    }

    Ok(statics)
}

fn is_structure_type(
    type_expr: &str,
    structure_names: &std::collections::BTreeSet<String>,
) -> bool {
    let base = type_expr.trim().trim_end_matches('?');
    structure_names.contains(base)
}

fn validate_doctype(doctype: &str) -> Result<()> {
    let prefix = "meloc@";
    let suffix = "/module";
    if !doctype.starts_with(prefix) || !doctype.ends_with(suffix) {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid doctype '{doctype}': expected 'meloc@<semver>/module'"
        )));
    }
    let version = &doctype[prefix.len()..doctype.len() - suffix.len()];
    if !is_semver(version) {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid version in doctype: '{version}'"
        )));
    }
    Ok(())
}

fn is_semver(version: &str) -> bool {
    // Accept MAJOR.MINOR.PATCH with optional pre-release/build metadata.
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.');
    let (Some(major), Some(minor), Some(patch)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    [major, minor, patch]
        .iter()
        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn validate_default_value_type(
    name: &str,
    type_expr: &str,
    default_value: &str,
    statics: &BTreeMap<String, RuntimeValue>,
    structures: &BTreeMap<String, Structure>,
) -> Result<()> {
    let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone(), structures.clone());
    let value = evaluate_formula(default_value, &ctx).map_err(|_| {
        MelocDiagnostic::invalid_module(format!(
            "input '{name}': invalid default-value formula '{default_value}'"
        ))
    })?;
    if !value_matches_type(&value, type_expr) {
        let actual = runtime_type_name(&value);
        return Err(MelocDiagnostic::type_mismatch(format!(
            "input '{name}': default-value '{default_value}' is type [{actual}], but '{type_expr}' was expected"
        )));
    }
    Ok(())
}

pub fn runtime_type_name(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::None => "none".to_string(),
        RuntimeValue::Some => "some".to_string(),
        RuntimeValue::Assertion(_) => "assertion".to_string(),
        RuntimeValue::Number(_) => "number".to_string(),
        RuntimeValue::Text(_) => "text".to_string(),
        RuntimeValue::List(_) => "list".to_string(),
        RuntimeValue::Structure { name, .. } => name.clone(),
    }
}

pub fn value_matches_type(value: &RuntimeValue, type_expr: &str) -> bool {
    let expr = type_expr.trim();
    let optional = expr.ends_with('?');
    let base = expr.trim_end_matches('?');

    if let RuntimeValue::None = value {
        return optional;
    }

    match base {
        "assertion" => matches!(value, RuntimeValue::Assertion(_)),
        "number" => matches!(value, RuntimeValue::Number(_)),
        "text" => matches!(value, RuntimeValue::Text(_)),
        _ => {
            if let Some(inner) = list_inner_type(base) {
                match value {
                    RuntimeValue::List(items) => {
                        items.iter().all(|item| value_matches_type(item, inner))
                    }
                    _ => false,
                }
            } else {
                // structure type reference: match by structure name
                matches!(
                    value,
                    RuntimeValue::Structure { name, .. } if name == base
                )
            }
        }
    }
}

pub fn list_item_mismatch(value: &RuntimeValue, type_expr: &str) -> Option<String> {
    let expr = type_expr.trim();
    let base = expr.trim_end_matches('?');
    let inner = list_inner_type(base)?;
    let items = match value {
        RuntimeValue::List(items) => items,
        _ => return None,
    };
    for (index, item) in items.iter().enumerate() {
        if !value_matches_type(item, inner) {
            let actual = runtime_type_name(item);
            return Some(format!(
                "item {} cannot be an item of a {base} type. Expected {}, found {actual}",
                index + 1,
                inner
            ));
        }
    }
    None
}

fn list_inner_type(expr: &str) -> Option<&str> {
    expr.strip_prefix("list(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::trim)
}

pub fn validate_safe_name(name: &str, context: &str) -> Result<()> {
    if name.is_empty() || name.len() > 64 {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': length must be between 1 and 64"
        )));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': only lowercase letters, digits and hyphens are allowed"
        )));
    }
    if name.contains("--") {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': consecutive hyphens are not allowed"
        )));
    }
    let first = name.chars().next().unwrap();
    if !first.is_ascii_lowercase() {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': must start with a letter"
        )));
    }
    let last = name.chars().last().unwrap();
    if !(last.is_ascii_lowercase() || last.is_ascii_digit()) {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': must end with a letter or digit"
        )));
    }
    if RESERVED_WORDS.contains(&name) {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid {context} '{name}': reserved word"
        )));
    }
    Ok(())
}

pub fn validate_type_expr(expr: &str) -> Result<()> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err(MelocDiagnostic::invalid_module(
            "type expression must not be empty",
        ));
    }
    let empty_set = std::collections::BTreeSet::new();
    let mut parser = TypeParser::new(expr, &empty_set);
    parser.parse_type()?;
    if parser.remaining() != 0 {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid type expression '{expr}': unexpected trailing content"
        )));
    }
    Ok(())
}

/// Like `validate_type_expr`, but also accepts user-defined structure names
/// as valid type expressions (e.g. `person` or `person?`).
fn validate_type_expr_with_structures(
    expr: &str,
    structure_names: &std::collections::BTreeSet<String>,
) -> Result<()> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err(MelocDiagnostic::invalid_module(
            "type expression must not be empty",
        ));
    }
    let mut parser = TypeParser::new(expr, structure_names);
    parser.parse_type()?;
    if parser.remaining() != 0 {
        return Err(MelocDiagnostic::invalid_module(format!(
            "invalid type expression '{expr}': unexpected trailing content"
        )));
    }
    Ok(())
}

struct TypeParser<'a> {
    input: &'a str,
    pos: usize,
    structure_names: &'a std::collections::BTreeSet<String>,
}

impl<'a> TypeParser<'a> {
    fn new(input: &'a str, structure_names: &'a std::collections::BTreeSet<String>) -> Self {
        Self {
            input,
            pos: 0,
            structure_names,
        }
    }

    fn remaining(&self) -> usize {
        self.input.len() - self.pos
    }

    fn parse_type(&mut self) -> Result<()> {
        self.parse_core()?;
        // optional modifier at this level
        if self.peek() == Some('?') {
            self.pos += 1;
        }
        Ok(())
    }

    fn parse_core(&mut self) -> Result<()> {
        if self.consume_keyword("list") {
            if self.peek() != Some('(') {
                return Err(MelocDiagnostic::invalid_module(
                    "list type requires '(' ... ')'",
                ));
            }
            self.pos += 1;
            self.parse_type()?;
            if self.peek() != Some(')') {
                return Err(MelocDiagnostic::invalid_module("unterminated list type"));
            }
            self.pos += 1;
            Ok(())
        } else if self.consume_structure_name() {
            Ok(())
        } else if self.consume_keyword("assertion")
            || self.consume_keyword("number")
            || self.consume_keyword("text")
        {
            Ok(())
        } else {
            Err(MelocDiagnostic::invalid_module(format!(
                "unknown type '{}'",
                self.rest()
            )))
        }
    }

    /// Consumes a maximal identifier and succeeds only if it is exactly a
    /// known structure name. Never matches type keywords (`list`, `number`,
    /// …) because structure names colliding with those are rejected at
    /// validation time.
    fn consume_structure_name(&mut self) -> bool {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return false;
        }
        let name = &self.input[start..self.pos];
        if self.structure_names.contains(name) {
            return true;
        }
        self.pos = start;
        false
    }

    fn consume_keyword(&mut self, keyword: &str) -> bool {
        if self.input[self.pos..].starts_with(keyword) {
            let next = self.input.as_bytes().get(self.pos + keyword.len()).copied();
            // ensure keyword boundary
            if next.is_none_or(|b| !(b.is_ascii_alphanumeric() || b == b'-')) {
                self.pos += keyword.len();
                return true;
            }
        }
        false
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn rest(&self) -> &str {
        &self.input[self.pos..]
    }
}
