//! Validation for Meloc modules (MVP scope).

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::execution::check_examples;
use crate::formula::order::{calculation_order, constructor_names, dependency_order};
use crate::formula::parser::{MAX_LEVELS, too_deep};
use crate::formula::types::{Type, TypeEnv, formula_type, possibly_none_note};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Calculation, Derived, Module, ResultByOption, Structure};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The version of the Meloc specification that this interpreter supports.
pub const SPEC_VERSION: &str = "0.1.0";

const TYPE_KEYWORDS: &[&str] = &["assertion", "number", "text", "list", "repeated-list"];

const RESERVED_WORDS: &[&str] = &[
    "accumulated",
    "and",
    "else",
    "if",
    "it",
    "no",
    "none",
    "not",
    "or",
    "outer-it",
    "some",
    "then",
    "yes",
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
    let actual = formula_type(source, env).map_err(|err| err.within(place))?;
    let expected = Type::parse(type_expr);
    if !expected.accepts(&actual) {
        return Err(MelocDiagnostic::new(
            expected.error_code(&actual),
            format!(
                "{field} '{source}' is type [{actual}], but '{type_expr}' was expected{}",
                if expected.error_code(&actual) == ErrorCode::TypePossiblyNone {
                    possibly_none_note(source, &expected, env)
                } else {
                    String::new()
                }
            ),
        )
        .within(place));
    }
    Ok(())
}

pub fn resolve_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    let structures: BTreeMap<String, Structure> = module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect();
    let mut env = TypeEnv::new(&structures, &module.selects);
    let mut ctx =
        EvalContext::new(BTreeMap::new(), structures.clone()).with_selects(&module.selects);
    let formulas: Vec<_> = module
        .statics
        .iter()
        .map(|p| {
            // the rules of a property and of the structures it builds are needed first
            let built = constructor_names(&p.value);
            let limits = module
                .structures
                .iter()
                .filter(|s| built.contains(&s.name))
                .flat_map(|s| &s.properties)
                .flat_map(|property| property.rules.static_names());
            let uses = std::iter::once(p.value.as_str())
                .chain(p.rules.static_names())
                .chain(limits)
                .collect();
            (p.name.as_str(), uses)
        })
        .collect();
    for position in calculation_order("static", &formulas)? {
        let property = &module.statics[position];
        check_formula_type(
            &format!("static '{}'", property.name),
            "value",
            &property.value,
            &property.type_expr,
            &env,
        )?;
        env.declare(&property.name, &property.type_expr);
        let value = evaluate_formula(&property.value, &ctx)
            .map_err(|err| err.within(&format!("static '{}'", property.name)))?;
        if !value_matches_type(&value, &property.type_expr) {
            let actual = runtime_type_name(&value);
            return Err(MelocDiagnostic::new(
                ErrorCode::TypeMismatch,
                format!(
                    "value '{}' is type [{actual}], but '{}' was expected",
                    property.value, property.type_expr
                ),
            )
            .within(&format!("static '{}'", property.name)));
        }
        property
            .rules
            .check(&format!("static '{}'", property.name), &value, &ctx.statics)?;
        Arc::make_mut(&mut ctx.statics).insert(property.name.clone(), value);
    }
    Ok(Arc::unwrap_or_clone(ctx.statics))
}

/// Checks that the display names of a select are those of all its options.
fn check_display_names(select: &crate::model::Select) -> Result<()> {
    let Some(names) = &select.display_names else {
        return Ok(());
    };
    if let Some((option, _)) = names.iter().find(|(o, _)| !select.options.contains(o)) {
        return Err(MelocDiagnostic::new(
            ErrorCode::TypeUnknownOption,
            format!(
                "'display-names' has '{option}', which is not an option; available options: {}",
                select.options.join(", ")
            ),
        ));
    }
    let missing: Vec<&str> = select
        .options
        .iter()
        .filter(|option| !names.iter().any(|(name, _)| name == *option))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(MelocDiagnostic::new(
            ErrorCode::TypeMissingOption,
            format!(
                "'display-names' needs one for each option; missing: {}",
                missing.join(", ")
            ),
        ));
    }
    Ok(())
}

/// Checks that a table has exactly one result for each option of its select,
/// and one for `none` when the property is optional.
fn check_result_by_option(table: &ResultByOption, env: &TypeEnv) -> Result<()> {
    let property = &table.property;
    let invalid = |code, message| Err(MelocDiagnostic::new(code, message));
    let Some(type_) = env.properties.get(property) else {
        return invalid(
            ErrorCode::TypeUnknownProperty,
            format!("'property' must be the name of a property, but '{property}' is not"),
        );
    };
    let (inner, is_optional) = match type_ {
        Type::Optional(inner) => (&**inner, true),
        other => (other, false),
    };
    let select = match inner {
        Type::Named(name) => env.selects.get(name),
        _ => None,
    };
    let Some(select) = select else {
        return invalid(
            ErrorCode::TypeMismatch,
            format!(
                "'property' must hold an option of a select, but '{property}' is type [{type_}]"
            ),
        );
    };
    let expected: Vec<&str> = is_optional
        .then_some("none")
        .into_iter()
        .chain(select.options.iter().map(String::as_str))
        .collect();
    if let Some((option, _)) = table
        .results
        .iter()
        .find(|(option, _)| !expected.contains(&option.as_str()))
    {
        let reason = if option == "none" {
            format!("'{property}' is never none, so it needs no result for it")
        } else {
            format!(
                "select '{}' has no option '{option}'; available options: {}",
                select.name,
                select.options.join(", ")
            )
        };
        return invalid(ErrorCode::TypeUnknownOption, reason);
    }
    let missing: Vec<&str> = expected
        .into_iter()
        .filter(|option| !table.results.iter().any(|(name, _)| name == option))
        .collect();
    if !missing.is_empty() {
        return invalid(
            ErrorCode::TypeMissingOption,
            format!(
                "'results' needs one for each value of '{property}'; missing: {}",
                missing.join(", ")
            ),
        );
    }
    Ok(())
}

/// Checks every rule whose value is the name of a static property.
fn validate_rules(module: &Module, statics: &BTreeMap<String, RuntimeValue>) -> Result<()> {
    let properties = (module
        .inputs
        .iter()
        .map(|p| (format!("input '{}'", p.name), &p.rules)))
    .chain((module.statics.iter()).map(|p| (format!("static '{}'", p.name), &p.rules)))
    .chain((module.derived.iter()).map(|p| (format!("derived '{}'", p.name), &p.rules)))
    .chain((module.output.iter()).map(|p| ("output".to_string(), &p.rules)))
    .chain(module.structures.iter().flat_map(|s| {
        (s.properties.iter()).map(|p| {
            let place = format!("structure '{}': property '{}'", s.name, p.name);
            (place, &p.rules)
        })
    }));
    for (place, rules) in properties {
        rules.validate(statics).map_err(|err| err.within(&place))?;
    }
    Ok(())
}

/// The derived properties in the order in which they must be calculated.
pub(crate) fn deriveds_in_order(module: &Module) -> Result<Vec<&Derived>> {
    let formulas: Vec<_> = module
        .derived
        .iter()
        .map(|d| (d.name.as_str(), d.calculation.formulas()))
        .collect();
    let order = calculation_order("derived", &formulas)?;
    Ok(order.into_iter().map(|p| &module.derived[p]).collect())
}

pub fn validate_module(module: &Module) -> Result<()> {
    let _statics = validate_module_with_statics(module)?;
    Ok(())
}

pub fn validate_module_with_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    validate(module)
        .and_then(|statics| {
            check_examples(module, &statics)?;
            Ok(statics)
        })
        .map_err(MelocDiagnostic::in_module)
}

fn validate(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    validate_doctype(&module.doctype)?;
    validate_safe_name(&module.name, "module name")?;
    if let Some(version) = &module.version
        && !is_semver(version)
    {
        return Err(MelocDiagnostic::new(
            ErrorCode::VersionInvalidVersion,
            format!(
                "invalid version '{version}': expected a complete semantic version, such as '1.0.0'"
            ),
        ));
    }

    // Structure names are collected first so property type expressions can
    // reference other structures (forward references allowed, anidación).
    let mut structure_names = std::collections::BTreeSet::new();
    let structures_map: BTreeMap<String, Structure> = module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect();
    for (position, structure) in module.structures.iter().enumerate() {
        let place = item_place("structures", position);
        if !structure_names.insert(structure.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("duplicate structure name '{}'", structure.name),
            )
            .within(&place));
        }
    }

    reject_endless_structures(module)?;

    // Selects share their scope with the properties: `player.x`.
    let mut property_names = std::collections::BTreeSet::new();
    let mut type_names = structure_names.clone();
    for (position, select) in module.selects.iter().enumerate() {
        let place = item_place("selects", position);
        validate_safe_name(&select.name, "select name").map_err(|err| err.within(&place))?;
        if TYPE_KEYWORDS.contains(&select.name.as_str()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameReserved,
                format!("select name '{}' is reserved", select.name),
            )
            .within(&place));
        }
        if !type_names.insert(select.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("select name '{}' is already used", select.name),
            )
            .within(&place));
        }
        property_names.insert(select.name.clone());
        if select.options.is_empty() {
            return Err(MelocDiagnostic::new(
                ErrorCode::FieldEmpty,
                format!("field 'options' must not be empty"),
            )
            .within(&format!("select '{}'", select.name)));
        }
        let mut options = std::collections::BTreeSet::new();
        for (position, option) in select.options.iter().enumerate() {
            let place = format!(
                "select '{}': {}",
                select.name,
                item_place("options", position)
            );
            validate_option_name(option).map_err(|err| err.within(&place))?;
            if !options.insert(option) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::NameDuplicate,
                    format!("duplicate option '{option}'"),
                )
                .within(&place));
            }
        }
        check_display_names(select)
            .map_err(|err| err.within(&format!("select '{}'", select.name)))?;
    }

    for (position, property) in module.statics.iter().enumerate() {
        let place = item_place("static", position);
        validate_safe_name(&property.name, "static name").map_err(|err| err.within(&place))?;
        if !property_names.insert(property.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("duplicate property name '{}'", property.name),
            )
            .within(&place));
        }
        validate_type_expr_with_names(&property.type_expr, &type_names)
            .map_err(|err| err.within(&format!("static '{}'", property.name)))?;
        if property.value.trim().is_empty() {
            return Err(MelocDiagnostic::new(
                ErrorCode::FieldEmpty,
                format!("field 'value' must not be empty"),
            )
            .within(&format!("static '{}'", property.name)));
        }
    }

    let statics = resolve_statics(module)?;
    validate_rules(module, &statics)?;

    // Derived formulas see the statics, the inputs and the other deriveds.
    let mut env = TypeEnv::new(&structures_map, &module.selects);
    for property in &module.statics {
        env.declare(&property.name, &property.type_expr);
    }

    let mut input_names = std::collections::BTreeSet::new();
    for (position, input) in module.inputs.iter().enumerate() {
        let place = item_place("inputs", position);
        validate_safe_name(&input.name, "input name").map_err(|err| err.within(&place))?;
        if !input_names.insert(input.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("duplicate input name '{}'", input.name),
            )
            .within(&place));
        }
        if !property_names.insert(input.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("property name '{}' is already used", input.name),
            )
            .within(&place));
        }
        validate_type_expr_with_names(&input.type_expr, &type_names)
            .map_err(|err| err.within(&format!("input '{}'", input.name)))?;
        env.declare(&input.name, &input.type_expr);
    }

    let mut derived_names = std::collections::BTreeSet::new();
    for (position, derived) in module.derived.iter().enumerate() {
        let place = item_place("derived", position);
        validate_safe_name(&derived.name, "derived name").map_err(|err| err.within(&place))?;
        if !derived_names.insert(derived.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("duplicate derived name '{}'", derived.name),
            )
            .within(&place));
        }
        if !property_names.insert(derived.name.clone()) {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("property name '{}' is already used", derived.name),
            )
            .within(&place));
        }
        validate_type_expr_with_names(&derived.type_expr, &type_names)
            .map_err(|err| err.within(&format!("derived '{}'", derived.name)))?;
        if let Calculation::Formula(formula) = &derived.calculation
            && formula.trim().is_empty()
        {
            return Err(MelocDiagnostic::new(
                ErrorCode::FieldEmpty,
                format!("field 'formula' must not be empty"),
            )
            .within(&format!("derived '{}'", derived.name)));
        }
    }
    for derived in deriveds_in_order(module)? {
        let place = format!("derived '{}'", derived.name);
        match &derived.calculation {
            Calculation::Formula(formula) => {
                check_formula_type(&place, "formula", formula, &derived.type_expr, &env)?;
            }
            Calculation::ResultByOption(table) => {
                check_result_by_option(table, &env).map_err(|err| err.within(&place))?;
                for (option, formula) in &table.results {
                    let place = format!("{place}, result '{option}'");
                    check_formula_type(&place, "formula", formula, &derived.type_expr, &env)?;
                }
            }
        }
        env.declare(&derived.name, &derived.type_expr);
    }

    if let Some(output) = &module.output {
        validate_type_expr_with_names(&output.type_expr, &type_names)
            .map_err(|err| err.within("output"))?;
        if output.formula.trim().is_empty() {
            return Err(MelocDiagnostic::new(
                ErrorCode::FieldEmpty,
                "field 'formula' must not be empty",
            )
            .within("output"));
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
    for (position, structure) in module.structures.iter().enumerate() {
        let place = item_place("structures", position);

        validate_safe_name(&structure.name, "structure name").map_err(|err| err.within(&place))?;
        if TYPE_KEYWORDS.contains(&structure.name.as_str())
            || RESERVED_WORDS.contains(&structure.name.as_str())
        {
            return Err(MelocDiagnostic::new(
                ErrorCode::NameReserved,
                format!("structure name '{}' is reserved", structure.name),
            )
            .within(&place));
        }
        let mut property_names = std::collections::BTreeSet::new();
        for (position, prop) in structure.properties.iter().enumerate() {
            let place = format!(
                "structure '{}': {}",
                structure.name,
                item_place("properties", position)
            );
            validate_safe_name(&prop.name, "structure property name")
                .map_err(|err| err.within(&place))?;
            if !property_names.insert(prop.name.clone()) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::NameDuplicate,
                    format!("duplicate property name '{}'", prop.name),
                )
                .within(&place));
            }
            validate_type_expr_with_names(&prop.type_expr, &type_names).map_err(|err| {
                err.within(&format!(
                    "structure '{}': property '{}'",
                    structure.name, prop.name
                ))
            })?;
        }
    }

    Ok(statics)
}

/// The place of an element that cannot be named, counted from 1.
pub(crate) fn item_place(field: &str, index: usize) -> String {
    format!("{field}, item {}", index + 1)
}

/// Rejects structures that always need another value of themselves, because no
/// value of them could ever be built (spec §4.10).
fn reject_endless_structures(module: &Module) -> Result<()> {
    let names: Vec<&str> = module.structures.iter().map(|s| s.name.as_str()).collect();
    let uses: Vec<Vec<usize>> = module
        .structures
        .iter()
        .map(|structure| {
            structure
                .properties
                .iter()
                .filter_map(|p| {
                    let needed = Type::parse(&p.type_expr);
                    names.iter().position(|name| needed.requires(name))
                })
                .collect()
        })
        .collect();
    dependency_order(&names, &uses)
        .map(|_| ())
        .map_err(|cycle| {
            MelocDiagnostic::new(
                ErrorCode::DeclarationEndlessStructure,
                format!(
                    "a structure cannot require itself: {}; make one of the properties optional",
                    cycle.join(" → ")
                ),
            )
            .within(&format!("structure '{}'", cycle[0]))
        })
}

fn validate_doctype(doctype: &str) -> Result<()> {
    let prefix = "meloc@";
    let suffix = "/module";
    if !doctype.starts_with(prefix) || !doctype.ends_with(suffix) {
        return Err(MelocDiagnostic::new(
            ErrorCode::VersionInvalidDoctype,
            format!("invalid doctype '{doctype}': expected 'meloc@<semver>/module'"),
        ));
    }
    let version = &doctype[prefix.len()..doctype.len() - suffix.len()];
    if !is_semver(version) {
        return Err(MelocDiagnostic::new(
            ErrorCode::VersionInvalidDoctype,
            format!("invalid version in doctype: '{version}'"),
        ));
    }
    if !is_supported(version) {
        return Err(MelocDiagnostic::new(
            ErrorCode::VersionUnsupported,
            format!(
                "the module follows version {version} of the specification, \
             but this interpreter only supports {SPEC_VERSION} and the versions compatible with it"
            ),
        ));
    }
    Ok(())
}

/// Whether a module of `version` works as in `SPEC_VERSION` (spec §10). Below
/// 1.0, only the patch number can change. A pre-release has to be the same one.
fn is_supported(version: &str) -> bool {
    let without_build = version.split('+').next().unwrap_or(version);
    let minor = |version: &str| version.rsplit_once('.').map(|(minor, _)| minor.to_string());
    without_build == SPEC_VERSION
        || (!without_build.contains('-') && minor(without_build) == minor(SPEC_VERSION))
}

/// Semantic Versioning 2.0.0: `MAJOR.MINOR.PATCH[-pre-release][+build]`.
fn is_semver(version: &str) -> bool {
    let is_number = |part: &str| {
        !part.is_empty()
            && part.chars().all(|c| c.is_ascii_digit())
            && (part == "0" || !part.starts_with('0'))
    };
    let is_identifier = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let (rest, build) = match version.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (version, None),
    };
    let (core, pre_release) = match rest.split_once('-') {
        Some((core, pre_release)) => (core, Some(pre_release)),
        None => (rest, None),
    };
    core.split('.').count() == 3
        && core.split('.').all(is_number)
        && build.is_none_or(|b| b.split('.').all(is_identifier))
        && pre_release.is_none_or(|p| {
            p.split('.').all(|part| {
                is_identifier(part)
                    && (is_number(part) || !part.chars().all(|c| c.is_ascii_digit()))
            })
        })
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
        RuntimeValue::Option { select, .. } => select.clone(),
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
                // structure or select: match by name
                matches!(
                    value,
                    RuntimeValue::Structure { name, .. }
                        | RuntimeValue::Option { select: name, .. } if name == base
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
    validate_name_form(name, context)?;
    if RESERVED_WORDS.contains(&name) {
        return Err(reserved_name(name, context, "reserved word"));
    }
    Ok(())
}

/// An option can be a reserved word, because it is always written after the
/// name of its select. `none` cannot: in `result-by-option` it is the result
/// for an empty value.
fn validate_option_name(name: &str) -> Result<()> {
    let context = "select option";
    validate_name_form(name, context)?;
    if name == "none" {
        return Err(reserved_name(
            name,
            context,
            "it already means that there is no value",
        ));
    }
    Ok(())
}

fn reserved_name(name: &str, context: &str, reason: &str) -> MelocDiagnostic {
    MelocDiagnostic::new(
        ErrorCode::NameReserved,
        format!("invalid {context} '{name}': {reason}"),
    )
}

fn validate_name_form(name: &str, context: &str) -> Result<()> {
    if name.is_empty() || name.len() > 64 {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameInvalid,
            format!("invalid {context} '{name}': length must be between 1 and 64"),
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameInvalid,
            format!(
                "invalid {context} '{name}': only lowercase letters, digits and hyphens are allowed"
            ),
        ));
    }
    if name.contains("--") {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameInvalid,
            format!("invalid {context} '{name}': consecutive hyphens are not allowed"),
        ));
    }
    let first = name.chars().next().unwrap();
    if !first.is_ascii_lowercase() {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameInvalid,
            format!("invalid {context} '{name}': must start with a letter"),
        ));
    }
    let last = name.chars().last().unwrap();
    if !(last.is_ascii_lowercase() || last.is_ascii_digit()) {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameInvalid,
            format!("invalid {context} '{name}': must end with a letter or digit"),
        ));
    }
    Ok(())
}

pub fn validate_type_expr(expr: &str) -> Result<()> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err(MelocDiagnostic::new(
            ErrorCode::FieldEmpty,
            "field 'type' must not be empty",
        ));
    }
    let empty_set = std::collections::BTreeSet::new();
    let mut parser = TypeParser::new(expr, &empty_set);
    parser.parse_type().map_err(|mut err| {
        if err.code == ErrorCode::DeclarationInvalidType {
            err.message = format!("invalid type expression '{expr}': {}", err.message);
        }
        err
    })?;
    if parser.remaining() != 0 {
        return Err(MelocDiagnostic::new(
            ErrorCode::DeclarationInvalidType,
            format!("invalid type expression '{expr}': unexpected trailing content"),
        ));
    }
    Ok(())
}

/// Like `validate_type_expr`, but also accepts user-defined structure and select names
/// as valid type expressions (e.g. `person` or `person?`).
fn validate_type_expr_with_names(
    expr: &str,
    structure_names: &std::collections::BTreeSet<String>,
) -> Result<()> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err(MelocDiagnostic::new(
            ErrorCode::FieldEmpty,
            "field 'type' must not be empty",
        ));
    }
    let mut parser = TypeParser::new(expr, structure_names);
    parser.parse_type().map_err(|mut err| {
        if err.code == ErrorCode::DeclarationInvalidType {
            err.message = format!("invalid type expression '{expr}': {}", err.message);
        }
        err
    })?;
    if parser.remaining() != 0 {
        return Err(MelocDiagnostic::new(
            ErrorCode::DeclarationInvalidType,
            format!("invalid type expression '{expr}': unexpected trailing content"),
        ));
    }
    Ok(())
}

struct TypeParser<'a> {
    input: &'a str,
    pos: usize,
    /// Lists being read, one inside another.
    depth: usize,
    structure_names: &'a std::collections::BTreeSet<String>,
}

impl<'a> TypeParser<'a> {
    fn new(input: &'a str, structure_names: &'a std::collections::BTreeSet<String>) -> Self {
        Self {
            input,
            pos: 0,
            depth: 0,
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
                return Err(MelocDiagnostic::new(
                    ErrorCode::DeclarationInvalidType,
                    "'list' needs its item type, such as 'list(text)'",
                ));
            }
            self.pos += 1;
            if self.depth == MAX_LEVELS {
                return Err(too_deep());
            }
            self.depth += 1;
            self.parse_type()?;
            self.depth -= 1;
            if self.peek() != Some(')') {
                return Err(MelocDiagnostic::new(
                    ErrorCode::DeclarationInvalidType,
                    "a ')' is missing or misplaced",
                ));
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
            Err(MelocDiagnostic::new(
                ErrorCode::DeclarationUnknownType,
                format!("unknown type '{}'", self.rest()),
            ))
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
