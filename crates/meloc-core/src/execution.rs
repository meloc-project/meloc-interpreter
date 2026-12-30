//! Execution of Meloc modules (MVP scope).

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::formula::types::{Type, TypeEnv, formula_type};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::{Module, StaticAccess, Structure};
use crate::validation::{deriveds_in_order, validate_module_with_statics};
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

    let structures: BTreeMap<String, Structure> = module
        .structures
        .iter()
        .cloned()
        .map(|s| (s.name.clone(), s))
        .collect();

    let mut resolved: BTreeMap<String, RuntimeValue> = BTreeMap::new();

    for input in &module.inputs {
        if let Some(raw) = provided.get(&input.name) {
            let value = parse_input_value(&input.type_expr, raw, module, &statics, &structures)
                .map_err(|err| err.within(&format!("input '{}'", input.name)))?;
            input
                .rules
                .check(&format!("input '{}'", input.name), &value)?;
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
        let value = evaluate_formula(&derived.formula, &ctx)
            .map_err(|err| err.within(&format!("derived '{}'", derived.name)))?;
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
            .check(&format!("derived '{}'", derived.name), &value)?;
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
        output.rules.check("output", &value)?;
        Some(value)
    } else {
        None
    };

    let mut statics = statics;
    for property in &module.statics {
        if property.access == StaticAccess::Private {
            statics.remove(&property.name);
        }
    }
    for property in &module.derived {
        if property.access == StaticAccess::Private {
            deriveds.remove(&property.name);
        }
    }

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
    let mut env = TypeEnv::new(structures, &module.selects);
    for property in &module.statics {
        env.declare(&property.name, &property.type_expr);
    }
    let actual = formula_type(raw, &env).map_err(invalid)?;
    if !Type::parse(type_expr).accepts(&actual) {
        return Err(MelocDiagnostic::new(
            ErrorCode::InputTypeMismatch,
            format!("value '{raw}' is type [{actual}], but '{type_expr}' was expected"),
        ));
    }
    let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone(), structures.clone())
        .with_selects(&module.selects);
    evaluate_formula(raw, &ctx).map_err(invalid)
}
