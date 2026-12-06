//! Reading Meloc documents from NestedText into the internal model.

use crate::error::{MelocDiagnostic, Result};
use crate::model::{Input, Module, Output};
use nested_text::{loads, Top, Value};

fn invalid(message: impl Into<String>) -> MelocDiagnostic {
    MelocDiagnostic::invalid_module(message.into())
}

fn as_text(value: &Value, field: &str) -> Result<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("field '{field}' must be a text value")))
}

fn required_text(pairs: &[(String, Value)], key: &str) -> Result<String> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| invalid(format!("missing required field '{key}'")))
        .and_then(|v| as_text(v, key))
}

fn parse_input(pairs: &[(String, Value)]) -> Result<Input> {
    let mut name = None;
    let mut type_expr = None;
    let mut default_value = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "input.name")?),
            "type" => type_expr = Some(as_text(value, "input.type")?),
            "default-value" => default_value = Some(as_text(value, "input.default-value")?),
            other => return Err(invalid(format!("unexpected field '{other}' in input"))),
        }
    }

    Ok(Input {
        name: name.ok_or_else(|| invalid("missing required field 'input.name'"))?,
        type_expr: type_expr.ok_or_else(|| invalid("missing required field 'input.type'"))?,
        default_value,
    })
}

fn parse_output(pairs: &[(String, Value)]) -> Result<Output> {
    let mut type_expr = None;
    let mut formula = None;

    for (key, value) in pairs {
        match key.as_str() {
            "type" => type_expr = Some(as_text(value, "output.type")?),
            "formula" => formula = Some(as_text(value, "output.formula")?),
            other => return Err(invalid(format!("unexpected field '{other}' in output"))),
        }
    }

    Ok(Output {
        type_expr: type_expr.ok_or_else(|| invalid("missing required field 'output.type'"))?,
        formula: formula.ok_or_else(|| invalid("missing required field 'output.formula'"))?,
    })
}

pub fn parse_module(source: &str) -> Result<Module> {
    let top = loads(source, Top::Dict).map_err(MelocDiagnostic::from)?;
    let value = top.ok_or_else(|| invalid("expected a top-level dictionary"))?;
    let pairs = value
        .as_dict()
        .ok_or_else(|| invalid("expected a top-level dictionary"))?;

    if pairs.first().map(|(k, _)| k.as_str()) != Some("doctype") {
        return Err(MelocDiagnostic::invalid_module(
            "field 'doctype' must be the first field",
        ));
    }
    let doctype = required_text(pairs, "doctype")?;
    let name = required_text(pairs, "name")?;

    let mut inputs = Vec::new();
    let mut output = None;

    for (key, value) in pairs {
        match key.as_str() {
            "doctype" | "name" => {}
            "inputs" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'inputs' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each input must be a dictionary"))?;
                    inputs.push(parse_input(item_pairs)?);
                }
            }
            "output" => {
                let out_pairs = value
                    .as_dict()
                    .ok_or_else(|| invalid("field 'output' must be a dictionary"))?;
                output = Some(parse_output(out_pairs)?);
            }
            other => {
                return Err(invalid(format!("unexpected field '{other}'")));
            }
        }
    }

    Ok(Module {
        doctype,
        name,
        inputs,
        output,
    })
}

pub fn load_module(path: &std::path::Path) -> Result<Module> {
    let source = std::fs::read_to_string(path)?;
    parse_module(&source)
}