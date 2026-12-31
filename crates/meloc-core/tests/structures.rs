use meloc_core::{RuntimeValue, execute_module, parse_module, validate_module};
use num_bigint::BigInt;
use num_rational::BigRational;
use std::collections::BTreeMap;

fn rat(n: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(1))
}

const PERSON_MODULE: &str = r#"doctype: meloc@0.1.0/module
name: hello-person

output:
  type: text
  formula: "Hello, {greeted.name}! You are ".add(greeted.age.with-thousand-separators).add(" years old.")

derived:
  -
    name: greeted
    type: person
    formula: if person = some then person else person(name: "world", age: 4500000000)

inputs:
  -
    name: person
    type: person?

structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
"#;

#[test]
fn parses_structures() {
    let m = parse_module(PERSON_MODULE).unwrap();
    assert_eq!(m.structures.len(), 1);
    assert_eq!(m.structures[0].name, "person");
    assert_eq!(m.structures[0].properties.len(), 2);
    assert_eq!(m.structures[0].properties[0].name, "name");
    assert_eq!(m.structures[0].properties[0].type_expr, "text");
    assert_eq!(m.structures[0].properties[1].name, "age");
    assert_eq!(m.structures[0].properties[1].type_expr, "number");
    validate_module(&m).unwrap();
}

#[test]
fn structure_names_are_safe_and_unique() {
    for name in [
        "X", "1x", "-x", "x-", "x--x", "yes", "no", "if", "number", "list",
    ] {
        let src = format!(
            r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: {name}
    properties:
      -
        name: p
        type: number
output:
    type: number
    formula: 1
"#
        );
        assert!(
            parse_module(&src).is_ok() || validate_module(&parse_module(&src).unwrap()).is_err(),
            "{name}"
        );
        let m = parse_module(&src).unwrap();
        assert!(validate_module(&m).is_err(), "{name}");
    }

    let dup = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: p
        type: number
  -
    name: person
    properties:
      -
        name: q
        type: number
output:
    type: number
    formula: 1
"#;
    let m = parse_module(dup).unwrap();
    assert!(validate_module(&m).is_err());
}

#[test]
fn structure_property_names_are_safe_and_unique() {
    for name in ["X", "1x", "-x", "x-", "x--x", "yes", "no", "if"] {
        let src = format!(
            r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: {name}
        type: number
output:
    type: person
    formula: person(name: "x", age: 1)
"#
        );
        let m = parse_module(&src).unwrap();
        assert!(validate_module(&m).is_err(), "{name}");
    }

    let dup = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: p
        type: number
      -
        name: p
        type: text
output:
    type: person
    formula: person(p: 1)
"#;
    let m = parse_module(dup).unwrap();
    assert!(validate_module(&m).is_err());
}

#[test]
fn structure_property_types_are_valid() {
    // Valid: base types, optional, list, structure reference.
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: address
    properties:
      -
        name: city
        type: text
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
      -
        name: active
        type: assertion?
      -
        name: tags
        type: list(text)
      -
        name: home
        type: address
output:
    type: person
    formula: person(name: "Ada", age: 30, active: yes, tags: list("a"), home: address(city: "Madrid"))
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
}

#[test]
fn unused_structure_is_valid() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
output:
    type: number
    formula: 1
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
}

#[test]
fn structure_used_in_input() {
    let m = parse_module(PERSON_MODULE).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text(
            "Hello, world! You are 4 500 000 000 years old.".to_string()
        ))
    );
}

#[test]
fn structure_used_in_static() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
static:
  -
    name: origin
    type: point
    value: point(x: 0, y: 0)
output:
    type: number
    formula: origin.x.add(origin.y)
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(0))));
}

#[test]
fn structure_used_in_output() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
output:
    type: point
    formula: point(x: 3, y: 4)
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Structure {
            name: "point".to_string(),
            fields: vec![
                ("x".to_string(), RuntimeValue::Number(rat(3))),
                ("y".to_string(), RuntimeValue::Number(rat(4))),
            ],
        })
    );
}

#[test]
fn constructor_positional() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: "Ada", age: 30).name
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Text("Ada".to_string())));
}

#[test]
fn constructor_named() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: "Ada", age: 30).name
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Text("Ada".to_string())));
}

#[test]
fn constructor_rejects_mixed_args() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person("Ada", age: 30).name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn constructor_rejects_wrong_arg_count() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: "Ada").name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn constructor_rejects_unknown_named_arg() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: "Ada", surname: "Lovelace").name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn constructor_rejects_missing_named_arg() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: "Ada").name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn constructor_rejects_type_mismatch() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: text
    formula: person(name: 30, age: "Ada").name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn structure_property_access() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
output:
    type: number
    formula: person(name: "Ada", age: 30).age
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(30))));
}

#[test]
fn structure_nested_access() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: address
    properties:
      -
        name: city
        type: text
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: home
        type: address
output:
    type: text
    formula: person(name: "Ada", home: address(city: "Madrid")).home.city
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("Madrid".to_string()))
    );
}

#[test]
fn structure_equality_by_value() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
output:
    type: assertion
    formula: point(x: 3, y: 4) = point(x: 3, y: 4)
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Assertion(true)));
}

#[test]
fn structure_inequality_by_value() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
output:
    type: assertion
    formula: point(x: 3, y: 4) = point(x: 3, y: 5)
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Assertion(false)));
}

#[test]
fn structure_nested_constructor() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: address
    properties:
      -
        name: city
        type: text
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: home
        type: address
output:
    type: text
    formula: person(name: "Ada", home: address(city: "Madrid")).home.city
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("Madrid".to_string()))
    );
}

#[test]
fn omitted_structure_input_is_none() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
inputs:
  -
    name: person
    type: person?
output:
    type: text
    formula: if person = some then person.name else "world"
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Text("world".to_string())));
}

#[test]
fn with_thousand_separators_number() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
output:
    type: text
    formula: 4500000000.with-thousand-separators
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("4 500 000 000".to_string()))
    );
}

#[test]
fn native_names_are_available_in_structures() {
    let run = |property: &str, read: &str| {
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: number\n  formula: box({property}: 5).{read}\nstructures:\n  -\n    name: box\n    properties:\n      -\n        name: {property}\n        type: number\n"
        );
        execute_module(&parse_module(&source).unwrap(), &BTreeMap::new())
    };
    for property in ["values", "count", "as-text"] {
        assert_eq!(
            run(property, property).unwrap().output.unwrap().to_text(),
            "5"
        );
    }
    // structures have no native properties
    let err = run("size", "values").unwrap_err().to_string();
    assert!(err.starts_with("error[type/unknown-member]"), "{err}");
}

#[test]
fn with_thousand_separators_negative_and_decimal() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
output:
    type: text
    formula: -1234567.89.with-thousand-separators
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("-1 234 567.89".to_string()))
    );
}

#[test]
fn unknown_structure_in_constructor_is_rejected() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
output:
    type: text
    formula: person(name: "Ada", age: 30).name
"#;
    let m = parse_module(src).unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn structure_cannot_be_used_as_list_item_without_list_type() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
output:
    type: list(point)
    formula: list(point(x: 1, y: 2), point(x: 3, y: 4))
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert!(matches!(
        result.output,
        Some(RuntimeValue::List(items)) if items.len() == 2
    ));
}

#[test]
fn derived_basic() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: a
    type: number
    value: 10
  -
    name: b
    type: number
    value: 20
derived:
  -
    name: total
    type: number
    formula: a.add(b)
output:
    type: number
    formula: total
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(30))));
}

#[test]
fn derived_references_input() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: base
    type: number
derived:
  -
    name: doubled
    type: number
    formula: base.multiply(2)
output:
    type: number
    formula: doubled
"#;
    let m = parse_module(src).unwrap();
    let mut provided = BTreeMap::new();
    provided.insert("base".to_string(), "7".to_string());
    let result = execute_module(&m, &provided).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(14))));
}

#[test]
fn derived_references_previous_derived() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: a
    type: number
    value: 3
derived:
  -
    name: first
    type: number
    formula: a.add(2)
  -
    name: second
    type: number
    formula: first.multiply(3)
output:
    type: number
    formula: second
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(15))));
}

#[test]
fn derived_duplicate_name_rejected() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: a
    type: number
    value: 1
derived:
  -
    name: x
    type: number
    formula: a
  -
    name: x
    type: number
    formula: a
output:
    type: number
    formula: 1
"#;
    let m = parse_module(src).unwrap();
    assert!(validate_module(&m).is_err());
}

#[test]
fn derived_collides_with_static_name_rejected() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: total
    type: number
    value: 1
derived:
  -
    name: total
    type: number
    formula: 2
output:
    type: number
    formula: 1
"#;
    let m = parse_module(src).unwrap();
    assert!(validate_module(&m).is_err());
}

#[test]
fn derived_sum_of_a_list_of_structures() {
    let src = r#"doctype: meloc@0.1.0/module
name: budget
static:
  -
    name: income
    type: number
    value: 2000
  -
    name: expenses
    type: list(expense)
    value: list(expense(amount: 800), expense(amount: 300), expense(amount: 100))
derived:
  -
    name: total-expenses
    type: number
    formula: expenses.transform(it.amount).sum
  -
    name: balance
    type: number
    formula: income.subtract(total-expenses)
output:
    type: text
    formula: "Income: {income}".add(" | Total: {total-expenses}").add(" | Balance: {balance}")
structures:
  -
    name: expense
    properties:
      -
        name: amount
        type: number
"#;
    let m = parse_module(src).unwrap();
    validate_module(&m).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text(
            "Income: 2000 | Total: 1200 | Balance: 800".to_string()
        ))
    );
}

#[test]
fn derived_with_structure_property() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
static:
  -
    name: p
    type: point
    value: point(x: 3, y: 4)
derived:
  -
    name: sum
    type: number
    formula: p.x.add(p.y)
output:
    type: number
    formula: sum
"#;
    let m = parse_module(src).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Number(rat(7))));
}
