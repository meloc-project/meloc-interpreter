//! Execution of Meloc modules (MVP scope).

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::formula::evaluator::values_equal;
use crate::formula::native::check_writable;
use crate::formula::types::{Type, TypeEnv, formula_type};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Calculation, Example, Module, StaticAccess, Structure};
use crate::validation::{
    check_formula_type, deriveds_in_order, item_place, validate_module_with_statics,
};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;

/// The properties that can be read from outside, without the private ones.
#[derive(Debug)]
pub struct ExecutionResult {
    pub output: Option<RuntimeValue>,
    pub inputs: BTreeMap<String, RuntimeValue>,
    pub statics: BTreeMap<String, RuntimeValue>,
    pub deriveds: BTreeMap<String, RuntimeValue>,
}

pub fn execute_module(
    module: &Module,
    provided: &BTreeMap<String, String>,
) -> Result<ExecutionResult> {
    execute(module, provided).map_err(MelocDiagnostic::in_module)
}

fn execute(module: &Module, provided: &BTreeMap<String, String>) -> Result<ExecutionResult> {
    let statics = validate_module_with_statics(module)?;
    let mut result = calculate(module, statics, provided)?;
    for property in &module.statics {
        if property.access == StaticAccess::Private {
            result.statics.remove(&property.name);
        }
    }
    for property in &module.derived {
        if property.access == StaticAccess::Private {
            result.deriveds.remove(&property.name);
        }
    }
    Ok(result)
}

/// Checks that the module meets its examples (spec §4.12).
pub(crate) fn check_examples(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
) -> Result<()> {
    for (position, example) in module.examples.iter().enumerate() {
        check_example(module, statics, example)
            .map_err(|err| err.within(&item_place("examples", position)))?;
    }
    Ok(())
}

fn check_example(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    example: &Example,
) -> Result<()> {
    let provided = example.inputs.iter().cloned().collect();
    let result = calculate(module, statics.clone(), &provided)?;
    let structures = structures_by_name(module);
    let (env, ctx) = statics_scope(module, statics, &structures);

    let check = |place: &str, type_expr: &str, expected: &str, actual: &RuntimeValue| {
        check_formula_type(place, "value", expected, type_expr, &env)?;
        let expected = evaluate_formula(expected, &ctx).map_err(|err| err.within(place))?;
        if values_equal(&expected, actual) {
            return Ok(());
        }
        let intention = match &example.intention {
            Some(intention) => format!(" ({intention})"),
            None => String::new(),
        };
        Err(MelocDiagnostic::new(
            ErrorCode::ExampleNotMet,
            format!(
                "it should be {}, but it is {}{intention}",
                expected.to_meloc(),
                actual.to_meloc()
            ),
        )
        .within(place))
    };

    for (name, expected) in &example.derived {
        let place = format!("derived '{name}'");
        let Some(derived) = module.derived.iter().find(|d| d.name == *name) else {
            return Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownProperty,
                "the module does not declare it",
            )
            .within(&place));
        };
        check(&place, &derived.type_expr, expected, &result.deriveds[name])?;
    }
    if let Some(expected) = &example.output {
        let (Some(output), Some(actual)) = (&module.output, &result.output) else {
            return Err(
                MelocDiagnostic::new(ErrorCode::FieldUnknown, "the module has no output")
                    .within("output"),
            );
        };
        check("output", &output.type_expr, expected, actual)?;
    }
    Ok(())
}

fn structures_by_name(module: &Module) -> BTreeMap<String, Structure> {
    module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect()
}

/// What can be used in the values written outside the formulas of the module:
/// those of the provided inputs and those of the examples.
fn statics_scope<'a>(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    structures: &'a BTreeMap<String, Structure>,
) -> (TypeEnv<'a>, EvalContext) {
    let mut env = TypeEnv::new(structures, &module.selects);
    for property in &module.statics {
        env.declare(&property.name, &property.type_expr);
    }
    let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone(), structures.clone())
        .with_selects(&module.selects);
    (env, ctx)
}

/// Calculates every property of a valid module, including the private ones.
fn calculate(
    module: &Module,
    statics: BTreeMap<String, RuntimeValue>,
    provided: &BTreeMap<String, String>,
) -> Result<ExecutionResult> {
    let structures = structures_by_name(module);

    let mut resolved: BTreeMap<String, RuntimeValue> = BTreeMap::new();

    for input in &module.inputs {
        if let Some(raw) = provided.get(&input.name) {
            let value = parse_input_value(&input.type_expr, raw, module, &statics, &structures)
                .map_err(|err| err.within(&format!("input '{}'", input.name)))?;
            input
                .rules
                .check(&format!("input '{}'", input.name), &value, &statics)?;
            resolved.insert(input.name.clone(), value);
        } else if is_optional_type(&input.type_expr) {
            resolved.insert(input.name.clone(), RuntimeValue::None);
        } else {
            return Err(MelocDiagnostic::new(
                ErrorCode::InputMissing,
                "it needs a value, but none was provided",
            )
            .within(&format!("input '{}'", input.name)));
        }
    }

    // reject unknown provided inputs
    for key in provided.keys() {
        if !module.inputs.iter().any(|i| i.name == *key) {
            return Err(MelocDiagnostic::new(
                ErrorCode::InputUnknown,
                "the module does not declare it",
            )
            .within(&format!("input '{key}'")));
        }
    }

    // Each derived property can see inputs, statics and the deriveds that its
    // formula uses, which are evaluated first.
    let mut deriveds: BTreeMap<String, RuntimeValue> = BTreeMap::new();
    for derived in deriveds_in_order(module)? {
        let mut ctx =
            EvalContext::with_statics(resolved.clone(), statics.clone(), structures.clone())
                .with_selects(&module.selects);
        ctx.deriveds = deriveds.clone();
        let place = format!("derived '{}'", derived.name);
        let value = match &derived.calculation {
            Calculation::Formula(formula) => {
                evaluate_formula(formula, &ctx).map_err(|err| err.within(&place))?
            }
            Calculation::ResultByOption(table) => {
                let option = match evaluate_formula(&table.property, &ctx) {
                    Ok(RuntimeValue::Option { option, .. }) => option,
                    Ok(_) => "none".to_string(),
                    Err(err) => return Err(err.within(&place)),
                };
                let (_, formula) = table
                    .results
                    .iter()
                    .find(|(name, _)| *name == option)
                    .expect("validation requires a result for each option");
                evaluate_formula(formula, &ctx)
                    .map_err(|err| err.within(&format!("{place}, result '{option}'")))?
            }
        };
        if !crate::validation::value_matches_type(&value, &derived.type_expr) {
            if let Some(detail) = crate::validation::list_item_mismatch(&value, &derived.type_expr)
            {
                return Err(MelocDiagnostic::new(ErrorCode::TypeMismatch, detail));
            }
            return Err(MelocDiagnostic::new(
                ErrorCode::TypeMismatch,
                format!(
                    "derived '{}' produces type [{}], but derived.type '{}' was expected",
                    derived.name,
                    crate::validation::runtime_type_name(&value),
                    derived.type_expr
                ),
            ));
        }
        derived
            .rules
            .check(&format!("derived '{}'", derived.name), &value, &statics)?;
        deriveds.insert(derived.name.clone(), value);
    }

    let output = if let Some(output) = &module.output {
        let mut ctx =
            EvalContext::with_statics(resolved.clone(), statics.clone(), structures.clone())
                .with_selects(&module.selects);
        ctx.deriveds = deriveds.clone();
        let value = evaluate_formula(&output.formula, &ctx).map_err(|err| err.within("output"))?;
        if !crate::validation::value_matches_type(&value, &output.type_expr) {
            if let Some(detail) = crate::validation::list_item_mismatch(&value, &output.type_expr) {
                return Err(MelocDiagnostic::new(ErrorCode::TypeMismatch, detail));
            }
            return Err(MelocDiagnostic::new(
                ErrorCode::TypeMismatch,
                format!(
                    "output formula produces type [{}], but output.type '{}' was expected",
                    crate::validation::runtime_type_name(&value),
                    output.type_expr
                ),
            ));
        }
        output.rules.check("output", &value, &statics)?;
        check_writable(&value).map_err(|err| err.within("output"))?;
        Some(value)
    } else {
        None
    };

    Ok(ExecutionResult {
        output,
        inputs: resolved,
        statics,
        deriveds,
    })
}

fn is_optional_type(type_expr: &str) -> bool {
    type_expr.trim().ends_with('?')
}

fn parse_input_value(
    type_expr: &str,
    raw: &str,
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    structures: &BTreeMap<String, Structure>,
) -> Result<RuntimeValue> {
    let invalid = |err: MelocDiagnostic| {
        MelocDiagnostic::new(
            ErrorCode::InputInvalidValue,
            format!(
                "value '{raw}' cannot be calculated: {} ({})",
                err.message, err.code
            ),
        )
    };
    let (env, ctx) = statics_scope(module, statics, structures);
    let actual = formula_type(raw, &env).map_err(invalid)?;
    if !Type::parse(type_expr).accepts(&actual) {
        return Err(MelocDiagnostic::new(
            ErrorCode::InputTypeMismatch,
            format!("value '{raw}' is type [{actual}], but '{type_expr}' was expected"),
        ));
    }
    evaluate_formula(raw, &ctx).map_err(invalid)
}
