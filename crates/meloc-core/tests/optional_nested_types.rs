use meloc_core::{
    EvalContext, RuntimeValue, evaluate_formula, execute_module, parse_module,
    validation::value_matches_type,
};
use std::collections::BTreeMap;

fn ctx() -> EvalContext {
    EvalContext::new(BTreeMap::new(), BTreeMap::new())
}

fn module_with(type_expr: &str, formula: &str) -> meloc_core::Module {
    let src = format!(
        r#"doctype: meloc@0.0.0/module
name: t
output:
    type: {type_expr}
    formula: {formula}
"#
    );
    parse_module(&src).unwrap()
}

// ---------- value_matches_type ----------

#[test]
fn none_is_valid_at_any_optional_level() {
    // none at outer optional level
    assert!(value_matches_type(&RuntimeValue::None, "text?"));
    assert!(value_matches_type(&RuntimeValue::None, "list(text)?"));
    assert!(value_matches_type(
        &RuntimeValue::None,
        "list(list(text?)?)?"
    ));
    assert!(value_matches_type(
        &RuntimeValue::None,
        "list(list(number?)?)?"
    ));
    // not valid where not optional
    assert!(!value_matches_type(&RuntimeValue::None, "text"));
    assert!(!value_matches_type(&RuntimeValue::None, "list(text)"));
    assert!(!value_matches_type(&RuntimeValue::None, "list(text?)")); // inner optional, outer not
    assert!(!value_matches_type(
        &RuntimeValue::None,
        "list(list(text?)?)"
    ));
}

#[test]
fn none_inside_optional_item_type() {
    // list(text?) items can be text or none
    assert!(value_matches_type(
        &RuntimeValue::List(vec![RuntimeValue::Text("a".into()), RuntimeValue::None]),
        "list(text?)"
    ));
    assert!(value_matches_type(
        &RuntimeValue::List(vec![RuntimeValue::None, RuntimeValue::None]),
        "list(text?)"
    ));
    assert!(value_matches_type(
        &RuntimeValue::List(vec![]),
        "list(text?)"
    ));
    assert!(!value_matches_type(
        &RuntimeValue::List(vec![
            RuntimeValue::Text("a".into()),
            RuntimeValue::Number(meloc_core::formula::rat(1))
        ]),
        "list(text?)"
    ));
    // list(text) items cannot be none
    assert!(!value_matches_type(
        &RuntimeValue::List(vec![RuntimeValue::Text("a".into()), RuntimeValue::None]),
        "list(text)"
    ));
}

#[test]
fn nested_optional_list_types() {
    // list(list(text?)?)?
    let inner_ok = RuntimeValue::List(vec![RuntimeValue::Text("a".into()), RuntimeValue::None]);
    let inner_none_ok = RuntimeValue::None;
    let list = RuntimeValue::List(vec![inner_ok, inner_none_ok, RuntimeValue::List(vec![])]);
    assert!(value_matches_type(&list, "list(list(text?)?)?"));
    assert!(value_matches_type(&list, "list(list(text?)?)"));
    // wrong inner concrete type
    let bad_inner = RuntimeValue::List(vec![
        RuntimeValue::Text("a".into()),
        RuntimeValue::Number(meloc_core::formula::rat(1)),
    ]);
    assert!(!value_matches_type(
        &RuntimeValue::List(vec![bad_inner]),
        "list(list(text?)?)"
    ));
    // number nested optional
    let num_inner = RuntimeValue::List(vec![
        RuntimeValue::Number(meloc_core::formula::rat(1)),
        RuntimeValue::None,
    ]);
    assert!(value_matches_type(
        &RuntimeValue::List(vec![num_inner, RuntimeValue::None]),
        "list(list(number?)?)?"
    ));
}

#[test]
fn some_is_not_a_concrete_type_or_value() {
    assert!(!value_matches_type(&RuntimeValue::Some, "text?"));
    assert!(!value_matches_type(&RuntimeValue::Some, "list(text?)"));
    assert!(!value_matches_type(
        &RuntimeValue::Some,
        "list(list(text?)?)?"
    ));
    // some inside a list is not accepted as a concrete item type
    assert!(!value_matches_type(
        &RuntimeValue::List(vec![RuntimeValue::Some]),
        "list(text?)"
    ));
}

// ---------- constructor ----------

#[test]
fn constructor_allows_none_when_item_type_optional_but_rejects_multi_type() {
    // list(number?) construction; constructor itself must not reject none
    assert_eq!(
        evaluate_formula("list(1, none, 2)", &ctx()).unwrap(),
        RuntimeValue::List(vec![
            RuntimeValue::Number(meloc_core::formula::rat(1)),
            RuntimeValue::None,
            RuntimeValue::Number(meloc_core::formula::rat(2))
        ])
    );
    assert_eq!(
        evaluate_formula("list(\"a\", none, \"b\")", &ctx()).unwrap(),
        RuntimeValue::List(vec![
            RuntimeValue::Text("a".into()),
            RuntimeValue::None,
            RuntimeValue::Text("b".into())
        ])
    );
    // nested
    assert!(evaluate_formula("list(list(1, none), none, list(2, none))", &ctx()).is_ok());
    // still rejects multi-type (number + text) even with none
    assert!(evaluate_formula("list(1, \"1\")", &ctx()).is_err());
    assert!(evaluate_formula("list(1, none, \"1\")", &ctx()).is_err());
    assert!(evaluate_formula("list(list(1), list(\"a\"))", &ctx()).is_err());
    // `some` is not acceptable as a concrete value in a list
    assert!(evaluate_formula("list(1, some)", &ctx()).is_err());
}

// ---------- .add / .set ----------

#[test]
fn add_and_set_respect_optional_item_type() {
    let list = evaluate_formula("list(1, none)", &ctx()).unwrap();
    assert!(matches!(list, RuntimeValue::List(_)));
    assert_eq!(
        evaluate_formula("list(1, none).add(2)", &ctx())
            .unwrap()
            .to_text(),
        "list(1, none, 2)"
    );
    assert_eq!(
        evaluate_formula("list(1, none).add(none)", &ctx())
            .unwrap()
            .to_text(),
        "list(1, none, none)"
    );
    assert!(evaluate_formula("list(1, none).add(\"x\")", &ctx()).is_err());
    // .set
    assert!(evaluate_formula("list(1, none).set(1, none)", &ctx()).is_ok());
    assert!(evaluate_formula("list(1, none).set(1, \"x\")", &ctx()).is_err());
    assert!(evaluate_formula("list(1, none).set(2, 2)", &ctx()).is_ok());
}

// ---------- output / module type checking ----------

#[test]
fn output_type_list_optional_item_and_outer_optional() {
    // list(number?) with none items
    let m = module_with("list(number?)", "list(1, none, 2)");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    // outer optional list
    let m = module_with("list(number)?", "none");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    let m = module_with("list(number)?", "list(1, 2)");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    // list(number) with none item rejected
    let m = module_with("list(number)", "list(1, none)");
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
    // list(number?)? outer none + inner none
    let m = module_with("list(number?)?", "list(1, none)");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    let m = module_with("list(number?)?", "none");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    // `some` is not acceptable output
    let m = module_with("list(number?)", "some");
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
    let m = module_with("list(number?)", "list(1, some)");
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn nested_optional_output_type() {
    let m = module_with(
        "list(list(text?)?)?",
        r#"list(list("a", none), none, list("b", none))"#,
    );
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    let m = module_with("list(list(text?)?)?", "none");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    let m = module_with("list(list(text?)?)", "list(list(\"a\", none), none)");
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());
    // inner list cannot have concrete type mismatch
    let m = module_with("list(list(text?)?)?", r#"list(list("a", 1))"#);
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

// ---------- `some` semantics with none in lists ----------

#[test]
fn some_checks_presence_none_items() {
    // none = some => no; a value (including inside list) = some => yes
    assert_eq!(
        evaluate_formula("none = some", &ctx()).unwrap(),
        RuntimeValue::Assertion(false)
    );
    assert_eq!(
        evaluate_formula("list(1, none) = some", &ctx()).unwrap(),
        RuntimeValue::Assertion(true)
    );
    // filtering / every with optional items
    assert!(evaluate_formula("list(1, none, 2).filter(it = some).count = 2", &ctx()).is_ok());
    assert!(evaluate_formula("list(1, none, 2).filter(it != none).count = 2", &ctx()).is_ok());
}

// ---------- `list(...?)` type validation ----------

#[test]
fn type_expressions_optional_at_any_level() {
    use meloc_core::validation::validate_type_expr;
    for expr in [
        "text?",
        "list(text)?",
        "list(text?)",
        "list(text?)?",
        "list(list(text?)?)",
        "list(list(text?)?)?",
        "list(list(list(number?)?)?)?",
    ] {
        validate_type_expr(expr).unwrap();
    }
    for expr in [
        "list",
        "list(list)",
        "list(text, number)",
        "list(some)",
        "some",
        "list(some?)",
    ] {
        assert!(validate_type_expr(expr).is_err(), "{expr}");
    }
}
