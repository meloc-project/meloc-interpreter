//! Levels of formulas and types (spec §6.9): the deepest ones are an error
//! instead of exhausting the stack.

use meloc_core::{MelocDiagnostic, execute_module, parse_module};
use std::collections::BTreeMap;

fn run(type_expr: &str, formula: &str) -> Result<String, MelocDiagnostic> {
    let module = parse_module(&format!(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: {type_expr}\n  formula: {formula}\n"
    ))?;
    execute_module(&module, &BTreeMap::new()).map(|r| r.output.unwrap().to_text())
}

/// Writes `open` and `close` `levels` times around `inner`.
fn around(open: &str, inner: &str, close: &str, levels: usize) -> String {
    format!("{}{inner}{}", open.repeat(levels), close.repeat(levels))
}

#[test]
fn formulas_have_up_to_100_levels() {
    let shapes: [(&str, fn(usize) -> String); 10] = [
        ("number", |n| around("(", "1", ")", n)),
        ("number", |n| around("1.add(", "1", ")", n)),
        ("number", |n| around("", "1", ".add(1)", n)),
        ("number", |n| around("if yes then 1 else ", "2", "", n)),
        ("number", |n| around("if yes then ", "2", " else 1", n)),
        ("assertion", |n| around("not ", "yes", "", n)),
        ("assertion", |n| around("", "yes", " and yes", n)),
        ("assertion", |n| around("", "no", " or yes", n)),
        // the levels of a chain and the ones of its inputs are added
        ("number", |n| around("1.add(", "1", ").add(1)", n / 2)),
        ("text", |n| {
            format!("\"{{{}}}\"", around("(", "1", ")", n - 1))
        }),
    ];
    for (type_expr, shape) in shapes {
        run(type_expr, &shape(100)).unwrap_or_else(|err| panic!("{}: {err}", shape(3)));
        for levels in [102, 1_000, 50_000] {
            let err = run(type_expr, &shape(levels)).unwrap_err().to_string();
            assert!(err.starts_with("error[syntax/too-deep]: output"), "{err}");
        }
    }
}

/// Inferring the types of a comparison twice doubled the time at each level.
#[test]
fn nested_comparisons_are_not_slow() {
    let formula = around("(if ", "1", " > 0 then 1 else 2)", 30);
    assert_eq!(run("number", &formula).unwrap(), "1");
}

#[test]
fn types_have_up_to_100_levels() {
    let list = |n| format!("{}?", around("list(", "number", ")", n));
    run(&list(100), "none").unwrap();
    for levels in [101, 1_000, 50_000] {
        let err = run(&list(levels), "none").unwrap_err().to_string();
        assert!(err.starts_with("error[syntax/too-deep]: output"), "{err}");
        // rules read the type first
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: {}\n  rules:\n    count: 1\n  formula: none\n",
            list(levels)
        );
        let err = parse_module(&source)
            .and_then(|module| execute_module(&module, &BTreeMap::new()))
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("error[syntax/too-deep]: output"), "{err}");
    }
}

/// Copying every value for each property or item made these sizes very slow.
#[test]
fn many_values_are_shared_and_not_copied() {
    let mut source = String::from("doctype: meloc@0.1.0/module\nname: t\nstructures:\n");
    let count = 1000;
    for i in 0..count {
        let type_expr = match i {
            0 => "number".to_string(),
            _ => format!("s{}", i - 1),
        };
        source += &format!(
            "  -\n    name: s{i}\n    properties:\n      -\n        name: p\n        type: {type_expr}\n"
        );
    }
    source += "static:\n  -\n    name: many\n    type: list(number)\n    value: repeated-list(1, 50000)\nderived:\n";
    for i in 0..count {
        let value = match i {
            0 => "1".to_string(),
            _ => format!("v{}", i - 1),
        };
        source += &format!("  -\n    name: v{i}\n    type: s{i}\n    formula: s{i}(p: {value})\n");
    }
    source +=
        "  -\n    name: last\n    access: open\n    type: assertion\n    formula: v999 = some\n";
    source += "output:\n  type: number\n  formula: many.transform(it.add(1)).sum\n";
    let module = meloc_core::parse_module(&source).unwrap();
    let result = meloc_core::execute_module(&module, &Default::default()).unwrap();
    assert_eq!(result.output.unwrap().to_meloc(), "100000");
}
