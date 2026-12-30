//! Obligations of the specification that no other test file covers.

use meloc_core::{DiagnosticKind, MelocDiagnostic, execute_module, parse_module};
use std::collections::BTreeMap;

fn run(body: &str) -> Result<String, MelocDiagnostic> {
    let module = parse_module(&format!("doctype: meloc@0.1.0/module\nname: t\n{body}"))?;
    execute_module(&module, &BTreeMap::new())
        .map(|result| result.output.map_or(String::new(), |v| v.to_text()))
}

fn formula(type_expr: &str, formula: &str) -> Result<String, MelocDiagnostic> {
    run(&format!(
        "output:\n  type: {type_expr}\n  formula: {formula}\n"
    ))
}

fn structure(properties: &[(&str, &str)]) -> String {
    let properties: String = properties
        .iter()
        .map(|(name, type_expr)| {
            format!("      -\n        name: {name}\n        type: {type_expr}\n")
        })
        .collect();
    format!("properties:\n{properties}")
}

#[test]
fn empty_lists_are_rejected() {
    for field in ["inputs", "static", "derived", "selects", "structures"] {
        let err = run(&format!("{field}:\n  []\n")).unwrap_err().to_string();
        assert!(
            err.contains(&format!("field '{field}' must not be empty")),
            "{err}"
        );
    }
    let err = run("structures:\n  -\n    name: p\n    properties:\n      []\n").unwrap_err();
    assert!(err.to_string().contains("must not be empty"), "{err}");
    let err = run("structures:\n  -\n    name: p\n").unwrap_err();
    assert!(err.to_string().contains("missing required field"), "{err}");
}

#[test]
fn structures_have_no_text_form() {
    let person = format!(
        "structures:\n  -\n    name: person\n    {}",
        structure(&[("name", "text")])
    );
    for source in [
        "list(person(\"Ada\")).as-text",
        "list(person(\"Ada\")).join-as-text(\", \")",
        "list(list(person(\"Ada\"))).as-text",
        "\"{list(person(\\\"Ada\\\"))}\"",
    ] {
        let err = run(&format!(
            "{person}output:\n  type: text\n  formula: {source}\n"
        ))
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("structure 'person' has no 'as-text'"),
            "{err}"
        );
    }
}

#[test]
fn unknown_escape_sequences_are_rejected() {
    for text in [r#""a\tb""#, r#""\u0041""#, r#""{\t}""#, r#""\ ""#] {
        let err = formula("text", text).unwrap_err().to_string();
        assert!(err.contains("unknown escape sequence"), "{text}: {err}");
    }
    assert_eq!(formula("text", r#""\n\"\\\{\}""#).unwrap(), "\n\"\\{}");
}

#[test]
fn the_specification_version_is_exposed() {
    let module = parse_module("doctype: meloc@0.1.0/module\nname: t\n").unwrap();
    assert_eq!(module.meloc_version(), "0.1.0");
}

#[test]
fn execution_errors_say_where_and_why() {
    let property = |field: &str, key: &str| {
        format!("{field}:\n  -\n    name: a\n    type: number\n    {key}: 1.divide(0)\n")
    };
    for (body, place) in [
        (property("static", "value"), "static 'a'"),
        (property("derived", "formula"), "derived 'a'"),
        (
            "output:\n  type: number\n  formula: 1.divide(0)\n".to_string(),
            "output",
        ),
    ] {
        let err = run(&body).unwrap_err();
        assert_eq!(err.kind, DiagnosticKind::Execution);
        assert_eq!(
            err.to_string(),
            format!("Execution error: {place}: division by zero")
        );
    }
    // an error inside a named input keeps its cause
    let err = formula("number", "2.power(of: 1.divide(0))").unwrap_err();
    assert!(err.to_string().contains("division by zero"), "{err}");
}

#[test]
fn other_errors_say_where() {
    let err = run("derived:\n  -\n    name: a\n    type: foo\n    formula: 1\n").unwrap_err();
    assert_eq!(
        err.to_string(),
        "Invalid module: derived 'a': unknown type 'foo'"
    );

    let module = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: a\n    type: number\n",
    )
    .unwrap();
    for value in ["\"x\"", "1.divide(0)", "1.add("] {
        let provided = BTreeMap::from([("a".to_string(), value.to_string())]);
        let err = execute_module(&module, &provided).unwrap_err();
        assert!(err.to_string().contains("input 'a': "), "{err}");
    }
}

#[test]
fn structure_properties_have_no_access() {
    let body = format!(
        "structures:\n  -\n    name: p\n    {}        access: private\n",
        structure(&[("x", "number")])
    );
    let err = run(&body).unwrap_err().to_string();
    assert!(err.contains("unexpected field 'access'"), "{err}");
}

#[test]
fn structures_cannot_require_themselves() {
    let module = |a: &str, b: &str| {
        run(&format!(
            "structures:\n  -\n    name: a\n    {}  -\n    name: b\n    {}",
            structure(&[("x", a)]),
            structure(&[("y", b)])
        ))
    };
    for (a, b, path) in [
        ("a", "number", "a → a"),
        ("list(a)", "number", "a → a"),
        ("b", "a", "a → b → a"),
        ("b", "list(list(a))", "a → b → a"),
    ] {
        let err = module(a, b).unwrap_err().to_string();
        assert!(
            err.contains(&format!("cannot require themselves: {path};")),
            "{err}"
        );
    }
    for (a, b) in [
        ("a?", "number"),
        ("list(a?)", "a"),
        ("list(a)?", "a"),
        ("b", "a?"),
    ] {
        module(a, b).unwrap_or_else(|err| panic!("{a} | {b}: {err}"));
    }
}

#[test]
fn values_that_are_too_big_are_rejected() {
    for source in [
        "repeated-list(1, 10000000000).count",
        "repeated-list(1, 1000001).count",
        "repeated-list(repeated-list(1, 100000), 100000).count",
        "2.power(2000000000)",
        "2.power(-2000000000)",
        "1.round-to(2000000000)",
    ] {
        let err = formula("number", source).unwrap_err().to_string();
        assert!(err.contains("this interpreter"), "{source}: {err}");
    }
    assert_eq!(
        formula("number", "repeated-list(1, 1000000).count").unwrap(),
        "1000000"
    );
    assert_eq!(formula("number", "1.power(1000000)").unwrap(), "1");
}
