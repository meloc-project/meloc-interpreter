//! Reading Meloc documents from NestedText into the internal model.

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::model::{
    Calculation, Derived, Input, Module, Output, ResultByOption, Select, Static, StaticAccess,
    Structure, StructureProperty, Test,
};
use crate::rules::Rules;
use crate::validation::{item_place, validate_doctype, validate_safe_name};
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
    let mut errors = Vec::new();
    let mut items = Vec::new();
    for (index, item) in as_items(value, field)?.iter().enumerate() {
        let Some(pairs) = item.as_dict() else {
            errors.push(
                invalid(ErrorCode::FieldWrongShape, "each item must be a dictionary")
                    .within(&item_place(field, index)),
            );
            continue;
        };
        match parse(pairs) {
            Ok(item) => items.push(item),
            Err(err) => {
                let name = pairs
                    .iter()
                    .find(|(key, _)| key == "name")
                    .and_then(|(_, name)| name.as_str())
                    .filter(|name| validate_safe_name(name, kind).is_ok());
                errors.push(err.within(&match name {
                    Some(name) => format!("{kind} '{name}'"),
                    None => item_place(field, index),
                }));
            }
        }
    }
    MelocDiagnostic::join(errors)?;
    Ok(items)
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

/// The fields of an element, which collect all their errors.
struct Fields<'a> {
    pairs: &'a [(String, Value)],
    known: Vec<&'a str>,
    /// With the position of their field, to report them in that order.
    errors: Vec<(usize, MelocDiagnostic)>,
}

impl<'a> Fields<'a> {
    fn new(pairs: &'a [(String, Value)]) -> Self {
        Self {
            pairs,
            known: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn has(&self, key: &str) -> bool {
        self.pairs.iter().any(|(k, _)| k == key)
    }

    /// Reads a field that can be omitted.
    fn optional<T>(
        &mut self,
        key: &'a str,
        read: impl FnOnce(&Value, &str) -> Result<T>,
    ) -> Option<T> {
        self.known.push(key);
        let position = self.pairs.iter().position(|(k, _)| k == key)?;
        read(&self.pairs[position].1, key)
            .map_err(|err| self.errors.push((position, err)))
            .ok()
    }

    fn required<T>(
        &mut self,
        key: &'a str,
        read: impl FnOnce(&Value, &str) -> Result<T>,
    ) -> Option<T> {
        if !self.has(key) {
            self.error(missing(key));
        }
        self.optional(key, read)
    }

    /// Reads the rules, which depend on the type of the element.
    fn rules(&mut self, type_expr: Option<&str>) -> Rules {
        self.optional("rules", |value, key| {
            let rules = parse_texts(value, key)?;
            type_expr.map_or(Ok(Rules::default()), |t| Rules::parse(t, &rules))
        })
        .unwrap_or_default()
    }

    /// Adds an error that does not belong to one of the fields.
    fn error(&mut self, err: MelocDiagnostic) {
        self.errors.push((usize::MAX, err));
    }

    /// Returns the element, which is only `None` when a field has an error.
    fn finish<T>(mut self, element: Option<T>) -> Result<T> {
        for (position, (key, _)) in self.pairs.iter().enumerate() {
            if !self.known.contains(&key.as_str()) {
                self.errors.push((position, unknown(key)));
            }
        }
        self.errors.sort_by_key(|(position, _)| *position);
        MelocDiagnostic::join(self.errors.into_iter().map(|(_, err)| err).collect())?;
        Ok(element.expect("an element without errors has all its required fields"))
    }
}

/// Reads a text that describes an element, such as its intention.
fn parse_description(value: &Value, field: &str) -> Result<String> {
    let text = as_text(value, field)?;
    if text.trim().is_empty() {
        return Err(invalid(
            ErrorCode::FieldEmpty,
            format!("field '{field}' must not be empty"),
        ));
    }
    Ok(text)
}

fn parse_access(value: &Value, field: &str) -> Result<StaticAccess> {
    match as_text(value, field)?.as_str() {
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
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let type_expr = fields.required("type", as_text);
    let rules = fields.rules(type_expr.as_deref());
    let display_name = fields.optional("display-name", parse_description);
    let intention = fields.optional("intention", parse_description);
    fields.optional("default-value", |_, _| -> Result<()> {
        Err(invalid(
            ErrorCode::FieldUnknown,
            "'default-value' does not exist: an omitted optional input is none; \
             use a formula such as 'if input = some then input else ...'",
        ))
    });
    fields.finish(name.zip(type_expr).map(|(name, type_expr)| Input {
        intention,
        name,
        display_name,
        rules,
        type_expr,
    }))
}

fn parse_static(pairs: &[(String, Value)]) -> Result<Static> {
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let type_expr = fields.required("type", as_text);
    let value = fields.required("value", as_text);
    let rules = fields.rules(type_expr.as_deref());
    let access = fields.optional("access", parse_access);
    let display_name = fields.optional("display-name", parse_description);
    let intention = fields.optional("intention", parse_description);
    let required = name.zip(type_expr).zip(value);
    fields.finish(required.map(|((name, type_expr), value)| Static {
        intention,
        name,
        display_name,
        rules,
        type_expr,
        access: access.unwrap_or(StaticAccess::Private),
        value,
    }))
}

fn parse_output(pairs: &[(String, Value)]) -> Result<Output> {
    let mut fields = Fields::new(pairs);
    let type_expr = fields.required("type", as_text);
    let formula = fields.required("formula", as_text);
    let rules = fields.rules(type_expr.as_deref());
    let intention = fields.optional("intention", parse_description);
    let required = type_expr.zip(formula);
    fields.finish(required.map(|(type_expr, formula)| Output {
        intention,
        rules,
        type_expr,
        formula,
    }))
}

fn parse_structure_property(pairs: &[(String, Value)]) -> Result<StructureProperty> {
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let type_expr = fields.required("type", as_text);
    let rules = fields.rules(type_expr.as_deref());
    let display_name = fields.optional("display-name", parse_description);
    let intention = fields.optional("intention", parse_description);
    let required = name.zip(type_expr);
    fields.finish(required.map(|(name, type_expr)| StructureProperty {
        intention,
        name,
        display_name,
        rules,
        type_expr,
    }))
}

fn parse_structure(pairs: &[(String, Value)]) -> Result<Structure> {
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let properties = fields.required("properties", |value, field| {
        parse_items(value, field, "property", parse_structure_property)
    });
    let intention = fields.optional("intention", parse_description);
    let required = name.zip(properties);
    fields.finish(required.map(|(name, properties)| Structure {
        intention,
        name,
        properties,
    }))
}

fn parse_display_names(value: &Value, field: &str) -> Result<Vec<(String, String)>> {
    let names = parse_texts(value, field)?;
    match names.iter().find(|(_, name)| name.trim().is_empty()) {
        Some((option, _)) => Err(invalid(
            ErrorCode::FieldEmpty,
            format!("the display name of '{option}' must not be empty"),
        )),
        None => Ok(names),
    }
}

fn parse_select(pairs: &[(String, Value)]) -> Result<Select> {
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let options = fields.required("options", |value, field| {
        (as_items(value, field)?.iter())
            .map(|item| as_text(item, field))
            .collect::<Result<_>>()
    });
    let display_names = fields.optional("display-names", parse_display_names);
    let intention = fields.optional("intention", parse_description);
    let required = name.zip(options);
    fields.finish(required.map(|(name, options)| Select {
        intention,
        name,
        options,
        display_names,
    }))
}

fn parse_derived(pairs: &[(String, Value)]) -> Result<Derived> {
    let mut fields = Fields::new(pairs);
    let name = fields.required("name", as_text);
    let type_expr = fields.required("type", as_text);
    let formula = fields.optional("formula", as_text);
    let table = fields.optional("result-by-option", parse_result_by_option);
    match (fields.has("formula"), fields.has("result-by-option")) {
        (true, true) => fields.error(invalid(
            ErrorCode::FieldIncompatible,
            "fields 'formula' and 'result-by-option' cannot be used together",
        )),
        (false, false) => fields.error(invalid(
            ErrorCode::FieldMissing,
            "missing required field 'formula' or 'result-by-option'",
        )),
        _ => {}
    }
    let calculation =
        (formula.map(Calculation::Formula)).or(table.map(Calculation::ResultByOption));
    let rules = fields.rules(type_expr.as_deref());
    let access = fields.optional("access", parse_access);
    let display_name = fields.optional("display-name", parse_description);
    let intention = fields.optional("intention", parse_description);
    let required = name.zip(type_expr).zip(calculation);
    fields.finish(required.map(|((name, type_expr), calculation)| Derived {
        intention,
        name,
        display_name,
        rules,
        type_expr,
        access: access.unwrap_or(StaticAccess::Private),
        calculation,
    }))
}

fn parse_result_by_option(value: &Value, field: &str) -> Result<ResultByOption> {
    let mut fields = Fields::new(as_pairs(value, field)?);
    let property = fields.required("property", as_text);
    let results = fields.required("results", parse_texts);
    let required = property.zip(results);
    fields.finish(required.map(|(property, results)| ResultByOption { property, results }))
}

fn parse_test(pairs: &[(String, Value)]) -> Result<Test> {
    let mut fields = Fields::new(pairs);
    let intention = fields.optional("intention", parse_description);
    let inputs = fields.optional("inputs", parse_texts);
    let expected_derived = fields.optional("expected-derived", parse_texts);
    let expected_output = fields.optional("expected-output", as_text);
    if !fields.has("expected-derived") && !fields.has("expected-output") {
        fields.error(invalid(
            ErrorCode::FieldMissing,
            "a test needs 'expected-output', 'expected-derived', or both",
        ));
    }
    fields.finish(Some(Test {
        intention,
        inputs: inputs.unwrap_or_default(),
        expected_derived: expected_derived.unwrap_or_default(),
        expected_output,
    }))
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
    let mut fields = Fields::new(pairs);
    let doctype = fields.required("doctype", as_text);
    let name = fields.required("name", as_text);
    let display_name = fields.optional("display-name", parse_description);
    let intention = fields.optional("intention", parse_description);
    let version = fields.optional("version", as_text);
    let statics = fields.optional("static", |value, field| {
        parse_items(value, field, "static", parse_static)
    });
    let inputs = fields.optional("inputs", |value, field| {
        parse_items(value, field, "input", parse_input)
    });
    let output = fields.optional("output", |value, field| {
        parse_output(as_pairs(value, field)?).map_err(|err| err.within("output"))
    });
    let selects = fields.optional("selects", |value, field| {
        parse_items(value, field, "select", parse_select)
    });
    let structures = fields.optional("structures", |value, field| {
        parse_items(value, field, "structure", parse_structure)
    });
    let derived = fields.optional("derived", |value, field| {
        parse_items(value, field, "derived", parse_derived)
    });
    let tests = fields.optional("tests", |value, field| {
        parse_items(value, field, "test", parse_test)
    });

    let supported = doctype.as_deref().map_or(Ok(()), validate_doctype);
    let module = fields.finish(doctype.zip(name).map(|(doctype, name)| Module {
        doctype,
        name,
        display_name,
        intention,
        version,
        statics: statics.unwrap_or_default(),
        inputs: inputs.unwrap_or_default(),
        output,
        selects: selects.unwrap_or_default(),
        structures: structures.unwrap_or_default(),
        derived: derived.unwrap_or_default(),
        tests: tests.unwrap_or_default(),
    }));
    // the fields may be correct in the version that the module follows
    module.or_else(|err| supported.and(Err(err)))
}
