//! Module fields: `display-name`, `version` and `access`.

use meloc_core::{execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

fn is_valid(field: &str) -> bool {
    parse_module(&format!("doctype: meloc@0.1.0/module\nname: t\n{field}\n"))
        .and_then(|module| validate_module(&module))
        .is_ok()
}

#[test]
fn display_name_is_a_free_text() {
    let module =
        parse_module("doctype: meloc@0.1.0/module\nname: t\ndisplay-name: My Módule 🍑\n").unwrap();
    validate_module(&module).unwrap();
    assert_eq!(module.display_name.as_deref(), Some("My Módule 🍑"));
    assert!(!is_valid("display-name:"));
    assert!(!is_valid("display-name:\n  - a"));
}

#[test]
fn version_is_a_complete_semantic_version() {
    for version in ["0.0.0", "1.20.3", "1.0.0-alpha.1", "1.0.0-x-y+build.01"] {
        assert!(is_valid(&format!("version: {version}")), "{version}");
    }
    for version in [
        "",
        "1",
        "1.0",
        "1.0.0.0",
        "v1.0.0",
        "01.0.0",
        "1.0.x",
        "1.0.0-",
        "1.0.0-01",
        "1.0.0+",
        "1.0.0-a..b",
    ] {
        assert!(!is_valid(&format!("version: {version}")), "{version}");
    }
}

#[test]
fn properties_are_private_unless_they_are_open() {
    let source = |access: &str| {
        format!(
            r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: base
    type: number
{access}    value: 1
derived:
  -
    name: next
    type: number
{access}    formula: base.add(1)
output:
  type: number
  formula: next.add(base)
"#
        )
    };
    for (access, visible) in [("    access: open\n", true), ("", false)] {
        let module = parse_module(&source(access)).unwrap();
        let result = execute_module(&module, &BTreeMap::new()).unwrap();
        assert_eq!(result.output.unwrap().to_text(), "3");
        assert_eq!(result.statics.contains_key("base"), visible, "{access}");
        assert_eq!(result.deriveds.contains_key("next"), visible, "{access}");
    }
    // there is only one way to declare a private property
    let err = parse_module(&source("    access: private\n")).unwrap_err();
    assert!(err.to_string().contains("already private"), "{err}");
    assert!(parse_module(&source("    access: controlled\n")).is_err());
}

#[test]
fn structures_can_be_used_anywhere_or_not_at_all() {
    let source = |type_expr: &str, formula: &str| {
        format!(
            "doctype: meloc@0.1.0/module\nname: t\nderived:\n  -\n    name: a\n    type: {type_expr}\n    formula: {formula}\nstructures:\n  -\n    name: point\n    properties:\n      -\n        name: x\n        type: number\n"
        )
    };
    for (type_expr, formula) in [
        ("point", "point(x: 1)"),
        ("number", "point(x: 1).x"),
        ("point?", "none"),
        ("number", "1"),
    ] {
        validate_module(&parse_module(&source(type_expr, formula)).unwrap())
            .unwrap_or_else(|err| panic!("{formula}: {err}"));
    }
}
