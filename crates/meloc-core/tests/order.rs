//! Declaration order is free in `static` and `derived` (spec §6.7).

use meloc_core::{execute_module, parse_module};
use std::collections::BTreeMap;

/// Runs a module that returns the first property of `field`.
fn run(field: &str, properties: &[(&str, &str, &str)]) -> Result<String, String> {
    let key = if field == "static" {
        "value"
    } else {
        "formula"
    };
    let items: String = properties
        .iter()
        .map(|(name, type_expr, formula)| {
            format!("  -\n    name: {name}\n    type: {type_expr}\n    {key}: {formula}\n")
        })
        .collect();
    let (first, type_expr, _) = properties[0];
    let module = parse_module(&format!(
        "doctype: meloc@0.1.0/module\nname: t\n{field}:\n{items}output:\n  type: {type_expr}\n  formula: {first}\n"
    ))
    .unwrap();
    execute_module(&module, &BTreeMap::new())
        .map(|result| result.output.unwrap().to_text())
        .map_err(|err| err.to_string())
}

#[test]
fn properties_can_use_others_declared_later() {
    for field in ["static", "derived"] {
        for (properties, expected) in [
            (
                &[("a", "number", "b.add(1)"), ("b", "number", "1")][..],
                "2",
            ),
            (
                &[
                    ("a", "number", "b.add(c)"),
                    ("b", "number", "c.add(d)"),
                    ("c", "number", "d.add(1)"),
                    ("d", "number", "1"),
                ],
                "5",
            ),
            // wherever the property is used
            (&[("a", "text", r#""{b}""#), ("b", "number", "1")], "1"),
            (
                &[
                    ("a", "list(number)", "list(1, 2).transform(it.add(b))"),
                    ("b", "number", "1"),
                ],
                "list(2, 3)",
            ),
            (
                &[
                    ("a", "number", "if b = some then b.count else c"),
                    ("b", "text?", "none"),
                    ("c", "number", "if not d and d then 1 else 7"),
                    ("d", "assertion", "no"),
                ],
                "7",
            ),
        ] {
            assert_eq!(run(field, properties).unwrap(), expected, "{field}");
        }
    }
}

#[test]
fn cycles_are_rejected_showing_their_path() {
    for field in ["static", "derived"] {
        for (properties, path) in [
            (&[("a", "number", "a.add(1)")][..], "a → a"),
            (&[("a", "number", "b"), ("b", "number", "a")], "a → b → a"),
            (
                &[
                    ("a", "number", "b"),
                    ("b", "number", "c"),
                    ("c", "number", "if yes then 1 else b"),
                ],
                "b → c → b",
            ),
        ] {
            assert_eq!(
                run(field, properties).unwrap_err(),
                format!(
                    "error[declaration/circular-dependency]: {field} '{}': a property cannot depend on itself: {path}",
                    &path[..1]
                )
            );
        }
    }
}

#[test]
fn types_are_still_checked() {
    for field in ["static", "derived"] {
        let err = run(field, &[("a", "number", "b"), ("b", "text", "\"x\"")]).unwrap_err();
        assert!(
            err.contains("is type [text], but 'number' was expected"),
            "{err}"
        );
        let err = run(field, &[("a", "number", "missing")]).unwrap_err();
        assert!(err.contains("unknown property 'missing'"), "{err}");
    }
}

#[test]
fn statics_cannot_use_derived_properties() {
    let module = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\nstatic:\n  -\n    name: a\n    type: number\n    value: b\nderived:\n  -\n    name: b\n    type: number\n    formula: 1\n",
    )
    .unwrap();
    assert!(execute_module(&module, &BTreeMap::new()).is_err());
}
