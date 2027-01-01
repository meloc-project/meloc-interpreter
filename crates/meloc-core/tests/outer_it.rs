//! `outer-it` and comparisons of a property with itself (spec §6.4, §6.5).

use meloc_core::{ErrorCode, MelocDiagnostic, execute_module, parse_module};
use std::collections::BTreeMap;

fn run(type_expr: &str, formula: &str) -> Result<String, MelocDiagnostic> {
    let source = format!(
        r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: price
    properties:
      -
        name: code
        type: text
      -
        name: amount
        type: number
  -
    name: line
    properties:
      -
        name: code
        type: text
      -
        name: units
        type: number
static:
  -
    name: prices
    access: open
    type: list(price)
    value: list(price(code: "a", amount: 10), price(code: "b", amount: 3))
  -
    name: cart
    access: open
    type: list(line)
    value: list(line(code: "b", units: 2), line(code: "a", units: 1))
  -
    name: gifts
    access: open
    type: list(line?)
    value: list(line(code: "a", units: 5), none)
output:
  type: {type_expr}
  formula: {formula}
"#
    );
    execute_module(&parse_module(&source)?, &BTreeMap::new())
        .map(|result| result.output.unwrap().to_meloc())
}

#[test]
fn outer_it_is_the_item_of_the_outer_list() {
    for (type_expr, formula, expected) in [
        (
            "list(list(number))",
            "list(1, 2).transform(list(10, 20).transform(it.add(outer-it)))",
            "list(list(11, 21), list(12, 22))",
        ),
        (
            "number",
            "cart.transform(prices.transform(if it.code = outer-it.code then it.amount else 0).sum.multiply(it.units)).sum",
            "16",
        ),
        (
            "number",
            "cart.accumulate(0, accumulated.add(prices.accumulate(0, if it.code = outer-it.code then it.amount else accumulated).multiply(it.units)))",
            "16",
        ),
        // every function with an it expression
        (
            "list(list(line)?)",
            "prices.transform(cart.filter(it.code = outer-it.code))",
            "list(list(line(code: \"a\", units: 1)), list(line(code: \"b\", units: 2)))",
        ),
        (
            "list(assertion)",
            "prices.transform(cart.every(it.units < outer-it.amount))",
            "list(yes, yes)",
        ),
        (
            "list(list(number))",
            "list(1, -1).transform(list(1, 2).sort-ascending(it.multiply(outer-it)))",
            "list(list(1, 2), list(2, 1))",
        ),
        (
            "list(list(number))",
            "list(1, -1).transform(list(1, 2).sort-descending(it.multiply(outer-it)))",
            "list(list(2, 1), list(1, 2))",
        ),
        // it only reaches one level
        (
            "list(list(list(number)))",
            "list(1).transform(list(10).transform(list(100).transform(it.add(outer-it))))",
            "list(list(list(110)))",
        ),
    ] {
        assert_eq!(
            run(type_expr, formula).as_deref(),
            Ok(expected),
            "{formula}"
        );
    }
}

#[test]
fn what_is_known_about_it_is_known_about_outer_it() {
    let count = "prices.count-filtered(it.code = outer-it.code)";
    assert_eq!(
        run(
            "list(number)",
            &format!("gifts.transform(if it = some then {count} else 0)")
        )
        .as_deref(),
        Ok("list(1, 0)")
    );
    let err = run("list(number)", &format!("gifts.transform({count})")).unwrap_err();
    assert_eq!(err.code, ErrorCode::TypePossiblyNone);
    // but what is known about the inner one is not
    let err = run(
        "list(list(number))",
        "gifts.transform(gifts.transform(if it = some then outer-it.units else 0))",
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::TypePossiblyNone);
}

#[test]
fn outer_it_needs_a_nested_it_expression() {
    for formula in [
        "outer-it",
        "list(1).transform(outer-it)",
        "list(1).transform(it).transform(outer-it)",
    ] {
        let err = run("list(number)", formula).unwrap_err();
        assert_eq!(err.code, ErrorCode::TypeItNotAvailable, "{formula}");
    }
    let err = run(
        "list(list(number))",
        "list(1).transform(list(2).transform(outer-it.outer-it))",
    );
    assert!(err.is_err());
}

#[test]
fn a_property_is_not_compared_with_itself() {
    for (formula, hint) in [
        (
            "cart.every(prices.count-filtered(it.code = it.code) = 1)",
            Some("'outer-it.code'"),
        ),
        (
            "cart.every(prices.every(it.amount >= it.amount))",
            Some("'outer-it.amount'"),
        ),
        ("cart.every(it != it)", None),
        ("cart.every(it.units < it.units)", None),
        ("cart = cart", None),
    ] {
        let err = run("assertion", formula).unwrap_err();
        assert_eq!(err.code, ErrorCode::TypeComparedWithItself, "{formula}");
        match hint {
            Some(hint) => assert!(err.to_string().contains(hint), "{err}"),
            None => assert!(!err.to_string().contains("outer-it"), "{err}"),
        }
    }
}

#[test]
fn outer_it_is_a_reserved_word() {
    let source = "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: outer-it\n    type: number\noutput:\n  type: number\n  formula: 1\n";
    let inputs = BTreeMap::from([("outer-it".to_string(), "1".to_string())]);
    let err = execute_module(&parse_module(source).unwrap(), &inputs).unwrap_err();
    assert_eq!(err.code, ErrorCode::NameReserved, "{err}");
}
