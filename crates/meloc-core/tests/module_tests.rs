//! Intentions (spec §4.11) and tests (spec §4.12).

use meloc_core::{MelocDiagnostic, execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

const MODULE: &str = r#"doctype: meloc@0.1.0/module
name: order-discount
intention: Calculate what a customer pays for an order.
static:
  -
    name: rate
    intention: The discount of big orders.
    type: number
    value: 0.1
  -
    name: main-color
    access: open
    type: color
    value: color.red
  -
    name: first-line
    access: open
    type: line
    value: line(amount: 1)
inputs:
  -
    name: total
    intention: The sum of all the products.
    type: number
    rules:
      min-value: 0
  -
    name: note
    type: text?
derived:
  -
    name: discount
    intention: Orders over 100 € get a 10% discount.
    type: number
    formula: if total > 100 then total.multiply(rate) else 0
  -
    name: notes
    access: open
    type: list(text)?
    formula: if note = some then list(note) else none
output:
  intention: What the customer pays.
  type: number
  formula: total.subtract(discount)
selects:
  -
    name: color
    intention: The colors for sale.
    options:
      - red
structures:
  -
    name: line
    intention: A product and its amount.
    properties:
      -
        name: amount
        intention: How many units.
        type: number
"#;

fn validate(tests: &str) -> Result<(), MelocDiagnostic> {
    validate_module(&parse_module(&format!("{MODULE}tests:\n{tests}"))?)
}

#[test]
fn intentions_are_read_from_every_element() {
    let source = format!(
        "{MODULE}tests:\n  -\n    intention: Free.\n    inputs:\n      total: 0\n    expected-output: 0\n"
    );
    let module = parse_module(&source).unwrap();
    validate_module(&module).unwrap();
    let output = module.output.unwrap();
    for (intention, expected) in [
        (
            &module.intention,
            "Calculate what a customer pays for an order.",
        ),
        (&module.statics[0].intention, "The discount of big orders."),
        (&module.inputs[0].intention, "The sum of all the products."),
        (
            &module.derived[0].intention,
            "Orders over 100 € get a 10% discount.",
        ),
        (&output.intention, "What the customer pays."),
        (&module.selects[0].intention, "The colors for sale."),
        (&module.structures[0].intention, "A product and its amount."),
        (
            &module.structures[0].properties[0].intention,
            "How many units.",
        ),
        (&module.tests[0].intention, "Free."),
    ] {
        assert_eq!(intention.as_deref(), Some(expected));
    }
    assert_eq!(module.inputs[1].intention, None);
}

#[test]
fn intentions_do_not_change_the_result() {
    let without: String = MODULE
        .lines()
        .filter(|line| !line.trim_start().starts_with("intention:"))
        .map(|line| format!("{line}\n"))
        .collect();
    let inputs = BTreeMap::from([("total".to_string(), "200".to_string())]);
    let run = |source: &str| {
        execute_module(&parse_module(source).unwrap(), &inputs)
            .unwrap()
            .output
    };
    assert_eq!(run(MODULE), run(&without));
}

#[test]
fn intentions_cannot_be_empty() {
    for intention in ["intention:", "intention:   "] {
        let source = format!("doctype: meloc@0.1.0/module\nname: t\n{intention}\n");
        assert_eq!(
            parse_module(&source).unwrap_err().code.as_str(),
            "field/empty"
        );
    }
}

#[test]
fn tests_that_pass_are_valid() {
    for test in [
        "    inputs:\n      total: 100\n    expected-output: 100\n",
        // private properties can be checked, because tests are inside the module
        "    inputs:\n      total: 200\n    expected-derived:\n      discount: 20\n    expected-output: 180\n",
        "    inputs:\n      total: 200\n    expected-derived:\n      discount: 20\n",
        // values are formulas that can use static properties
        "    inputs:\n      total: 1000.multiply(rate)\n    expected-output: 100.0\n",
        // omitting an optional input equals providing none
        "    inputs:\n      total: 1\n    expected-derived:\n      notes: none\n",
        "    inputs:\n      total: 1\n      note: \"a\"\n    expected-derived:\n      notes: list(\"a\")\n",
    ] {
        validate(&format!("  -\n{test}")).unwrap_or_else(|err| panic!("{test}{err}"));
    }
}

#[test]
fn failing_tests_make_the_module_invalid() {
    const TOTAL: &str = "    inputs:\n      total: 200\n";
    for (test, code, place) in [
        (
            format!("{TOTAL}    expected-output: 200\n"),
            "test/not-passed",
            "expected-output",
        ),
        (
            format!("{TOTAL}    expected-derived:\n      discount: 5\n    expected-output: 180\n"),
            "test/not-passed",
            "expected-derived 'discount'",
        ),
        (
            format!("{TOTAL}    expected-output: \"a\"\n"),
            "type/mismatch",
            "expected-output",
        ),
        (
            format!("{TOTAL}    expected-output: none\n"),
            "type/mismatch",
            "expected-output",
        ),
        (
            format!("{TOTAL}    expected-output: total\n"),
            "type/unknown-property",
            "expected-output",
        ),
        (
            format!("{TOTAL}    expected-output: 1.divide(0)\n"),
            "value/division-by-zero",
            "expected-output",
        ),
        (
            format!("{TOTAL}    expected-derived:\n      discuont: 5\n"),
            "type/unknown-property",
            "expected-derived 'discuont'",
        ),
        (
            "    expected-output: 5\n".to_string(),
            "input/missing",
            "input 'total'",
        ),
        (
            "    inputs:\n      totl: 5\n      total: 5\n    expected-output: 5\n".to_string(),
            "input/unknown",
            "input 'totl'",
        ),
        (
            "    inputs:\n      total: \"a\"\n    expected-output: 5\n".to_string(),
            "input/type-mismatch",
            "input 'total'",
        ),
        (
            "    inputs:\n      total: -1\n    expected-output: 5\n".to_string(),
            "value/rule-not-met",
            "input 'total'",
        ),
        (TOTAL.to_string(), "field/missing", ""),
        (format!("{TOTAL}    result: 5\n"), "field/unknown", ""),
        (format!("{TOTAL}    expected-output:\n"), "field/empty", ""),
        (
            "    inputs: 5\n    expected-output: 5\n".to_string(),
            "field/wrong-shape",
            "",
        ),
    ] {
        let good = "  -\n    inputs:\n      total: 1\n    expected-output: 1\n";
        let err = validate(&format!("{good}  -\n{test}")).expect_err(&test);
        assert_eq!(err.code.as_str(), code, "{test}{err}");
        let place = if place.is_empty() {
            "tests, item 2".to_string()
        } else {
            format!("tests, item 2: {place}")
        };
        assert_eq!(err.place.as_deref(), Some(place.as_str()), "{test}{err}");
    }
}

#[test]
fn a_module_that_fails_its_tests_is_not_executed() {
    let source = format!(
        "{MODULE}tests:\n  -\n    intention: Big orders cost less.\n    inputs:\n      total: 200\n    expected-output: 200\n"
    );
    let inputs = BTreeMap::from([("total".to_string(), "5".to_string())]);
    let err = execute_module(&parse_module(&source).unwrap(), &inputs).unwrap_err();
    assert_eq!(
        err.to_string(),
        "error[test/not-passed]: tests, item 1: expected-output: 200 was expected, but the result is 180 (Big orders cost less.)"
    );
}

#[test]
fn a_module_without_output_can_only_check_derived_properties() {
    let source = |checked: &str| {
        format!(
            "doctype: meloc@0.1.0/module\nname: t\nderived:\n  -\n    name: a\n    access: open\n    type: number\n    formula: 5\ntests:\n  -\n{checked}"
        )
    };
    let run = |checked: &str| validate_module(&parse_module(&source(checked)).unwrap());
    assert!(run("    expected-derived:\n      a: 5\n").is_ok());
    assert_eq!(
        run("    expected-output: 5\n").unwrap_err().code.as_str(),
        "field/unknown"
    );
}
