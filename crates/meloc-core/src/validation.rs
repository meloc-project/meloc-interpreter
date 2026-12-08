//! Validation for Meloc modules (MVP scope).

use crate::error::{MelocDiagnostic, Result};
use crate::formula::{EvalContext, check_formula, evaluate_formula};
use crate::model::Module;
use crate::value::RuntimeValue;
use std::collections::BTreeMap;

const RESERVED_WORDS: &[&str] = &[
    "and", "else", "if", "it", "no", "none", "not", "or", "some", "then", "yes",
];

pub fn resolve_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    let mut statics = BTreeMap::new();
    for property in &module.statics {
        let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone());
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

    let mut property_names = std::collections::BTreeSet::new();
    for property in &module.statics {
        validate_safe_name(&property.name, "static name")?;
        if !property_names.insert(property.name.clone()) {
            return Err(MelocDiagnostic::invalid_module(format!(
                "duplicate property name '{}'",
                property.name
            )));
        }
        validate_type_expr(&property.type_expr)?;
        if property.value.trim().is_empty() {
            return Err(MelocDiagnostic::invalid_module(
                "static value must not be empty",
            ));
        }
    }

    let statics = resolve_statics(module)?;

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
        validate_type_expr(&input.type_expr)?;
        let optional = input.type_expr.trim().ends_with('?');
        match &input.default_value {
            Some(default_value) => {
                if default_value.trim().is_empty() {
                    return Err(MelocDiagnostic::invalid_module(
                        "input default-value must not be empty",
                    ));
                }
                if !optional {
                    return Err(MelocDiagnostic::invalid_module(
                        "default-value is not allowed for a non-optional type",
                    ));
                }
                validate_default_value_type(
                    &input.name,
                    &input.type_expr,
                    default_value,
                    &statics,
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

    if let Some(output) = &module.output {
        validate_type_expr(&output.type_expr)?;
        if output.formula.trim().is_empty() {
            return Err(MelocDiagnostic::invalid_module(
                "output formula must not be empty",
            ));
        }
        check_formula(&output.formula)?;
    }

    Ok(statics)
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
) -> Result<()> {
    let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone());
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
                false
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
    let mut parser = TypeParser::new(expr);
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
}

impl<'a> TypeParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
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
