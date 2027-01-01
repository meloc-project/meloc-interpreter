//! Selects: named enumerations (spec §4.9).

use meloc_core::{ErrorCode, MelocDiagnostic, execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

const PLAYER: &str = r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
  -
    name: color
    options:
      - x
      - red
structures:
  -
    name: move
    properties:
      -
        name: by
        type: player
inputs:
  -
    name: current
    type: player?
static:
  -
    name: first
    access: open
    type: player
    value: player.x
  -
    name: board
    access: open
    type: list(player?)
    value: list(player.x, none, player.o, player.x)
  -
    name: opening
    access: open
    type: move
    value: move(by: player.o)
  -
    name: paint
    access: open
    type: color
    value: color.red
derived:
  -
    name: is-known
    access: open
    type: assertion
    formula: current = some
"#;

fn run(type_expr: &str, formula: &str, current: Option<&str>) -> Result<String, MelocDiagnostic> {
    let module = parse_module(&format!(
        "{PLAYER}output:\n  type: {type_expr}\n  formula: {formula}\n"
    ))?;
    let provided = current
        .map(|raw| ("current".to_string(), raw.to_string()))
        .into_iter()
        .collect();
    execute_module(&module, &provided).map(|r| r.output.unwrap().to_meloc())
}

#[test]
fn options_are_values() {
    for (type_expr, formula, expected) in [
        ("player", "player.x", "player.x"),
        ("player?", "current", "none"),
        (
            "player",
            "if current = some then current else first",
            "player.x",
        ),
        ("assertion", "first = player.x", "yes"),
        ("assertion", "first = player.o", "no"),
        ("assertion", "first != player.o", "yes"),
        ("assertion", "first = some", "yes"),
        ("player", "opening.by", "player.o"),
        ("assertion", "move(by: player.o) = opening", "yes"),
        ("number", "board.count-filtered(it = first)", "2"),
        (
            "list(player)?",
            "board.filter(it = some)",
            "list(player.x, player.o, player.x)",
        ),
        ("text", "first.as-text", "\"x\""),
        ("text", "\"Turn: {player.o}\"", "\"Turn: o\""),
        (
            "text",
            "list(player.x, player.o).join-as-text(\"-\")",
            "\"x-o\"",
        ),
    ] {
        let result = run(type_expr, formula, None).unwrap_or_else(|err| panic!("{formula}: {err}"));
        assert_eq!(result, expected, "{formula}");
    }
}

#[test]
fn options_can_be_provided_as_inputs() {
    assert_eq!(
        run("player?", "current", Some("player.o")).unwrap(),
        "player.o"
    );
    assert_eq!(run("player?", "current", Some("none")).unwrap(), "none");
    for raw in ["player.z", "color.x", "\"x\"", "x", "player"] {
        assert!(run("player?", "current", Some(raw)).is_err(), "{raw}");
    }
}

#[test]
fn incorrect_uses_are_rejected() {
    for (type_expr, formula, message) in [
        ("player", "player.z", "available options: x, o"),
        // options are only compared with options of the same select
        (
            "assertion",
            "player.x = color.x",
            "but found [player] and [color]",
        ),
        (
            "assertion",
            "first = \"x\"",
            "write an option of the select, such as 'player.x'",
        ),
        (
            "player",
            "player",
            "use one of its options, such as 'player.x'",
        ),
        (
            "player",
            "color.x",
            "is type [color], but 'player' was expected",
        ),
        (
            "text",
            "player.x",
            "is type [player], but 'text' was expected",
        ),
        ("text", "first.o", "unknown select property or function 'o'"),
        ("text", "current.as-text", "which may be none"),
        (
            "list(player)",
            "list(player.x, color.x)",
            "must have the same type, found [player], [color]",
        ),
        ("player", "player.x()", "has no option"),
    ] {
        let err = run(type_expr, formula, None).unwrap_err().to_string();
        assert!(err.contains(message), "{formula}: {err}");
    }
}

#[test]
fn incorrect_declarations_are_rejected() {
    let is_valid = |selects: &str, rest: &str| {
        parse_module(&format!(
            "doctype: meloc@0.1.0/module\nname: t\nselects:\n{selects}{rest}"
        ))
        .and_then(|module| validate_module(&module))
        // what nothing uses is only found when the rest is correct
        .map_or_else(|err| err.code == ErrorCode::DeclarationUnused, |()| true)
    };
    let select = |name: &str, option: &str| {
        format!("  -\n    name: {name}\n    options:\n      - {option}\n")
    };
    assert!(is_valid(&select("player", "x"), ""));
    for (name, option) in [
        ("Player", "x"),
        ("list", "x"),
        ("number", "x"),
        ("some", "x"),
        ("player", "X"),
        ("player", "none"),
        ("player", "x\n      - x"),
    ] {
        assert!(!is_valid(&select(name, option), ""), "{name}: {option}");
    }
    let twice = select("player", "x").repeat(2);
    assert!(!is_valid(&twice, ""));
    assert!(!is_valid("  -\n    name: player\n", ""));
    assert!(!is_valid("  -\n    name: player\n    options: x\n", ""));
    for rest in [
        "static:\n  -\n    name: player\n    type: number\n    value: 1\n",
        "inputs:\n  -\n    name: player\n    type: number\n",
        "derived:\n  -\n    name: player\n    type: number\n    formula: 1\n",
        "structures:\n  -\n    name: player\n    properties:\n      -\n        name: a\n        type: number\n",
        "inputs:\n  -\n    name: a\n    type: player\n    rules:\n      count: 1\n",
        "inputs:\n  -\n    name: a\n    type: other\n",
    ] {
        assert!(!is_valid(&select("player", "x"), rest), "{rest}");
    }
}

#[test]
fn selects_are_exposed_by_the_library() {
    let module = parse_module(&format!(
        "{PLAYER}output:\n  type: player\n  formula: first\n"
    ))
    .unwrap();
    assert_eq!(module.selects[0].options, ["x", "o"]);
    let result = execute_module(&module, &BTreeMap::new()).unwrap();
    assert_eq!(result.statics["first"].to_meloc(), "player.x");
}

#[test]
fn options_can_be_reserved_words_except_none() {
    const WORDS: [&str; 12] = [
        "accumulated",
        "and",
        "else",
        "if",
        "it",
        "no",
        "not",
        "or",
        "outer-it",
        "some",
        "then",
        "yes",
    ];
    let options: String = WORDS.map(|word| format!("      - {word}\n")).concat();
    let results: String = WORDS
        .map(|word| format!("        {word}: \"{word}!\"\n"))
        .concat();
    let run = |type_expr: &str, formula: &str, a: &str| {
        let source = format!(
            r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: x
    options:
{options}inputs:
  -
    name: a
    type: x?
derived:
  -
    name: result
    access: open
    type: text
    result-by-option:
      property: a
      results:
        none: "empty"
{results}output:
  type: {type_expr}
  formula: {formula}
"#
        );
        let inputs = BTreeMap::from([("a".to_string(), a.to_string())]);
        execute_module(&parse_module(&source).unwrap(), &inputs)
            .map(|result| result.output.unwrap().to_meloc())
    };
    for word in WORDS {
        let option = format!("x.{word}");
        for (type_expr, formula, expected) in [
            ("x?", "a".to_string(), option.clone()),
            ("text", format!("{option}.as-text"), format!("\"{word}\"")),
            ("text", "result".to_string(), format!("\"{word}!\"")),
            (
                "number",
                format!("if not a = {option} or no then 1 else 2"),
                "2".to_string(),
            ),
            (
                "assertion",
                format!("a = {option} and yes"),
                "yes".to_string(),
            ),
            (
                "number",
                format!("list({option}).count-filtered(it = {option})"),
                "1".to_string(),
            ),
        ] {
            assert_eq!(
                run(type_expr, &formula, &option).as_deref(),
                Ok(expected.as_str()),
                "{formula}"
            );
        }
    }
    assert_eq!(run("text", "result", "none").as_deref(), Ok("\"empty\""));
    // without the name of the select, they keep their meaning
    let err = run("number", "if a = no then 1 else 2", "x.no").unwrap_err();
    assert_eq!(err.code.to_string(), "type/mismatch");

    let source = "doctype: meloc@0.1.0/module\nname: t\nselects:\n  -\n    name: x\n    options:\n      - none\noutput:\n  type: number\n  formula: 1\n";
    let err = validate_module(&parse_module(source).unwrap()).unwrap_err();
    assert_eq!(err.code.to_string(), "name/reserved");
}
