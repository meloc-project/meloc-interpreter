//! `highest`, `lowest`, `contains`, sorting and `accumulate` (spec §5.5, §6.4).

use meloc_core::{execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

const PROPERTIES: &str = r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
structures:
  -
    name: line
    properties:
      -
        name: code
        type: text
      -
        name: price
        type: number
      -
        name: note
        type: text?
  -
    name: progress
    properties:
      -
        name: total
        type: number
      -
        name: notes
        type: list(text)?
static:
  -
    name: lines
    access: open
    type: list(line)
    value:
      > list(
      >   line(code: "A", price: 5, note: "gift"), line(code: "B", price: 9), line(code: "C", price: 5, note: "fragile"), line(code: "D", price: 1)
      > )
  -
    name: nothing
    access: open
    type: text?
    value: none
  -
    name: board
    access: open
    type: list(player?)
    value: repeated-list(none, 3)
  -
    name: start
    access: open
    type: progress
    value: progress(total: 0)
output:
  type: "#;

/// The output of a formula, or the code of its error and whether it was
/// detected during validation.
fn run(type_expr: &str, formula: &str) -> Result<String, (String, bool)> {
    let module = parse_module(&format!("{PROPERTIES}{type_expr}\n  formula: {formula}\n")).unwrap();
    if let Err(error) = validate_module(&module) {
        return Err((error.code.to_string(), true));
    }
    match execute_module(&module, &BTreeMap::new()) {
        Ok(result) => Ok(result.output.unwrap().to_meloc()),
        Err(error) => Err((error.code.to_string(), false)),
    }
}

#[test]
fn valid_formulas() {
    for (type_expr, formula, expected) in [
        ("number", "list(3, 9, 2).highest", "9"),
        ("number", "list(3, -9, 2.5).lowest", "-9"),
        ("number", "list(4).lowest", "4"),
        ("number", "lines.transform(it.price).highest", "9"),
        ("assertion", "list(1, 2).contains(2)", "yes"),
        ("assertion", "list(1, 2).contains(item: 5)", "no"),
        ("assertion", "list(1, none).contains(none)", "yes"),
        ("assertion", "board.contains(player.x)", "no"),
        (
            "assertion",
            "list(list(1), list(2)).contains(list(2))",
            "yes",
        ),
        // the input of `contains` sees the `it` of the enclosing call
        (
            "list(number)?",
            "list(1, 2, 3).filter(list(2, 3, 4).contains(it))",
            "list(2, 3)",
        ),
        (
            "list(number)",
            "list(3, 9, 2).sort-ascending(it)",
            "list(2, 3, 9)",
        ),
        (
            "list(number)",
            "list(3, 9, 2).sort-descending(it)",
            "list(9, 3, 2)",
        ),
        (
            "list(text)",
            r#"list("b", "c", "a").sort-ascending(it)"#,
            r#"list("a", "b", "c")"#,
        ),
        (
            "text",
            "lines.sort-descending(it.code).transform(it.code).as-text",
            "\"DCBA\"",
        ),
        // ties keep their order in both directions
        (
            "text",
            "lines.sort-ascending(it.price).transform(it.code).as-text",
            "\"DACB\"",
        ),
        (
            "text",
            "lines.sort-descending(it.price).transform(it.code).as-text",
            "\"BACD\"",
        ),
        (
            "number",
            "list(0.9, 0.9).accumulate(100, accumulated.multiply(it))",
            "81",
        ),
        (
            "number",
            "list(1, 2).accumulate(step: accumulated.add(it), start: 1)",
            "4",
        ),
        (
            "text",
            r#"list("a", "b").accumulate(">", "{accumulated}{it}")"#,
            "\">ab\"",
        ),
        // a declared type lets the result start as none
        (
            "text?",
            r#"list("a", "b").accumulate(nothing, if accumulated = some then accumulated.add(it) else it)"#,
            "\"ab\"",
        ),
        (
            "list(player?)",
            "list(1, 3).accumulate(board, accumulated.set(it, player.o))",
            "list(player.o, none, player.o)",
        ),
        (
            "progress",
            "lines.accumulate(progress(total: 0), progress(total: accumulated.total.add(it.price), notes: if it.note = some then if accumulated.notes = some then accumulated.notes.add(it.note) else list(it.note) else accumulated.notes))",
            r#"progress(total: 20, notes: list("gift", "fragile"))"#,
        ),
        // `accumulated` is visible in the it expressions of the step, and an
        // inner `accumulate` introduces its own
        (
            "number",
            "list(1, 2).accumulate(1, list(5, 6).transform(it.add(accumulated)).sum)",
            "37",
        ),
        (
            "number",
            "list(2, 3).accumulate(1, list(10, 20).accumulate(accumulated, accumulated.add(it)).multiply(it))",
            "276",
        ),
    ] {
        assert_eq!(
            run(type_expr, formula).as_deref(),
            Ok(expected),
            "formula: {formula}"
        );
    }
}

#[test]
fn invalid_formulas_are_rejected_during_validation() {
    for (type_expr, formula, code) in [
        ("number", r#"list("a").highest"#, "type/mismatch"),
        ("number", "list(1, none).lowest", "type/mismatch"),
        ("number", "list(1).highest()", "type/unexpected-parentheses"),
        ("number", "list().highest", "type/unknown-member"),
        ("assertion", r#"list(1).contains("a")"#, "type/mismatch"),
        ("assertion", "list(1).contains(none)", "type/mismatch"),
        (
            "list(assertion)",
            "list(yes, no).sort-ascending(it)",
            "type/mismatch",
        ),
        (
            "list(text?)",
            r#"list("b", none).sort-ascending(it)"#,
            "type/possibly-none",
        ),
        (
            "list(number?)",
            "list(1, none).sort-descending(it)",
            "type/possibly-none",
        ),
        (
            "list(line)",
            "lines.sort-ascending",
            "type/missing-parentheses",
        ),
        ("number", "list(1).accumulate(1)", "type/missing-input"),
        (
            "number",
            "list(1).accumulate(step: accumulated)",
            "type/missing-input",
        ),
        (
            "number",
            "list(1).accumulate(1, it, 3)",
            "type/too-many-inputs",
        ),
        (
            "number",
            "list(1).accumulate(from: 1, step: it)",
            "type/unknown-input",
        ),
        ("number", r#"list(1).accumulate(1, "a")"#, "type/mismatch"),
        (
            "number",
            "list(1, none).accumulate(1, it)",
            "type/possibly-none",
        ),
        ("number?", "list(1).accumulate(none, it)", "type/mismatch"),
        (
            "list(player?)",
            "list(1).accumulate(repeated-list(none, 3), accumulated.set(it, player.o))",
            "type/mismatch",
        ),
        ("number", "list(1).accumulate(some, it)", "type/not-a-value"),
        ("number", "accumulated", "type/it-not-available"),
        (
            "number",
            "list(1).accumulate(accumulated, it)",
            "type/it-not-available",
        ),
        (
            "number",
            "list(1).accumulate(it, it)",
            "type/it-not-available",
        ),
        (
            "list(number)",
            "list(1).transform(accumulated)",
            "type/it-not-available",
        ),
        // what is known about the outer `accumulated` is not valid inside
        (
            "text?",
            "list(1).accumulate(nothing, if accumulated = some then list(1).accumulate(nothing, accumulated.uppercase) else none)",
            "type/possibly-none",
        ),
    ] {
        assert_eq!(
            run(type_expr, formula),
            Err((code.to_string(), true)),
            "formula: {formula}"
        );
    }
}

#[test]
fn accumulated_is_a_reserved_word() {
    let source = "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: accumulated\n    type: number\n";
    let error = parse_module(source)
        .and_then(|module| validate_module(&module))
        .unwrap_err();
    assert_eq!(error.code.to_string(), "name/reserved");
}

#[test]
fn results_that_grow_too_much_are_rejected() {
    for (type_expr, formula) in [
        (
            "number",
            "repeated-list(2, 60).accumulate(2, accumulated.multiply(accumulated))",
        ),
        (
            "number",
            "repeated-list(2, 60).accumulate(0.5, accumulated.multiply(accumulated))",
        ),
        (
            "text",
            r#"repeated-list(1, 60).accumulate("ab", accumulated.add(accumulated))"#,
        ),
        (
            "text",
            r#"repeated-list(1, 60).accumulate("ab", "{accumulated}{accumulated}")"#,
        ),
        (
            "text?",
            r#"repeated-list(1, 60).accumulate(nothing, if accumulated = some then accumulated.replace("a", accumulated) else "aa")"#,
        ),
        (
            "text",
            "repeated-list(1, 60).accumulate(\"ab\", accumulated.as-list.join-as-text(accumulated))",
        ),
        (
            "list(number)",
            "repeated-list(1, 60).accumulate(list(1), accumulated.join(accumulated))",
        ),
        (
            "list(list(number))",
            "repeated-list(1, 9).transform(repeated-list(1, 200000))",
        ),
    ] {
        assert_eq!(
            run(type_expr, formula),
            Err(("value/limit-exceeded".to_string(), false)),
            "formula: {formula}"
        );
    }
}
