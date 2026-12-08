//! Execution of Meloc modules (MVP scope).

use crate::error::{MelocDiagnostic, Result};
use crate::formula::{EvalContext, evaluate_formula};
use crate::model::Module;
use crate::validation::{resolve_statics, validate_module};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct ExecutionResult {
    pub output: Option<RuntimeValue>,
    pub inputs: BTreeMap<String, RuntimeValue>,
    pub statics: BTreeMap<String, RuntimeValue>,
}

pub fn execute_module(
    module: &Module,
    provided: &BTreeMap<String, String>,
) -> Result<ExecutionResult> {
    validate_module(module)?;
    let statics = resolve_statics(module)?;

    let mut resolved: BTreeMap<String, RuntimeValue> = BTreeMap::new();

    for input in &module.inputs {
        if let Some(raw) = provided.get(&input.name) {
            let value = parse_input_value(&input.type_expr, raw, &statics)?;
            resolved.insert(input.name.clone(), value);
        } else if let Some(default_formula) = &input.default_value {
            let ctx = EvalContext::with_statics(resolved.clone(), statics.clone());
            let value = evaluate_formula(default_formula, &ctx)?;
            resolved.insert(input.name.clone(), value);
        } else if is_optional_type(&input.type_expr) {
            resolved.insert(input.name.clone(), RuntimeValue::None);
        } else {
            return Err(MelocDiagnostic::missing_input(input.name.clone()));
        }
    }

    // reject unknown provided inputs
    for key in provided.keys() {
        if !module.inputs.iter().any(|i| i.name == *key) {
            return Err(MelocDiagnostic::unknown_input(key.clone()));
        }
    }

    let output = if let Some(output) = &module.output {
        let ctx = EvalContext::with_statics(resolved.clone(), statics.clone());
        let value = evaluate_formula(&output.formula, &ctx)?;
        if !crate::validation::value_matches_type(&value, &output.type_expr) {
            if let Some(detail) = crate::validation::list_item_mismatch(&value, &output.type_expr) {
                return Err(MelocDiagnostic::type_mismatch(detail));
            }
            return Err(MelocDiagnostic::type_mismatch(format!(
                "output formula produces type [{}], but output.type '{}' was expected",
                crate::validation::runtime_type_name(&value),
                output.type_expr
            )));
        }
        Some(value)
    } else {
        None
    };

    Ok(ExecutionResult {
        output,
        inputs: resolved,
        statics,
    })
}

fn is_optional_type(type_expr: &str) -> bool {
    type_expr.trim().ends_with('?')
}

fn parse_input_value(
    type_expr: &str,
    raw: &str,
    statics: &BTreeMap<String, RuntimeValue>,
) -> Result<RuntimeValue> {
    let ctx = EvalContext::with_statics(BTreeMap::new(), statics.clone());
    let value = evaluate_formula(raw, &ctx).map_err(|_| {
        MelocDiagnostic::invalid_input(format!("invalid value for type '{type_expr}': '{raw}'"))
    })?;
    if !crate::validation::value_matches_type(&value, type_expr) {
        return Err(MelocDiagnostic::type_mismatch(format!(
            "value '{raw}' is type [{}], but '{type_expr}' was expected",
            crate::validation::runtime_type_name(&value)
        )));
    }
    Ok(value)
}
