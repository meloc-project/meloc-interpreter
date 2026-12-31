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
