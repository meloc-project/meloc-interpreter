//! Reading Meloc documents from NestedText into the internal model.

use crate::error::{MelocDiagnostic, Result};
use crate::model::{
    Derived, Input, Module, Output, Select, Static, StaticAccess, Structure, StructureProperty,
};
use crate::rules::Rules;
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

fn parse_access(value: &Value, context: &str) -> Result<StaticAccess> {
    match as_text(value, &format!("{context}.access"))?.as_str() {
        "open" => Ok(StaticAccess::Open),
        "private" => Ok(StaticAccess::Private),
        other => Err(invalid(format!(
            "invalid {context} access '{other}': expected 'open' or 'private'"
        ))),
    }
}

/// Reads the fields of a `rules` block without interpreting them.
fn parse_rule_fields(value: &Value, field: &str) -> Result<Vec<(String, String)>> {
    value
        .as_dict()
        .filter(|pairs| !pairs.is_empty())
        .ok_or_else(|| invalid(format!("field '{field}' must be a non-empty dictionary")))?
        .iter()
        .map(|(name, value)| Ok((name.clone(), as_text(value, &format!("{field}.{name}"))?)))
        .collect()
}

fn parse_input(pairs: &[(String, Value)]) -> Result<Input> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "input.name")?),
            "type" => type_expr = Some(as_text(value, "input.type")?),
            "rules" => rules = parse_rule_fields(value, "input.rules")?,
            "default-value" => {
                return Err(invalid(
                    "'default-value' does not exist: an omitted optional input is none; \
                     use a formula such as 'if input = some then input else ...'",
                ));
            }
            other => return Err(invalid(format!("unexpected field '{other}' in input"))),
        }
    }

    let name = name.ok_or_else(|| invalid("missing required field 'input.name'"))?;
    let type_expr = type_expr.ok_or_else(|| invalid("missing required field 'input.type'"))?;
    let place = format!("input '{name}'");
    Ok(Input {
        name,
        rules: Rules::parse(&place, &type_expr, &rules)?,
        type_expr,
    })
}

fn parse_static(pairs: &[(String, Value)]) -> Result<Static> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Open;
    let mut value_str = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "static.name")?),
            "type" => type_expr = Some(as_text(value, "static.type")?),
            "rules" => rules = parse_rule_fields(value, "static.rules")?,
            "access" => access = parse_access(value, "static")?,
            "value" => value_str = Some(as_text(value, "static.value")?),
            other => return Err(invalid(format!("unexpected field '{other}' in static"))),
        }
    }

    let name = name.ok_or_else(|| invalid("missing required field 'static.name'"))?;
    let type_expr = type_expr.ok_or_else(|| invalid("missing required field 'static.type'"))?;
    let place = format!("static '{name}'");
    Ok(Static {
        name,
        rules: Rules::parse(&place, &type_expr, &rules)?,
        type_expr,
        access,
        value: value_str.ok_or_else(|| invalid("missing required field 'static.value'"))?,
    })
}

fn parse_output(pairs: &[(String, Value)]) -> Result<Output> {
    let mut rules = Vec::new();
    let mut type_expr = None;
    let mut formula = None;

    for (key, value) in pairs {
        match key.as_str() {
            "type" => type_expr = Some(as_text(value, "output.type")?),
            "rules" => rules = parse_rule_fields(value, "output.rules")?,
            "formula" => formula = Some(as_text(value, "output.formula")?),
            other => return Err(invalid(format!("unexpected field '{other}' in output"))),
        }
    }

    let type_expr = type_expr.ok_or_else(|| invalid("missing required field 'output.type'"))?;
    Ok(Output {
        rules: Rules::parse("output", &type_expr, &rules)?,
        type_expr,
        formula: formula.ok_or_else(|| invalid("missing required field 'output.formula'"))?,
    })
}

fn parse_structure_property(pairs: &[(String, Value)]) -> Result<StructureProperty> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Open;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "structure.property.name")?),
            "type" => type_expr = Some(as_text(value, "structure.property.type")?),
            "rules" => rules = parse_rule_fields(value, "structure.property.rules")?,
            "access" => access = parse_access(value, "structure.property")?,
            other => {
                return Err(invalid(format!(
                    "unexpected field '{other}' in structure property"
                )));
            }
        }
    }

    let name = name.ok_or_else(|| invalid("missing required field 'structure.property.name'"))?;
    let type_expr =
        type_expr.ok_or_else(|| invalid("missing required field 'structure.property.type'"))?;
    let place = format!("structure property '{name}'");
    Ok(StructureProperty {
        name,
        rules: Rules::parse(&place, &type_expr, &rules)?,
        type_expr,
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

fn parse_select(pairs: &[(String, Value)]) -> Result<Select> {
    let mut name = None;
    let mut options = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "select.name")?),
            "options" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'select.options' must be a list"))?;
                options = Some(
                    items
                        .iter()
                        .map(|item| as_text(item, "select.options"))
                        .collect::<Result<_>>()?,
                );
            }
            other => return Err(invalid(format!("unexpected field '{other}' in select"))),
        }
    }

    Ok(Select {
        name: name.ok_or_else(|| invalid("missing required field 'select.name'"))?,
        options: options.ok_or_else(|| invalid("missing required field 'select.options'"))?,
    })
}

fn parse_derived(pairs: &[(String, Value)]) -> Result<Derived> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Open;
    let mut formula = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "derived.name")?),
            "type" => type_expr = Some(as_text(value, "derived.type")?),
            "rules" => rules = parse_rule_fields(value, "derived.rules")?,
            "access" => access = parse_access(value, "derived")?,
            "formula" => formula = Some(as_text(value, "derived.formula")?),
            other => return Err(invalid(format!("unexpected field '{other}' in derived"))),
        }
    }

    let name = name.ok_or_else(|| invalid("missing required field 'derived.name'"))?;
    let type_expr = type_expr.ok_or_else(|| invalid("missing required field 'derived.type'"))?;
    let place = format!("derived '{name}'");
    Ok(Derived {
        name,
        rules: Rules::parse(&place, &type_expr, &rules)?,
        type_expr,
        access,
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

    let mut display_name = None;
    let mut version = None;
    let mut statics = Vec::new();
    let mut inputs = Vec::new();
    let mut output = None;
    let mut selects = Vec::new();
    let mut structures = Vec::new();
    let mut derived = Vec::new();

    for (key, value) in pairs {
        match key.as_str() {
            "doctype" | "name" => {}
            "display-name" => display_name = Some(as_text(value, "display-name")?),
            "version" => version = Some(as_text(value, "version")?),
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
            "selects" => {
                let items = value
                    .as_list()
                    .ok_or_else(|| invalid("field 'selects' must be a list"))?;
                for item in items {
                    let item_pairs = item
                        .as_dict()
                        .ok_or_else(|| invalid("each select must be a dictionary"))?;
                    selects.push(parse_select(item_pairs)?);
                }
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
        display_name,
        version,
        statics,
        inputs,
        output,
        selects,
        structures,
        derived,
    })
}
