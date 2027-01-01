//! Derived properties with one result per option of a select (spec §4.8).

use meloc_core::{execute_module, parse_module};
use std::collections::BTreeMap;

/// Executes a derived property `a` declared with the given fields.
fn run(kind_type: &str, fields: &str, inputs: &[(&str, &str)]) -> Result<String, String> {
    let source = format!(
        r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: customer
    options:
      - regular
      - member
structures:
  -
    name: order
    properties:
      -
        name: kind
        type: customer
inputs:
  -
    name: kind
    type: {kind_type}
  -
    name: amount
    type: number
static:
  -
    name: order-one
    access: open
    type: order
    value: order(kind: customer.member)
derived:
  -
    name: a
    access: open
{fields}
  -
    name: later
    access: open
    type: number
    formula: amount.add(1)
  -
    name: other
    access: open
    type: customer
    formula: if amount > 100 then customer.member else customer.regular
output:
  type: text
  formula: if kind = some then "done" else "none"
"#
    );
    let inputs: BTreeMap<String, String> = [("amount", "200")]
        .iter()
        .chain(inputs)
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let module = parse_module(&source).map_err(|err| err.to_string())?;
    let result = execute_module(&module, &inputs).map_err(|err| err.to_string())?;
    Ok(result.deriveds["a"].to_text())
}

fn table(type_expr: &str, property: &str, results: &[&str]) -> String {
    let results: Vec<String> = results.iter().map(|r| format!("        {r}")).collect();
    format!(
        "    type: {type_expr}\n    result-by-option:\n      property: {property}\n      results:\n{}",
        results.join("\n")
    )
}

#[test]
fn the_result_of_the_current_option_is_used() {
    let member = ("kind", "customer.member");
    for (type_expr, property, results, expected) in [
        ("number", "kind", ["regular: 0", "member: 0.05"], "0.05"),
        ("number", "kind", ["member: 0.05", "regular: 0"], "0.05"),
        // results are formulas and only the chosen one is calculated
        (
            "number",
            "kind",
            ["regular: 1.divide(0)", "member: later.multiply(2)"],
            "402",
        ),
        ("text?", "kind", ["regular: \"r\"", "member: none"], "none"),
        // any property that holds an option, declared before or after
        ("number", "other", ["regular: 1", "member: 2"], "2"),
    ] {
        let fields = table(type_expr, property, &results);
        assert_eq!(
            run("customer", &fields, &[member]).unwrap(),
            expected,
            "{results:?}"
        );
    }
}

#[test]
fn optional_properties_need_a_result_for_none() {
    let fields = table("number", "kind", &["none: 7", "regular: 0", "member: 5"]);
    assert_eq!(run("customer?", &fields, &[]).unwrap(), "7");
    let member = [("kind", "customer.member")];
    assert_eq!(run("customer?", &fields, &member).unwrap(), "5");
}

#[test]
fn incorrect_tables_are_rejected_during_validation() {
    let both = ["regular: 0", "member: 1"];
    for (kind_type, fields, expected) in [
        (
            "customer",
            table("number", "kind", &["regular: 0"]),
            "error[type/missing-option]: derived 'a': 'results' needs one for each value of 'kind'; missing: member",
        ),
        (
            "customer?",
            table("number", "kind", &both),
            "error[type/missing-option]: derived 'a': 'results' needs one for each value of 'kind'; missing: none",
        ),
        (
            "customer",
            table("number", "kind", &["regular: 0", "member: 1", "vip: 2"]),
            "error[type/unknown-option]: derived 'a': select 'customer' has no option 'vip'",
        ),
        (
            "customer",
            table("number", "kind", &["none: 0", "regular: 0", "member: 1"]),
            "error[type/unknown-option]: derived 'a': 'kind' is never none",
        ),
        (
            "customer",
            table("number", "kind", &["regular: 0", "member: \"x\""]),
            "error[type/mismatch]: derived 'a', result 'member'",
        ),
        (
            "customer",
            table("number", "kind", &["regular: 0", "member:"]),
            "error[field/empty]: derived 'a': field 'member'",
        ),
        (
            "customer",
            table("number", "kind", &["regular: 0", "regular: 1", "member: 1"]),
            "error[format/duplicate-key]",
        ),
        (
            "customer",
            table("number", "amount", &both),
            "error[type/mismatch]: derived 'a': 'property'",
        ),
        (
            "customer",
            table("number", "customer", &both),
            "error[type/unknown-property]: derived 'a': 'property'",
        ),
        (
            "customer",
            table("number", "order-one.kind", &both),
            "error[type/unknown-property]: derived 'a': 'property'",
        ),
        (
            "customer",
            table("number", "kind", &["regular: a", "member: 1"]),
            "error[declaration/circular-dependency]",
        ),
        (
            "customer",
            table("number", "kind", &both) + "\n    formula: 1",
            "error[field/incompatible]: derived 'a'",
        ),
        (
            "customer",
            "    type: number".to_string(),
            "error[field/missing]: derived 'a'",
        ),
        (
            "customer",
            "    type: number\n    result-by-option:\n      property: kind".to_string(),
            "error[field/missing]: derived 'a'",
        ),
    ] {
        let err = run(kind_type, &fields, &[("kind", "customer.regular")]).unwrap_err();
        assert!(err.starts_with(expected), "{expected}\n{err}");
    }
}

#[test]
fn rules_apply_and_errors_name_the_option() {
    let member = [("kind", "customer.member")];
    let rules = "    rules:\n      min-value: 0\n";
    let fields = format!(
        "{rules}{}",
        table("number", "kind", &["regular: 0", "member: -1"])
    );
    let err = run("customer", &fields, &member).unwrap_err();
    assert!(err.starts_with("error[value/rule-not-met]"), "{err}");

    let fields = table("number", "kind", &["regular: 0", "member: 1.divide(0)"]);
    let err = run("customer", &fields, &member).unwrap_err();
    assert!(err.contains("derived 'a', result 'member'"), "{err}");
}
