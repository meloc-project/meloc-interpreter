//! Validation for Meloc modules (MVP scope).

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::execution::{check_tests, structures_by_name};
use crate::formula::order::{
    calculation_order, constructor_names, dependency_order, property_names,
};
use crate::formula::parser::{MAX_LEVELS, too_deep};
use crate::formula::types::{Type, TypeEnv, formula_type, possibly_none_note};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Calculation, Derived, Module, ResultByOption, Select, Static, StaticAccess};
use crate::rules::Rules;
use crate::value::RuntimeValue;
use std::collections::{BTreeMap, BTreeSet};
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

/// The static properties in the order in which they must be calculated, with
/// the formulas and names that each one uses.
fn statics_in_order(module: &Module) -> Result<Vec<(&Static, Vec<&str>)>> {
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
            let uses: Vec<&str> = std::iter::once(p.value.as_str())
                .chain(p.rules.static_names())
                .chain(limits)
                .collect();
            (p.name.as_str(), uses)
        })
        .collect();
    let order = calculation_order("static", &formulas)?;
    Ok(order
        .into_iter()
        .map(|p| (&module.statics[p], formulas[p].1.clone()))
        .collect())
}

/// Calculates the static properties. One that uses another with an error is
/// skipped, because its own error would only be a consequence.
fn resolve_statics(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    let mut ctx =
        EvalContext::new(BTreeMap::new(), structures_by_name(module)).with_selects(&module.selects);
    let mut errors = Vec::new();
    let mut failed = BTreeSet::new();
    for (property, uses) in statics_in_order(module)? {
        let is_consequence = (uses.iter().flat_map(|formula| property_names(formula)))
            .any(|name| failed.contains(&name));
        if is_consequence {
            failed.insert(property.name.clone());
            continue;
        }
        match resolve_static(property, &ctx) {
            Ok(value) => {
                Arc::make_mut(&mut ctx.statics).insert(property.name.clone(), value);
            }
            Err(err) => {
                failed.insert(property.name.clone());
                errors.push(err.within(&format!("static '{}'", property.name)));
            }
        }
    }
    for (place, rules) in rules_with_place(module) {
        if rules.static_names().any(|name| failed.contains(name)) {
            continue;
        }
        errors.extend((rules.validate(&ctx.statics).err()).map(|err| err.within(&place)));
    }
    MelocDiagnostic::join(errors)?;
    Ok(Arc::unwrap_or_clone(ctx.statics))
}

fn resolve_static(property: &Static, ctx: &EvalContext) -> Result<RuntimeValue> {
    let value = evaluate_formula(&property.value, ctx)?;
    if !value_matches_type(&value, &property.type_expr) {
        let actual = runtime_type_name(&value);
        return Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!(
                "value '{}' is type [{actual}], but '{}' was expected",
                property.value, property.type_expr
            ),
        ));
    }
    property.rules.check_value(&value, &ctx.statics)?;
    Ok(value)
}

/// Checks that the display names of a select are those of all its options.
fn check_display_names(select: &Select) -> Result<()> {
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

/// The rules of every property, except the static ones, whose rules are checked
/// with their value.
fn rules_with_place(module: &Module) -> impl Iterator<Item = (String, &Rules)> {
    (module.inputs.iter())
        .map(|p| (format!("input '{}'", p.name), &p.rules))
        .chain((module.derived.iter()).map(|p| (format!("derived '{}'", p.name), &p.rules)))
        .chain((module.output.iter()).map(|p| ("output".to_string(), &p.rules)))
        .chain(module.structures.iter().flat_map(|s| {
            (s.properties.iter()).map(|p| {
                let place = format!("structure '{}': property '{}'", s.name, p.name);
                (place, &p.rules)
            })
        }))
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
            check_tests(module, &statics, None)?;
            Ok(statics)
        })
        .map_err(MelocDiagnostic::in_module)
}

/// Validates a module by stages (spec §9.1). All the errors of a stage are
/// reported, and the next one only starts when there are none. The reader has
/// already checked the document and the fields.
fn validate(module: &Module) -> Result<BTreeMap<String, RuntimeValue>> {
    validate_doctype(&module.doctype)?;
    check_declarations(module)?;
    check_formulas(module)?;
    let statics = resolve_statics(module)?;
    check_unused(module)?;
    Ok(statics)
}

/// Checks that the module uses everything it declares (spec §7.1). Open
/// properties are for others, and uses in tests do not count. The rules of a
/// derived property can reject the inputs, so one that has them is used.
fn check_unused(module: &Module) -> Result<()> {
    let formulas: Vec<&str> = (module.statics.iter().map(|p| p.value.as_str()))
        .chain((module.derived.iter()).flat_map(|p| p.calculation.formulas()))
        .chain(module.output.iter().map(|p| p.formula.as_str()))
        .collect();
    let mut used: BTreeSet<String> = formulas.iter().flat_map(|f| property_names(f)).collect();
    let rules = (module.statics.iter().map(|p| &p.rules))
        .chain(rules_with_place(module).map(|(_, rules)| rules));
    used.extend(rules.flat_map(Rules::static_names).map(str::to_string));

    // the name of a select is read like the one of a property
    let selects = module.selects.iter().map(|s| &s.name);
    let mut used_types: BTreeSet<String> = selects.filter(|n| used.contains(*n)).cloned().collect();
    used_types.extend(formulas.iter().flat_map(|f| constructor_names(f)));
    let types = (module.inputs.iter().map(|p| &p.type_expr))
        .chain(module.statics.iter().map(|p| &p.type_expr))
        .chain(module.derived.iter().map(|p| &p.type_expr))
        .chain(module.output.iter().map(|p| &p.type_expr));
    used_types.extend(types.flat_map(|t| type_names(t)).map(str::to_string));
    for structure in &module.structures {
        let names = (structure.properties.iter()).flat_map(|p| type_names(&p.type_expr));
        // a structure that only uses itself is not used
        used_types.extend(names.filter(|n| *n != structure.name).map(str::to_string));
    }

    let open = StaticAccess::Open;
    let inputs = module.inputs.iter().map(|p| ("input", &p.name));
    let statics = (module.statics.iter().filter(|p| p.access != open)).map(|p| ("static", &p.name));
    let deriveds = (module.derived.iter())
        .filter(|p| p.access != open && p.rules == Rules::default())
        .map(|p| ("derived", &p.name));
    let selects = module.selects.iter().map(|s| ("select", &s.name));
    let structures = module.structures.iter().map(|s| ("structure", &s.name));
    let properties = (inputs.chain(statics).chain(deriveds)).filter(|(_, n)| !used.contains(*n));
    let types = (selects.chain(structures)).filter(|(_, n)| !used_types.contains(*n));
    let errors = (properties.chain(types))
        .map(|(kind, name)| {
            let message = match kind {
                "static" | "derived" => "nothing in the module uses it, and it is not open",
                _ => "nothing in the module uses it",
            };
            MelocDiagnostic::new(ErrorCode::DeclarationUnused, message)
                .within(&format!("{kind} '{name}'"))
        })
        .collect();
    MelocDiagnostic::join(errors)
}

/// The names that a type expression has, including those of the native types.
fn type_names(type_expr: &str) -> impl Iterator<Item = &str> {
    type_expr
        .split(['(', ')', '?', ' '])
        .filter(|name| !name.is_empty())
}

/// Checks a name and adds it to those of its scope.
fn declare_name(names: &mut BTreeSet<String>, name: &str, kind: &str) -> Result<()> {
    validate_safe_name(name, &format!("{kind} name"))?;
    if !names.insert(name.to_string()) {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameDuplicate,
            format!("{kind} name '{name}' is already used"),
        ));
    }
    Ok(())
}

/// Like `declare_name`, but for the names that can be used as a type.
fn declare_type(names: &mut BTreeSet<String>, name: &str, kind: &str) -> Result<()> {
    if TYPE_KEYWORDS.contains(&name) {
        return Err(MelocDiagnostic::new(
            ErrorCode::NameReserved,
            format!("{kind} name '{name}' is reserved"),
        ));
    }
    declare_name(names, name, kind)
}

fn check_not_blank(field: &str, text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(MelocDiagnostic::new(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        ));
    }
    Ok(())
}

/// Checks the names and the types of every element.
fn check_declarations(module: &Module) -> Result<()> {
    let mut errors = Vec::new();
    errors.extend(validate_safe_name(&module.name, "module name").err());
    if let Some(version) = &module.version
        && !is_semver(version)
    {
        errors.push(MelocDiagnostic::new(
            ErrorCode::VersionInvalidVersion,
            format!(
                "invalid version '{version}': expected a complete semantic version, such as '1.0.0'"
            ),
        ));
    }

    // Structures and selects go first, because any type can use them.
    let mut type_names = BTreeSet::new();
    for (position, structure) in module.structures.iter().enumerate() {
        let declared = declare_type(&mut type_names, &structure.name, "structure");
        errors.extend(
            declared
                .err()
                .map(|err| err.within(&item_place("structures", position))),
        );
    }
    // Selects share their scope with the properties: `player.x`.
    let mut names = BTreeSet::new();
    for (position, select) in module.selects.iter().enumerate() {
        let declared = declare_type(&mut type_names, &select.name, "select");
        names.insert(select.name.clone());
        let place = place_of("selects", "select", position, &select.name, &declared);
        errors.extend(
            declared
                .err()
                .map(|err| err.within(&item_place("selects", position))),
        );
        errors.extend(check_options(select).err().map(|err| err.within(&place)));
    }

    // A type that uses a structure or a select with a wrong name is only a
    // consequence of that error.
    let wrong_names: BTreeSet<&str> = (module.structures.iter().map(|s| s.name.as_str()))
        .chain(module.selects.iter().map(|s| s.name.as_str()))
        .filter(|name| !type_names.contains(*name))
        .collect();
    let check_type = |type_expr: &str| {
        let base = type_expr.rsplit('(').next().unwrap_or(type_expr);
        if wrong_names.contains(base.trim_end_matches([')', '?'])) {
            return Ok(());
        }
        validate_type_expr_with_names(type_expr, &type_names)
    };

    // Checks the name of a property, its type and its formula, if it has one.
    let mut check = |names: &mut BTreeSet<String>,
                     outer: Option<&str>,
                     (field, kind, position): (&str, &str, usize),
                     (name, type_expr): (&str, &str),
                     formula: Option<(&str, &str)>| {
        let declared = declare_name(names, name, kind);
        let place = place_of(field, kind, position, name, &declared);
        let found = [
            (declared.err()).map(|err| err.within(&item_place(field, position))),
            (check_type(type_expr).err()).map(|err| err.within(&place)),
            (formula.and_then(|(field, text)| check_not_blank(field, text).err()))
                .map(|err| err.within(&place)),
        ];
        errors.extend(found.into_iter().flatten().map(|err| match outer {
            Some(outer) => err.within(outer),
            None => err,
        }));
    };
    for (position, p) in module.statics.iter().enumerate() {
        let element = ("static", "static", position);
        let value = Some(("value", p.value.as_str()));
        check(&mut names, None, element, (&p.name, &p.type_expr), value);
    }
    for (position, p) in module.inputs.iter().enumerate() {
        let element = ("inputs", "input", position);
        check(&mut names, None, element, (&p.name, &p.type_expr), None);
    }
    for (position, p) in module.derived.iter().enumerate() {
        let element = ("derived", "derived", position);
        let formula = match &p.calculation {
            Calculation::Formula(formula) => Some(("formula", formula.as_str())),
            Calculation::ResultByOption(_) => None,
        };
        check(&mut names, None, element, (&p.name, &p.type_expr), formula);
    }
    for structure in &module.structures {
        let outer = format!("structure '{}'", structure.name);
        let mut names = BTreeSet::new();
        for (position, p) in structure.properties.iter().enumerate() {
            let element = ("properties", "property", position);
            check(
                &mut names,
                Some(&outer),
                element,
                (&p.name, &p.type_expr),
                None,
            );
        }
    }
    if let Some(output) = &module.output {
        let found = [
            check_type(&output.type_expr),
            check_not_blank("formula", &output.formula),
        ];
        errors.extend(
            found
                .into_iter()
                .filter_map(|r| r.err())
                .map(|err| err.within("output")),
        );
    }

    MelocDiagnostic::join(errors)
}

/// The place of an element: its position when its name cannot identify it.
fn place_of(field: &str, kind: &str, position: usize, name: &str, declared: &Result<()>) -> String {
    match declared {
        Ok(()) => format!("{kind} '{name}'"),
        Err(_) => item_place(field, position),
    }
}

fn check_options(select: &Select) -> Result<()> {
    check_not_blank("options", if select.options.is_empty() { "" } else { "-" })?;
    let mut errors = Vec::new();
    let mut options = BTreeSet::new();
    for (position, option) in select.options.iter().enumerate() {
        let checked = validate_option_name(option).and_then(|()| {
            if options.insert(option) {
                return Ok(());
            }
            Err(MelocDiagnostic::new(
                ErrorCode::NameDuplicate,
                format!("duplicate option '{option}'"),
            ))
        });
        errors.extend(
            checked
                .err()
                .map(|err| err.within(&item_place("options", position))),
        );
    }
    // with an incorrect option, its display name would be wrong too
    MelocDiagnostic::join(errors)?;
    check_display_names(select)
}

/// Checks the type of every formula, and that no property or structure depends
/// on itself.
/// Only the declared types are needed, so a wrong formula does not affect the
/// ones that use its property.
fn check_formulas(module: &Module) -> Result<()> {
    let structures = structures_by_name(module);
    let mut errors = Vec::new();
    errors.extend(reject_endless_structures(module).err());

    let mut env = TypeEnv::new(&structures, &module.selects);
    for property in &module.statics {
        env.declare(&property.name, &property.type_expr);
    }
    for property in &module.statics {
        let place = format!("static '{}'", property.name);
        let checked =
            check_formula_type(&place, "value", &property.value, &property.type_expr, &env);
        errors.extend(checked.err());
    }
    errors.extend(statics_in_order(module).err());

    // Derived formulas also see the inputs and the other deriveds.
    for input in &module.inputs {
        env.declare(&input.name, &input.type_expr);
    }
    for derived in &module.derived {
        env.declare(&derived.name, &derived.type_expr);
    }
    for derived in &module.derived {
        let place = format!("derived '{}'", derived.name);
        let mut check = |place: &str, formula: &str| {
            let checked = check_formula_type(place, "formula", formula, &derived.type_expr, &env);
            errors.extend(checked.err());
        };
        match &derived.calculation {
            Calculation::Formula(formula) => check(&place, formula),
            Calculation::ResultByOption(table) => {
                for (option, formula) in &table.results {
                    check(&format!("{place}, result '{option}'"), formula);
                }
                let checked = check_result_by_option(table, &env);
                errors.extend(checked.err().map(|err| err.within(&place)));
            }
        }
    }
    errors.extend(deriveds_in_order(module).err());

    if let Some(output) = &module.output {
        let checked = check_formula_type(
            "output",
            "formula",
            &output.formula,
            &output.type_expr,
            &env,
        );
        errors.extend(checked.err());
    }
    MelocDiagnostic::join(errors)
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

pub(crate) fn validate_doctype(doctype: &str) -> Result<()> {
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
    let empty_set = BTreeSet::new();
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
fn validate_type_expr_with_names(expr: &str, structure_names: &BTreeSet<String>) -> Result<()> {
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
    structure_names: &'a BTreeSet<String>,
}

impl<'a> TypeParser<'a> {
    fn new(input: &'a str, structure_names: &'a BTreeSet<String>) -> Self {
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
