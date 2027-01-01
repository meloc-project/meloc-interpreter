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
fn every_property_can_have_a_display_name() {
    let source = |field: &str| {
        format!(
            r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
{field}    type: number?
static:
  -
    name: b
{field}    type: number
    value: 1
derived:
  -
    name: c
{field}    access: open
    type: number
    formula: if a = some then b else 0
structures:
  -
    name: point
    properties:
      -
        name: x
    {field}        type: number
output:
  type: point
  formula: point(x: 1)
"#
        )
    };
    let module = parse_module(&source("    display-name: Año 🍑\n")).unwrap();
    validate_module(&module).unwrap();
    for name in [
        &module.inputs[0].display_name,
        &module.statics[0].display_name,
        &module.derived[0].display_name,
        &module.structures[0].properties[0].display_name,
    ] {
        assert_eq!(name.as_deref(), Some("Año 🍑"));
    }
    for (field, value) in [
        ("inputs", "name: a\n    type: number?"),
        ("static", "name: a\n    type: number\n    value: 1"),
        ("derived", "name: a\n    type: number\n    formula: 1"),
        (
            "structures",
            "name: s\n    properties:\n      -\n        name: a\n        type: number\n        display-name:",
        ),
    ] {
        let end = if field == "structures" {
            ""
        } else {
            "\n    display-name:"
        };
        let err = parse_module(&format!(
            "doctype: meloc@0.1.0/module\nname: t\n{field}:\n  -\n    {value}{end}\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(err.starts_with("error[field/empty]"), "{field}: {err}");
    }
    // it is not a value that a formula can read
    assert!(!is_valid(
        "static:\n  -\n    name: a\n    type: number\n    display-name: A\n    value: 1\noutput:\n  type: text\n  formula: a.display-name"
    ));
    // the output has no name, so it has no display name
    assert!(!is_valid(
        "output:\n  type: number\n  display-name: A\n  formula: 1"
    ));
}

#[test]
fn display_names_are_those_of_all_the_options() {
    let read = |names: &str| {
        parse_module(&format!(
            "doctype: meloc@0.1.0/module\nname: t\nselects:\n  -\n    name: symbol\n    options:\n      - cross\n      - circle\n    display-names:{names}\noutput:\n  type: text\n  formula: symbol.cross.as-text\n"
        ))
        .and_then(|module| {
            let result = execute_module(&module, &BTreeMap::new())?;
            Ok((module, result))
        })
    };
    // in any order, and they do not change the text of the option
    let (module, result) = read("\n      circle: Círculo\n      cross: Cruz").unwrap();
    let names = module.selects[0].display_names.as_ref().unwrap();
    assert_eq!(names[0], ("circle".to_string(), "Círculo".to_string()));
    assert_eq!(result.output.unwrap().to_text(), "cross");
    for (names, code) in [
        ("\n      cross: Cruz", "type/missing-option"),
        (
            "\n      cross: Cruz\n      circle: Círculo\n      star: Estrella",
            "type/unknown-option",
        ),
        (
            "\n      cross: Cruz\n      circle: Círculo\n      none: Nada",
            "type/unknown-option",
        ),
        ("\n      cross: Cruz\n      circle:", "field/empty"),
        ("", "field/empty"),
        (" Cruz", "field/wrong-shape"),
    ] {
        let err = read(names).map(|_| ()).unwrap_err().to_string();
        assert!(err.starts_with(&format!("error[{code}]")), "{names}: {err}");
    }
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
fn structures_can_be_used_anywhere() {
    let source = |type_expr: &str, formula: &str| {
        format!(
            "doctype: meloc@0.1.0/module\nname: t\nderived:\n  -\n    name: a\n    access: open\n    type: {type_expr}\n    formula: {formula}\nstructures:\n  -\n    name: point\n    properties:\n      -\n        name: x\n        type: number\n"
        )
    };
    for (type_expr, formula) in [
        ("point", "point(x: 1)"),
        ("number", "point(x: 1).x"),
        ("point?", "none"),
    ] {
        validate_module(&parse_module(&source(type_expr, formula)).unwrap())
            .unwrap_or_else(|err| panic!("{formula}: {err}"));
    }
}
