//! Reading Meloc documents from NestedText into the internal model.

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::model::{
    Calculation, Derived, Input, Module, Output, ResultByOption, Select, Static, StaticAccess,
    Structure, StructureProperty, Test,
};
use crate::rules::Rules;
use crate::validation::{item_place, validate_safe_name};
use nested_text::{Top, Value, loads};

fn invalid(code: ErrorCode, message: impl Into<String>) -> MelocDiagnostic {
    MelocDiagnostic::new(code, message)
}

fn as_text(value: &Value, field: &str) -> Result<String> {
    let text = value.as_str().ok_or_else(|| {
        invalid(
            ErrorCode::FieldWrongShape,
            format!("field '{field}' must be a text value"),
        )
    })?;
    if text.is_empty() {
        return Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        ));
    }
    Ok(text.to_owned())
}

fn as_items<'a>(value: &'a Value, field: &str) -> Result<&'a [Value]> {
    match value.as_list() {
        Some([]) => Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        )),
        Some(items) => Ok(items),
        // a field without a value is read as an empty text
        None if value.as_str() == Some("") => Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        )),
        None => Err(invalid(
            ErrorCode::FieldWrongShape,
            format!("field '{field}' must be a list"),
        )),
    }
}

fn as_pairs<'a>(value: &'a Value, field: &str) -> Result<&'a [(String, Value)]> {
    match value.as_dict() {
        Some([]) => Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        )),
        Some(pairs) => Ok(pairs),
        None if value.as_str() == Some("") => Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        )),
        None => Err(invalid(
            ErrorCode::FieldWrongShape,
            format!("field '{field}' must be a dictionary"),
        )),
    }
}

/// Reads a list of dictionaries, saying which one has an error: by its name, or
/// by its position when it has no valid one.
fn parse_items<T>(
    value: &Value,
    field: &str,
    kind: &str,
    parse: impl Fn(&[(String, Value)]) -> Result<T>,
) -> Result<Vec<T>> {
    as_items(value, field)?
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let Some(pairs) = item.as_dict() else {
                return Err(
                    invalid(ErrorCode::FieldWrongShape, "each item must be a dictionary")
                        .within(&item_place(field, index)),
                );
            };
            parse(pairs).map_err(|err| {
                let name = pairs
                    .iter()
                    .find(|(key, _)| key == "name")
                    .and_then(|(_, name)| name.as_str())
                    .filter(|name| validate_safe_name(name, kind).is_ok());
                err.within(&match name {
                    Some(name) => format!("{kind} '{name}'"),
                    None => item_place(field, index),
                })
            })
        })
        .collect()
}

fn missing(field: &str) -> MelocDiagnostic {
    invalid(
        ErrorCode::FieldMissing,
        format!("missing required field '{field}'"),
    )
}

fn unknown(field: &str) -> MelocDiagnostic {
    invalid(
        ErrorCode::FieldUnknown,
        format!("unexpected field '{field}'"),
    )
}

fn required_text(pairs: &[(String, Value)], key: &str) -> Result<String> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| missing(key))
        .and_then(|v| as_text(v, key))
}

/// Reads an optional text that describes an element, such as its intention.
fn parse_description(value: &Value, field: &str) -> Result<Option<String>> {
    let text = as_text(value, field)?;
    if text.trim().is_empty() {
        return Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        ));
    }
    Ok(Some(text))
}

fn parse_access(value: &Value) -> Result<StaticAccess> {
    match as_text(value, "access")?.as_str() {
        "open" => Ok(StaticAccess::Open),
        "private" => Err(invalid(
            ErrorCode::FieldInvalidOption,
            "a property is already private unless it declares 'access: open'; remove the field",
        )),
        other => Err(invalid(
            ErrorCode::FieldInvalidOption,
            format!("invalid access '{other}': expected 'open'"),
        )),
    }
}

/// Reads a dictionary of texts without interpreting them.
fn parse_texts(value: &Value, field: &str) -> Result<Vec<(String, String)>> {
    as_pairs(value, field)?
        .iter()
        .map(|(name, value)| Ok((name.clone(), as_text(value, name)?)))
        .collect()
}

fn parse_input(pairs: &[(String, Value)]) -> Result<Input> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut display_name = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "type" => type_expr = Some(as_text(value, "type")?),
            "rules" => rules = parse_texts(value, "rules")?,
            "default-value" => {
                return Err(invalid(
                    ErrorCode::FieldUnknown,
                    "'default-value' does not exist: an omitted optional input is none; \
                     use a formula such as 'if input = some then input else ...'",
                ));
            }
            "display-name" => display_name = parse_description(value, "display-name")?,
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    let name = name.ok_or_else(|| missing("name"))?;
    let type_expr = type_expr.ok_or_else(|| missing("type"))?;
    Ok(Input {
        intention,
        name,
        display_name,
        rules: Rules::parse(&type_expr, &rules)?,
        type_expr,
    })
}

fn parse_static(pairs: &[(String, Value)]) -> Result<Static> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Private;
    let mut value_str = None;
    let mut display_name = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "type" => type_expr = Some(as_text(value, "type")?),
            "rules" => rules = parse_texts(value, "rules")?,
            "access" => access = parse_access(value)?,
            "value" => value_str = Some(as_text(value, "value")?),
            "display-name" => display_name = parse_description(value, "display-name")?,
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    let name = name.ok_or_else(|| missing("name"))?;
    let type_expr = type_expr.ok_or_else(|| missing("type"))?;
    Ok(Static {
        intention,
        name,
        display_name,
        rules: Rules::parse(&type_expr, &rules)?,
        type_expr,
        access,
        value: value_str.ok_or_else(|| missing("value"))?,
    })
}

fn parse_output(pairs: &[(String, Value)]) -> Result<Output> {
    let mut rules = Vec::new();
    let mut type_expr = None;
    let mut formula = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "type" => type_expr = Some(as_text(value, "type")?),
            "rules" => rules = parse_texts(value, "rules")?,
            "formula" => formula = Some(as_text(value, "formula")?),
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    let type_expr = type_expr.ok_or_else(|| missing("type"))?;
    Ok(Output {
        intention,
        rules: Rules::parse(&type_expr, &rules)?,
        type_expr,
        formula: formula.ok_or_else(|| missing("formula"))?,
    })
}

fn parse_structure_property(pairs: &[(String, Value)]) -> Result<StructureProperty> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut display_name = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "type" => type_expr = Some(as_text(value, "type")?),
            "rules" => rules = parse_texts(value, "rules")?,
            "display-name" => display_name = parse_description(value, "display-name")?,
            "intention" => intention = parse_description(value, "intention")?,
            other => {
                return Err(unknown(other));
            }
        }
    }

    let name = name.ok_or_else(|| missing("name"))?;
    let type_expr = type_expr.ok_or_else(|| missing("type"))?;
    Ok(StructureProperty {
        intention,
        name,
        display_name,
        rules: Rules::parse(&type_expr, &rules)?,
        type_expr,
    })
}

fn parse_structure(pairs: &[(String, Value)]) -> Result<Structure> {
    let mut name = None;
    let mut properties = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "properties" => {
                properties = Some(parse_items(
                    value,
                    "properties",
                    "property",
                    parse_structure_property,
                )?);
            }
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    Ok(Structure {
        intention,
        name: name.ok_or_else(|| missing("name"))?,
        properties: properties.ok_or_else(|| missing("properties"))?,
    })
}

fn parse_select(pairs: &[(String, Value)]) -> Result<Select> {
    let mut name = None;
    let mut options = None;
    let mut display_names = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "options" => {
                let items = as_items(value, "options")?;
                options = Some(
                    items
                        .iter()
                        .map(|item| as_text(item, "options"))
                        .collect::<Result<_>>()?,
                );
            }
            "display-names" => {
                let names = parse_texts(value, "display-names")?;
                for (option, name) in &names {
                    if name.trim().is_empty() {
                        return Err(invalid(
                            ErrorCode::FieldEmpty,
                            format!("the display name of '{option}' must not be empty"),
                        ));
                    }
                }
                display_names = Some(names);
            }
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    Ok(Select {
        intention,
        name: name.ok_or_else(|| missing("name"))?,
        options: options.ok_or_else(|| missing("options"))?,
        display_names,
    })
}

fn parse_derived(pairs: &[(String, Value)]) -> Result<Derived> {
    let mut rules = Vec::new();
    let mut name = None;
    let mut type_expr = None;
    let mut access = StaticAccess::Private;
    let mut formula = None;
    let mut table = None;
    let mut display_name = None;
    let mut intention = None;

    for (key, value) in pairs {
        match key.as_str() {
            "name" => name = Some(as_text(value, "name")?),
            "type" => type_expr = Some(as_text(value, "type")?),
            "rules" => rules = parse_texts(value, "rules")?,
            "access" => access = parse_access(value)?,
            "formula" => formula = Some(as_text(value, "formula")?),
            "result-by-option" => {
                let pairs = as_pairs(value, "result-by-option")?;
                table = Some(parse_result_by_option(pairs)?);
            }
            "display-name" => display_name = parse_description(value, "display-name")?,
            "intention" => intention = parse_description(value, "intention")?,
            other => return Err(unknown(other)),
        }
    }

    let name = name.ok_or_else(|| missing("name"))?;
    let type_expr = type_expr.ok_or_else(|| missing("type"))?;
    let calculation = match (formula, table) {
        (Some(formula), None) => Calculation::Formula(formula),
        (None, Some(table)) => Calculation::ResultByOption(table),
        (Some(_), Some(_)) => {
            return Err(invalid(
                ErrorCode::FieldIncompatible,
                "fields 'formula' and 'result-by-option' cannot be used together",
            ));
        }
        (None, None) => {
            return Err(invalid(
                ErrorCode::FieldMissing,
                "missing required field 'formula' or 'result-by-option'",
            ));
        }
    };
    Ok(Derived {
        intention,
        name,
        display_name,
        rules: Rules::parse(&type_expr, &rules)?,
        type_expr,
        access,
        calculation,
    })
}

fn parse_result_by_option(pairs: &[(String, Value)]) -> Result<ResultByOption> {
    let mut property = None;
    let mut results = None;

    for (key, value) in pairs {
        match key.as_str() {
            "property" => property = Some(as_text(value, "property")?),
            "results" => results = Some(parse_texts(value, "results")?),
            other => return Err(unknown(other)),
        }
    }

    Ok(ResultByOption {
        property: property.ok_or_else(|| missing("property"))?,
        results: results.ok_or_else(|| missing("results"))?,
    })
}

fn parse_test(pairs: &[(String, Value)]) -> Result<Test> {
    let mut intention = None;
    let mut inputs = Vec::new();
    let mut expected_derived = Vec::new();
    let mut expected_output = None;

    for (key, value) in pairs {
        match key.as_str() {
            "intention" => intention = parse_description(value, "intention")?,
            "inputs" => inputs = parse_texts(value, "inputs")?,
            "expected-derived" => expected_derived = parse_texts(value, "expected-derived")?,
            "expected-output" => expected_output = Some(as_text(value, "expected-output")?),
            other => return Err(unknown(other)),
        }
    }

    if expected_derived.is_empty() && expected_output.is_none() {
        return Err(invalid(
            ErrorCode::FieldMissing,
            "a test needs 'expected-output', 'expected-derived', or both",
        ));
    }
    Ok(Test {
        intention,
        inputs,
        expected_derived,
        expected_output,
    })
}

/// Reads a module from the bytes of its document.
pub fn parse_module_bytes(source: &[u8]) -> Result<Module> {
    let source = std::str::from_utf8(source).map_err(|_| {
        invalid(
            ErrorCode::FormatInvalidEncoding,
            "the document is not encoded in UTF-8",
        )
        .in_module()
    })?;
    parse_module(source)
}

pub fn parse_module(source: &str) -> Result<Module> {
    read_module(source).map_err(MelocDiagnostic::in_module)
}

fn read_module(source: &str) -> Result<Module> {
    let top = loads(source, Top::Dict).map_err(MelocDiagnostic::from)?;
    let value = top.ok_or_else(|| {
        invalid(
            ErrorCode::FormatNotADictionary,
            "the document must be a dictionary",
        )
    })?;
    let pairs = value.as_dict().ok_or_else(|| {
        invalid(
            ErrorCode::FormatNotADictionary,
            "the document must be a dictionary",
        )
    })?;

    if pairs.first().map(|(k, _)| k.as_str()) != Some("doctype") {
        return Err(invalid(
            ErrorCode::FieldDoctypeNotFirst,
            "field 'doctype' must be the first field",
        ));
    }
    let doctype = required_text(pairs, "doctype")?;
    let name = required_text(pairs, "name")?;

    let mut display_name = None;
    let mut intention = None;
    let mut version = None;
    let mut statics = Vec::new();
    let mut inputs = Vec::new();
    let mut output = None;
    let mut selects = Vec::new();
    let mut structures = Vec::new();
    let mut derived = Vec::new();
    let mut tests = Vec::new();

    for (key, value) in pairs {
        match key.as_str() {
            "doctype" | "name" => {}
            "display-name" => display_name = parse_description(value, "display-name")?,
            "intention" => intention = parse_description(value, "intention")?,
            "version" => version = Some(as_text(value, "version")?),
            "static" => statics = parse_items(value, "static", "static", parse_static)?,
            "inputs" => inputs = parse_items(value, "inputs", "input", parse_input)?,
            "output" => {
                let pairs = as_pairs(value, "output")?;
                output = Some(parse_output(pairs).map_err(|err| err.within("output"))?);
            }
            "selects" => selects = parse_items(value, "selects", "select", parse_select)?,
            "structures" => {
                structures = parse_items(value, "structures", "structure", parse_structure)?
            }
            "derived" => derived = parse_items(value, "derived", "derived", parse_derived)?,
            "tests" => tests = parse_items(value, "tests", "test", parse_test)?,
            other => {
                return Err(unknown(other));
            }
        }
    }

    Ok(Module {
        doctype,
        name,
        display_name,
        intention,
        version,
        statics,
        inputs,
        output,
        selects,
        structures,
        derived,
        tests,
    })
}
