//! Execution of Meloc modules (MVP scope).

use crate::coverage::Recorder;
use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::formula::evaluator::{eval, values_equal};
use crate::formula::native::check_writable;
use crate::formula::parser::{Expr, parse_formula, parts};
use crate::formula::types::{Type, TypeEnv, formula_type};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Calculation, Module, StaticAccess, Structure, Test};
use crate::validation::{
    check_formula_type, deriveds_in_order, item_place, validate_module_with_statics,
};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;
use std::sync::Arc;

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
    let mut result = calculate(module, statics, provided, Origin::Outside)?;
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

/// Checks that the module passes its tests (spec §4.12).
pub(crate) fn check_tests(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    recorder: Option<&Arc<Recorder>>,
) -> Result<()> {
    let errors = (module.tests.iter().enumerate())
        .filter_map(|(position, test)| {
            let err = check_test(module, statics, test, recorder).err()?;
            Some(err.within(&item_place("tests", position)))
        })
        .collect();
    MelocDiagnostic::join(errors)
}

fn check_test(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    test: &Test,
    recorder: Option<&Arc<Recorder>>,
) -> Result<()> {
    if let Some(recorder) = recorder {
        recorder.start_test(module, test);
    }
    let provided = test.inputs.iter().cloned().collect();
    let result = calculate(module, statics.clone(), &provided, Origin::Test(recorder))?;
    let structures = structures_by_name(module);
    let (env, ctx) = statics_scope(module, statics, &structures);

    let check = |place: &str, type_expr: &str, expected: &str, actual: &RuntimeValue| {
        check_formula_type(place, "value", expected, type_expr, &env)?;
        let expected = evaluate_formula(expected, &ctx).map_err(|err| err.within(place))?;
        if values_equal(&expected, actual) {
            return Ok(());
        }
        let intention = match &test.intention {
            Some(intention) => format!(" ({intention})"),
            None => String::new(),
        };
        Err(MelocDiagnostic::new(
            ErrorCode::TestNotPassed,
            format!(
                "{} was expected, but the result is {}{intention}",
                expected.to_meloc(),
                actual.to_meloc()
            ),
        )
        .within(place))
    };

    let mut errors = Vec::new();
    for (name, expected) in &test.expected_derived {
        let place = format!("expected-derived '{name}'");
        errors.extend(match module.derived.iter().find(|d| d.name == *name) {
            Some(derived) => {
                check(&place, &derived.type_expr, expected, &result.deriveds[name]).err()
            }
            None => Some(
                MelocDiagnostic::new(
                    ErrorCode::TypeUnknownProperty,
                    "the module does not declare it",
                )
                .within(&place),
            ),
        });
    }
    if let Some(expected) = &test.expected_output {
        errors.extend(match (&module.output, &result.output) {
            (Some(output), Some(actual)) => {
                check("expected-output", &output.type_expr, expected, actual).err()
            }
            _ => Some(
                MelocDiagnostic::new(ErrorCode::FieldUnknown, "the module has no output")
                    .within("expected-output"),
            ),
        });
    }
    MelocDiagnostic::join(errors)
}

pub(crate) fn structures_by_name(module: &Module) -> BTreeMap<String, Structure> {
    module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect()
}

/// What can be used in the values written outside the formulas of the module:
/// those of the provided inputs and those of the tests.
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

/// Who provides the inputs.
#[derive(Clone, Copy)]
enum Origin<'a> {
    /// Whoever executes the module, who cannot use its properties.
    Outside,
    /// A test of the module, which can use its static properties.
    Test(Option<&'a Arc<Recorder>>),
}

/// From outside, an input only admits values: a formula could read the private
/// properties of the module (spec §4.5).
fn check_origin(raw: &str, origin: Origin, module: &Module) -> Result<()> {
    match (origin, parse_formula(raw)) {
        (Origin::Outside, Ok(expr)) if !is_value(&expr, module) => Err(MelocDiagnostic::new(
            ErrorCode::InputInvalidValue,
            format!(
                "'{raw}' is not a value: formulas and names of properties cannot be used here, \
                 and a text needs quotes"
            ),
        )),
        // a syntax error is reported when the value is read
        _ => Ok(()),
    }
}

fn is_value(expr: &Expr, module: &Module) -> bool {
    match expr {
        Expr::Literal(_) => true,
        Expr::ListConstructor(_) | Expr::StructureConstructor { .. } => {
            parts(expr).into_iter().all(|part| is_value(part, module))
        }
        // an option of a select
        Expr::PropertyAccess { base, .. } => matches!(
            &**base,
            Expr::Property(name) if module.selects.iter().any(|select| select.name == *name)
        ),
        _ => false,
    }
}

/// Reads the provided inputs. They do not depend on each other, so all their
/// errors are reported at once.
fn read_inputs(
    module: &Module,
    statics: &BTreeMap<String, RuntimeValue>,
    provided: &BTreeMap<String, String>,
    origin: Origin,
    structures: &BTreeMap<String, Structure>,
) -> Result<BTreeMap<String, RuntimeValue>> {
    let mut resolved = BTreeMap::new();
    let mut errors = Vec::new();
    for input in &module.inputs {
        let place = format!("input '{}'", input.name);
        let value = match provided.get(&input.name) {
            Some(raw) => check_origin(raw, origin, module)
                .and_then(|()| {
                    parse_input_value(&input.type_expr, raw, module, statics, structures)
                })
                .map_err(|err| err.within(&place))
                .and_then(|value| {
                    input.rules.check(&place, &value, statics)?;
                    Ok(value)
                }),
            None if is_optional_type(&input.type_expr) => Ok(RuntimeValue::None),
            None => Err(MelocDiagnostic::new(
                ErrorCode::InputMissing,
                format!(
                    "it needs a value of type [{}], but none was provided",
                    input.type_expr
                ),
            )
            .within(&place)),
        };
        match value {
            Ok(value) => {
                resolved.insert(input.name.clone(), value);
            }
            Err(err) => errors.push(err),
        }
    }
    for key in provided.keys() {
        if !module.inputs.iter().any(|i| i.name == *key) {
            errors.push(
                MelocDiagnostic::new(ErrorCode::InputUnknown, "the module does not declare it")
                    .within(&format!("input '{key}'")),
            );
        }
    }
    MelocDiagnostic::join(errors)?;
    Ok(resolved)
}

/// Evaluates the formula of a place, which belongs to a property.
fn evaluate_at(
    property: &str,
    place: &str,
    formula: &str,
    ctx: &EvalContext,
) -> Result<RuntimeValue> {
    let recorded = match &ctx.recorder {
        Some(recorder) => recorder.formula(property, place, formula),
        None => Ok(None),
    };
    let value = recorded
        .and_then(|expr| match expr {
            Some(expr) => eval(&expr, ctx),
            None => evaluate_formula(formula, ctx),
        })
        .map_err(|err| err.within(place))?;
    if let Some(recorder) = &ctx.recorder {
        recorder.answer(property, &value);
    }
    Ok(value)
}

/// Calculates every property of a valid module, including the private ones.
fn calculate(
    module: &Module,
    statics: BTreeMap<String, RuntimeValue>,
    provided: &BTreeMap<String, String>,
    origin: Origin,
) -> Result<ExecutionResult> {
    let recorder = match origin {
        Origin::Outside => None,
        Origin::Test(recorder) => recorder,
    };
    let structures = structures_by_name(module);

    let resolved = read_inputs(module, &statics, provided, origin, &structures)?;

    // Each derived property can see inputs, statics and the deriveds that its
    // formula uses, which are evaluated first.
    let mut ctx = EvalContext::with_statics(resolved, statics.clone(), structures)
        .with_selects(&module.selects);
    ctx.recorder = recorder.cloned();
    for derived in deriveds_in_order(module)? {
        let place = format!("derived '{}'", derived.name);
        let value = match &derived.calculation {
            Calculation::Formula(formula) => evaluate_at(&place, &place, formula, &ctx)?,
            Calculation::ResultByOption(table) => {
                let option = match evaluate_formula(&table.property, &ctx) {
                    Ok(RuntimeValue::Option { option, .. }) => option,
                    Ok(_) => "none".to_string(),
                    Err(err) => return Err(err.within(&place)),
                };
                if let Some(recorder) = recorder {
                    recorder.option(&place, &option);
                }
                let (_, formula) = table
                    .results
                    .iter()
                    .find(|(name, _)| *name == option)
                    .expect("validation requires a result for each option");
                evaluate_at(
                    &place,
                    &format!("{place}, result '{option}'"),
                    formula,
                    &ctx,
                )?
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
        Arc::make_mut(&mut ctx.deriveds).insert(derived.name.clone(), value);
    }

    let output = if let Some(output) = &module.output {
        let value = evaluate_at("output", "output", &output.formula, &ctx)?;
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
        inputs: Arc::unwrap_or_clone(ctx.inputs),
        statics,
        deriveds: Arc::unwrap_or_clone(ctx.deriveds),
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
