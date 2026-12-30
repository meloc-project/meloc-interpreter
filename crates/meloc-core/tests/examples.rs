//! Intentions (spec §4.11) and examples (spec §4.12).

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
    access: private
    value: 0.1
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
    access: private
    formula: if total > 100 then total.multiply(rate) else 0
  -
    name: notes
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

fn validate(examples: &str) -> Result<(), MelocDiagnostic> {
    validate_module(&parse_module(&format!("{MODULE}examples:\n{examples}"))?)
}

#[test]
fn intentions_are_read_from_every_element() {
    let source = format!(
        "{MODULE}examples:\n  -\n    intention: Free.\n    inputs:\n      total: 0\n    output: 0\n"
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
        (&module.examples[0].intention, "Free."),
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
fn examples_that_are_met_are_valid() {
    for example in [
        "    inputs:\n      total: 100\n    output: 100\n",
        // private properties can be checked, because examples are inside the module
        "    inputs:\n      total: 200\n    derived:\n      discount: 20\n    output: 180\n",
        "    inputs:\n      total: 200\n    derived:\n      discount: 20\n",
        // values are formulas that can use static properties
        "    inputs:\n      total: 1000.multiply(rate)\n    output: 100.0\n",
        // omitting an optional input equals providing none
        "    inputs:\n      total: 1\n    derived:\n      notes: none\n",
        "    inputs:\n      total: 1\n      note: \"a\"\n    derived:\n      notes: list(\"a\")\n",
    ] {
        validate(&format!("  -\n{example}")).unwrap_or_else(|err| panic!("{example}{err}"));
    }
}

#[test]
fn incorrect_examples_make_the_module_invalid() {
    const TOTAL: &str = "    inputs:\n      total: 200\n";
    for (example, code, place) in [
        (
            format!("{TOTAL}    output: 200\n"),
            "example/not-met",
            "output",
        ),
        (
            format!("{TOTAL}    derived:\n      discount: 5\n    output: 180\n"),
            "example/not-met",
            "derived 'discount'",
        ),
        (
            format!("{TOTAL}    output: \"a\"\n"),
            "type/mismatch",
            "output",
        ),
        (
            format!("{TOTAL}    output: none\n"),
            "type/mismatch",
            "output",
        ),
        (
            format!("{TOTAL}    output: total\n"),
            "type/unknown-property",
            "output",
        ),
        (
            format!("{TOTAL}    output: 1.divide(0)\n"),
            "value/division-by-zero",
            "output",
        ),
        (
            format!("{TOTAL}    derived:\n      discuont: 5\n"),
            "type/unknown-property",
            "derived 'discuont'",
        ),
        (
            "    output: 5\n".to_string(),
            "input/missing",
            "input 'total'",
        ),
        (
            "    inputs:\n      totl: 5\n      total: 5\n    output: 5\n".to_string(),
            "input/unknown",
            "input 'totl'",
        ),
        (
            "    inputs:\n      total: \"a\"\n    output: 5\n".to_string(),
            "input/type-mismatch",
            "input 'total'",
        ),
        (
            "    inputs:\n      total: -1\n    output: 5\n".to_string(),
            "value/rule-not-met",
            "input 'total'",
        ),
        (TOTAL.to_string(), "field/missing", ""),
        (format!("{TOTAL}    result: 5\n"), "field/unknown", ""),
        (format!("{TOTAL}    output:\n"), "field/empty", ""),
        (
            "    inputs: 5\n    output: 5\n".to_string(),
            "field/wrong-shape",
            "",
        ),
    ] {
        let good = "  -\n    inputs:\n      total: 1\n    output: 1\n";
        let err = validate(&format!("{good}  -\n{example}")).expect_err(&example);
        assert_eq!(err.code.as_str(), code, "{example}{err}");
        let place = if place.is_empty() {
            "examples, item 2".to_string()
        } else {
            format!("examples, item 2: {place}")
        };
        assert_eq!(err.place.as_deref(), Some(place.as_str()), "{example}{err}");
    }
}

#[test]
fn a_module_that_does_not_meet_its_examples_is_not_executed() {
    let source = format!(
        "{MODULE}examples:\n  -\n    intention: Big orders cost less.\n    inputs:\n      total: 200\n    output: 200\n"
    );
    let inputs = BTreeMap::from([("total".to_string(), "5".to_string())]);
    let err = execute_module(&parse_module(&source).unwrap(), &inputs).unwrap_err();
    assert_eq!(
        err.to_string(),
        "error[example/not-met]: examples, item 1: output: it should be 200, but it is 180 (Big orders cost less.)"
    );
}

#[test]
fn a_module_without_output_can_only_check_derived_properties() {
    let source = |checked: &str| {
        format!(
            "doctype: meloc@0.1.0/module\nname: t\nderived:\n  -\n    name: a\n    type: number\n    formula: 5\nexamples:\n  -\n{checked}"
        )
    };
    let run = |checked: &str| validate_module(&parse_module(&source(checked)).unwrap());
    assert!(run("    derived:\n      a: 5\n").is_ok());
    assert_eq!(
        run("    output: 5\n").unwrap_err().code.as_str(),
        "field/unknown"
    );
}
