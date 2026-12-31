//! Value rules: the `rules` field (spec §5.1).

use meloc_core::{MelocDiagnostic, execute_module, parse_module};
use std::collections::BTreeMap;

fn rules_block(rules: &[&str], indent: &str) -> String {
    let lines: String = rules
        .iter()
        .map(|rule| format!("{indent}  {rule}\n"))
        .collect();
    format!("{indent}rules:\n{lines}")
}

/// Runs a module whose output holds the value of `formula` under `rules`.
fn output(type_expr: &str, rules: &[&str], formula: &str) -> Result<String, MelocDiagnostic> {
    let module = parse_module(&format!(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: {type_expr}\n{}  formula: {formula}\n",
        rules_block(rules, "  ")
    ))?;
    execute_module(&module, &BTreeMap::new()).map(|r| r.output.unwrap().to_text())
}

#[test]
fn values_that_meet_the_rules_are_accepted() {
    for (type_expr, rules, formula) in [
        ("number", &["is-integer: yes"][..], "-3"),
        ("number", &["is-integer: no"], "1.5"),
        ("number", &["min-value: 1", "max-value: 9"], "1"),
        ("number", &["min-value: 1", "max-value: 9"], "9"),
        ("number", &["min-value: -2.5"], "-2.5"),
        ("text", &["count: 3"], "\"añ🍑\""),
        ("text", &["min-count: 2", "max-count: 4"], "\"abcd\""),
        ("list(number)", &["count: 2"], "list(1, 2)"),
        ("list(text?)", &["count: 9"], "repeated-list(none, 9)"),
        ("list(number)?", &["min-count: 2"], "list(1, 2)"),
        // rules do not apply to none
        ("number?", &["min-value: 1"], "none"),
        ("text?", &["count: 3"], "\"\""),
        ("list(number)?", &["count: 3"], "list()"),
    ] {
        output(type_expr, rules, formula)
            .unwrap_or_else(|err| panic!("[{type_expr}] {rules:?} {formula}: {err}"));
    }
}

#[test]
fn values_that_break_a_rule_are_errors() {
    for (type_expr, rule, formula, message) in [
        (
            "number",
            "is-integer: yes",
            "1.5",
            "value is 1.5, but 'is-integer' is yes",
        ),
        (
            "number",
            "min-value: 1",
            "0",
            "value is 0, but 'min-value' is 1",
        ),
        (
            "number",
            "max-value: 9",
            "9.1",
            "value is 9.1, but 'max-value' is 9",
        ),
        (
            "number?",
            "max-value: 9",
            "10",
            "value is 10, but 'max-value' is 9",
        ),
        ("text", "count: 3", "\"ab\"", "count is 2, but 'count' is 3"),
        (
            "text",
            "max-count: 1",
            "\"ab\"",
            "count is 2, but 'max-count' is 1",
        ),
        (
            "list(number)",
            "min-count: 2",
            "list(1)",
            "count is 1, but 'min-count' is 2",
        ),
    ] {
        let err = output(type_expr, &[rule], formula).unwrap_err().to_string();
        assert_eq!(err, format!("error[value/rule-not-met]: output: {message}"));
    }
}

#[test]
fn incorrect_rules_are_rejected_before_execution() {
    for (type_expr, rules) in [
        // not available for the type
        ("number", &["count: 1"][..]),
        ("text", &["max-value: 1"]),
        ("assertion", &["count: 1"]),
        ("number", &["is-natural: yes"]),
        ("number", &["maximum: 1"]),
        // not a literal of the expected type
        ("number", &["max-value: 4.add(5)"]),
        ("number", &["max-value: other"]),
        ("number", &["max-value: \"9\""]),
        ("number", &["max-value: none"]),
        ("number", &["is-integer: true"]),
        ("number", &["is-integer: 1"]),
        ("text", &["count: 0"]),
        ("text", &["count: 1.5"]),
        // impossible to meet together
        ("number", &["min-value: 2", "max-value: 1"]),
        ("text", &["min-count: 2", "max-count: 1"]),
        ("list(number)", &["count: 2", "min-count: 1"]),
        ("number", &["is-integer: yes", "max-value: 1.5"]),
    ] {
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: x\n    type: {type_expr}\n{}",
            rules_block(rules, "    ")
        );
        assert!(parse_module(&source).is_err(), "[{type_expr}] {rules:?}");
    }
    for block in ["    rules:\n", "    rules: yes\n"] {
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: x\n    type: number\n{block}"
        );
        assert!(parse_module(&source).is_err(), "{block}");
    }
}

#[test]
fn rules_apply_to_every_kind_of_property() {
    let run = |x: &str, base: &str| {
        let module = parse_module(&format!(
            r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: base
    type: number
    rules:
      max-value: 10
    value: {base}
inputs:
  -
    name: x
    type: number
    rules:
      max-value: 9
derived:
  -
    name: double
    type: number
    rules:
      max-value: 16
    formula: x.multiply(2)
output:
  type: cell
  formula: cell(size: double)
structures:
  -
    name: cell
    properties:
      -
        name: size
        type: number
        rules:
          max-value: 14
"#
        ))
        .unwrap();
        execute_module(&module, &BTreeMap::from([("x".into(), x.into())]))
            .map(|r| r.output.unwrap().to_text())
            .map_err(|err| err.to_string())
    };
    assert_eq!(run("7", "1").unwrap(), "cell(size: 14)");
    for (x, base, place) in [
        ("1", "11", "static 'base'"),
        ("10", "1", "input 'x'"),
        ("9", "1", "derived 'double'"),
        ("8", "1", "output: structure 'cell': property 'size'"),
    ] {
        let err = run(x, base).unwrap_err();
        assert!(
            err.starts_with(&format!("error[value/rule-not-met]: {place}")),
            "{err}"
        );
    }
}
