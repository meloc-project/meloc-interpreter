//! Reading Meloc documents from NestedText into the internal model.

use crate::error::{MelocDiagnostic, Result};
use crate::model::{
    Derived, Input, Module, Output, Static, StaticAccess, Structure, StructureProperty,
};
use nested_text::{Top, Value, loads};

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

fn parse_static(pairs: &[(String, Value)]) -> Result<Static> {
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Open;
    let mut value_str = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "static.name")?),
            "type" => type_expr = Some(as_text(value, "static.type")?),
            "access" => {
                let access_str = as_text(value, "static.access")?;
                access = match access_str.as_str() {
                    "open" => StaticAccess::Open,
                    "controlled" => StaticAccess::Controlled,
                    "private" => StaticAccess::Private,
                    other => {
                        return Err(invalid(format!(
                            "invalid static access '{other}': expected 'open', 'controlled' or 'private'"
                        )));
                    }
                };
            }
            "value" => value_str = Some(as_text(value, "static.value")?),
            other => return Err(invalid(format!("unexpected field '{other}' in static"))),
        }
    }

    Ok(Static {
        name: name.ok_or_else(|| invalid("missing required field 'static.name'"))?,
        type_expr: type_expr.ok_or_else(|| invalid("missing required field 'static.type'"))?,
        access,
        value: value_str.ok_or_else(|| invalid("missing required field 'static.value'"))?,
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

fn parse_structure_property(pairs: &[(String, Value)]) -> Result<StructureProperty> {
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Open;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "structure.property.name")?),
            "type" => type_expr = Some(as_text(value, "structure.property.type")?),
            "access" => {
                let access_str = as_text(value, "structure.property.access")?;
                access = match access_str.as_str() {
                    "open" => StaticAccess::Open,
                    "controlled" => StaticAccess::Controlled,
                    "private" => StaticAccess::Private,
                    other => {
                        return Err(invalid(format!(
                            "invalid structure property access '{other}': expected 'open', 'controlled' or 'private'"
                        )));
                    }
                };
            }
            other => {
                return Err(invalid(format!(
                    "unexpected field '{other}' in structure property"
                )));
            }
        }
    }

    Ok(StructureProperty {
        name: name.ok_or_else(|| invalid("missing required field 'structure.property.name'"))?,
        type_expr: type_expr
            .ok_or_else(|| invalid("missing required field 'structure.property.type'"))?,
        access,
    })
}

fn parse_structure(pairs: &[(String, Value)]) -> Result<Structure> {
    let mut name = None;
    let mut properties = Vec::new();

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "structure.name")?),
            "properties" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'structure.properties' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each structure property must be a dictionary"))?;
                    properties.push(parse_structure_property(item_pairs)?);
                }
            }
            other => return Err(invalid(format!("unexpected field '{other}' in structure"))),
        }
    }

    Ok(Structure {
        name: name.ok_or_else(|| invalid("missing required field 'structure.name'"))?,
        properties,
    })
}

fn parse_derived(pairs: &[(String, Value)]) -> Result<Derived> {
    let mut name = None;
    let mut type_expr = None;
    let mut formula = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "derived.name")?),
            "type" => type_expr = Some(as_text(value, "derived.type")?),
            "formula" => formula = Some(as_text(value, "derived.formula")?),
            other => return Err(invalid(format!("unexpected field '{other}' in derived"))),
        }
    }

    Ok(Derived {
        name: name.ok_or_else(|| invalid("missing required field 'derived.name'"))?,
        type_expr: type_expr.ok_or_else(|| invalid("missing required field 'derived.type'"))?,
        formula: formula.ok_or_else(|| invalid("missing required field 'derived.formula'"))?,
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

    let mut statics = Vec::new();
    let mut inputs = Vec::new();
    let mut output = None;
    let mut structures = Vec::new();
    let mut derived = Vec::new();

    for (key, value) in pairs {
        match key.as_str() {
            "doctype" | "name" => {}
            "static" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'static' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each static property must be a dictionary"))?;
                    statics.push(parse_static(item_pairs)?);
                }
            }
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
            "structures" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'structures' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each structure must be a dictionary"))?;
                    structures.push(parse_structure(item_pairs)?);
                }
            }
            "derived" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'derived' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each derived property must be a dictionary"))?;
                    derived.push(parse_derived(item_pairs)?);
                }
            }
            other => {
                return Err(invalid(format!("unexpected field '{other}'")));
            }
        }
    }

    Ok(Module {
        doctype,
        name,
        statics,
        inputs,
        output,
        structures,
        derived,
    })
}
