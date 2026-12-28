use meloc_core::{EvalContext, RuntimeValue, evaluate_formula};
use std::collections::BTreeMap;

fn roundtrip(value: RuntimeValue) {
    let printed = value.to_meloc();
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    let reparsed = evaluate_formula(&printed, &ctx)
        .unwrap_or_else(|e| panic!("to_meloc output '{printed}' should reparse: {e}"));
    assert_eq!(reparsed, value, "roundtrip failed for '{printed}'");
}

#[test]
fn primitive_roundtrip() {
    roundtrip(RuntimeValue::None);
    roundtrip(RuntimeValue::Some);
    roundtrip(RuntimeValue::Assertion(true));
    roundtrip(RuntimeValue::Assertion(false));
    roundtrip(RuntimeValue::Number(meloc_core::formula::rat(0)));
    roundtrip(RuntimeValue::Number(meloc_core::formula::rat(5)));
    roundtrip(RuntimeValue::Number(meloc_core::formula::rat(-8)));
    // exact decimal
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    let decimal = evaluate_formula("-8.75", &ctx).unwrap();
    roundtrip(decimal);
    let big = evaluate_formula("600500400300200100", &ctx).unwrap();
    roundtrip(big);
}

#[test]
fn text_roundtrip_with_escapes() {
    roundtrip(RuntimeValue::Text("no".into()));
    roundtrip(RuntimeValue::Text("Hello, world!".into()));
    roundtrip(RuntimeValue::Text("Hello, my \"amigo\"!".into()));
    roundtrip(RuntimeValue::Text("back\\slash and \"quote\"".into()));
    roundtrip(RuntimeValue::Text("".into()));
}

#[test]
fn list_roundtrip() {
    roundtrip(RuntimeValue::List(vec![]));
    roundtrip(RuntimeValue::List(vec![
        RuntimeValue::Number(meloc_core::formula::rat(1)),
        RuntimeValue::Number(meloc_core::formula::rat(2)),
        RuntimeValue::Number(meloc_core::formula::rat(3)),
    ]));
    roundtrip(RuntimeValue::List(vec![
        RuntimeValue::Text("a".into()),
        RuntimeValue::Text("b".into()),
    ]));
    roundtrip(RuntimeValue::List(vec![
        RuntimeValue::List(vec![RuntimeValue::Number(meloc_core::formula::rat(1))]),
        RuntimeValue::List(vec![RuntimeValue::Number(meloc_core::formula::rat(2))]),
    ]));
    roundtrip(RuntimeValue::List(vec![
        RuntimeValue::Number(meloc_core::formula::rat(1)),
        RuntimeValue::None,
        RuntimeValue::Number(meloc_core::formula::rat(2)),
    ]));
}

#[test]
fn repeating_decimal_roundtrip_and_canonicalization() {
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    for source in [
        "0.3...",
        "0.33...",
        "0.333...",
        "3.3...",
        "0.142857...",
        "-0.3...",
    ] {
        let value = evaluate_formula(source, &ctx).unwrap();
        roundtrip(value);
    }
    assert_eq!(
        evaluate_formula("0.33...", &ctx).unwrap().to_meloc(),
        "0.3..."
    );
    assert_eq!(evaluate_formula("0.9...", &ctx).unwrap().to_meloc(), "1");
    assert_eq!(evaluate_formula("0.09...", &ctx).unwrap().to_meloc(), "0.1");
    assert_eq!(
        evaluate_formula("0.099...", &ctx).unwrap().to_meloc(),
        "0.1"
    );
    assert_eq!(
        evaluate_formula("0.0909...", &ctx).unwrap().to_meloc(),
        "0.09..."
    );
    assert_eq!(
        evaluate_formula("0.109...", &ctx).unwrap().to_meloc(),
        "0.11"
    );
    assert_eq!(evaluate_formula("0.0...", &ctx).unwrap().to_meloc(), "0");
    assert_eq!(
        evaluate_formula("0.16...", &ctx).unwrap().to_meloc(),
        "0.16..."
    );
}

#[test]
fn fraction_notation_is_rejected() {
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert!(evaluate_formula("1/3", &ctx).is_err());
    assert!(meloc_core::formula::parse_rational("1/3").is_err());
}

#[test]
fn to_meloc_output_snapshot() {
    let cases = [
        (RuntimeValue::Assertion(false), "no"),
        (RuntimeValue::Text("no".into()), "\"no\""),
        (RuntimeValue::Text("a \"b\"".into()), "\"a \\\"b\\\"\""),
        (
            RuntimeValue::List(vec![
                RuntimeValue::Text("a".into()),
                RuntimeValue::Text("b".into()),
            ]),
            "list(\"a\", \"b\")",
        ),
        (RuntimeValue::None, "none"),
        (RuntimeValue::Some, "some"),
    ];
    for (value, expected) in cases {
        assert_eq!(value.to_meloc(), expected);
    }
}

#[test]
fn newline_escape_in_text_literal() {
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    let value = evaluate_formula(r#""line1\nline2""#, &ctx).unwrap();
    assert_eq!(
        value,
        RuntimeValue::Text("line1\nline2".to_string())
    );
    // roundtrip: to_meloc must re-escape the real newline back to \n
    assert_eq!(value.to_meloc(), "\"line1\\nline2\"");
    let reparsed = evaluate_formula(&value.to_meloc(), &ctx).unwrap();
    assert_eq!(reparsed, value);
}
