//! Type checking of formulas during validation (spec §6.8).

use meloc_core::{execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

const PROPERTIES: &str = r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: nick
        type: text?
  -
    name: point
    properties:
      -
        name: x
        type: number
      -
        name: y
        type: number
static:
  -
    name: title
    access: open
    type: text
    value: "Title"
  -
    name: name
    access: open
    type: text?
    value: "Ada"
  -
    name: missing
    access: open
    type: text?
    value: none
  -
    name: is-active
    access: open
    type: assertion
    value: yes
  -
    name: numbers
    access: open
    type: list(number)
    value: list(1, 2, 3)
  -
    name: names
    access: open
    type: list(text?)
    value: list("Ada", none, "Leo")
  -
    name: full
    access: open
    type: list(number?)
    value: list(1, 2)
  -
    name: board
    access: open
    type: list(text?)
    value: repeated-list(none, 9)
  -
    name: author
    access: open
    type: person
    value: person(name: "Ada", nick: none)
  -
    name: origin
    access: open
    type: point
    value: point(x: 3, y: 4)
"#;

fn module(type_expr: &str, formula: &str) -> meloc_core::Module {
    parse_module(&format!(
        "{PROPERTIES}output:\n  type: {type_expr}\n  formula: {formula}\n"
    ))
    .unwrap()
}

fn error(type_expr: &str, formula: &str) -> String {
    match validate_module(&module(type_expr, formula)) {
        Ok(()) => panic!("should be invalid: [{type_expr}] {formula}"),
        Err(err) => err.to_string(),
    }
}

/// Valid modules must also execute: a well-typed formula never fails because
/// of its types.
#[test]
fn well_typed_formulas_validate_and_execute() {
    for (type_expr, formula, expected) in [
        ("text", "title", "Title"),
        ("text?", "title", "Title"),
        ("text?", "title.trimmed", "Title"),
        ("text?", "\"\"", "none"),
        ("number", "if name = some then name.count else 0", "3"),
        ("number", "if missing = some then missing.count else 0", "0"),
        (
            "number",
            "if name = some then (if is-active then name.count else 1) else 0",
            "3",
        ),
        (
            "text",
            "if name = some then \"{name.uppercase}\" else \"-\"",
            "ADA",
        ),
        ("list(text)?", "names.filter(it = some)", "list(Ada, Leo)"),
        ("list(text?)?", "names.filter(it != none)", "list(Ada, Leo)"),
        ("list(number)?", "numbers.filter(it > 5)", "none"),
        ("number", "names.count-filtered(it = some)", "2"),
        (
            "list(text)",
            "numbers.transform(it.as-text)",
            "list(1, 2, 3)",
        ),
        (
            "list(assertion)",
            "names.transform(it = some)",
            "list(yes, no, yes)",
        ),
        ("text?", "names.get(2)", "none"),
        ("number", "board.set(1, \"x\").count", "9"),
        ("list(number?)", "full.add(none)", "list(1, 2, none)"),
        (
            "list(number?)",
            "repeated-list(none, 2).add(1)",
            "list(none, none, 1)",
        ),
        ("list(number)", "repeated-list(0, 2)", "list(0, 0)"),
        ("list(text)?", "none", "none"),
        (
            "list(list(number?))",
            "list(full, list(1, none))",
            "list(list(1, 2), list(1, none))",
        ),
        ("text", "author.name", "Ada"),
        ("text?", "author.nick", "none"),
        // equality: the same type, optional or not, and always `none` and `some`
        ("assertion", "name = title", "no"),
        ("assertion", "title = none", "no"),
        ("assertion", "title = \"\"", "no"),
        ("assertion", "5 = some", "yes"),
        ("assertion", "none = none", "yes"),
        ("assertion", "full = numbers", "no"),
        ("assertion", "list(1, none) = list(1, 2)", "no"),
        ("assertion", "names = list(none)", "no"),
        ("assertion", "numbers = list()", "no"),
        ("number", "names.count-filtered(it = \"Ada\")", "1"),
        ("assertion", "author.nick = title", "no"),
        ("assertion", "origin = point(x: 3, y: 4)", "yes"),
    ] {
        let m = module(type_expr, formula);
        let result = execute_module(&m, &BTreeMap::new())
            .unwrap_or_else(|err| panic!("[{type_expr}] {formula}: {err}"));
        assert_eq!(result.output.unwrap().to_text(), expected, "{formula}");
    }
}

#[test]
fn badly_typed_formulas_are_rejected_during_validation() {
    for (type_expr, formula) in [
        // field type
        ("number", "title"),
        ("text", "name"),
        ("text", "title.trimmed"),
        ("text", "\"\""),
        ("list(number)", "numbers.filter(it > 1)"),
        ("list(number)", "list()"),
        ("list(text)", "title.split(\",\")"),
        ("number", "if is-active then 1 else none"),
        // optional values, even when they hold a value during execution
        ("number", "name.count"),
        ("number", "names.transform(it.count).count"),
        ("text", "names.as-text"),
        ("text", "title.add(name)"),
        ("number", "numbers.filter(it > 1).count"),
        // conditions that do not narrow
        ("number", "if name != none then name.count else 0"),
        ("number", "if some = name then name.count else 0"),
        (
            "number",
            "if title.trimmed = some then title.trimmed.count else 0",
        ),
        ("number", "if name = some then 0 else name.count"),
        (
            "number",
            "names.filter(it != none).transform(it.count).count",
        ),
        // the branch that would not run is checked too
        ("number", "if yes then 1 else title"),
        ("number", "if yes then 1 else 5.no-such-function"),
        // inputs
        ("text", "title.add(1)"),
        ("text", "title.add(none)"),
        ("number", "5.add()"),
        ("number", "5.add(1, 2)"),
        ("number", "5.add(other: 1)"),
        ("number", "5.clamp(min: 1, min: 2)"),
        ("list(number)", "numbers.add(\"4\")"),
        ("list(number)", "numbers.add(none)"),
        ("list(number)", "repeated-list(0)"),
        ("list(number)", "numbers.repeated-list(0, 2)"),
        ("person", "person(nick: \"Ada\")"),
        ("person", "person(name: none, nick: none)"),
        // operations
        ("assertion", "not 5"),
        ("assertion", "title and yes"),
        ("assertion", "title > 5"),
        ("text", "if title then \"a\" else \"b\""),
        ("list(number)?", "numbers.filter(it)"),
        ("list(number)?", "numbers.filter()"),
        // names and values
        ("number", "unknown"),
        ("assertion", "it = some"),
        ("text?", "some"),
        ("text", "\"{unknown}\""),
        ("number", "author.age"),
        ("number", "title.sum"),
        ("text", "5.with-thousand-separators"),
        ("number", "names.sum"),
        ("number", "5//round"),
    ] {
        error(type_expr, formula);
    }
}

#[test]
fn values_of_different_types_cannot_be_compared() {
    for formula in [
        "1 = \"a\"",
        "1 != \"a\"",
        "title = 5",
        "name = 5",
        "is-active = 1",
        "numbers = 1",
        "numbers = names",
        "list(1) = list(\"a\")",
        "list(list(1)) = list(1)",
        "origin = author",
        "origin.x = author.name",
        "names.get(1) = 1",
        "numbers.count-filtered(it = \"1\") = 0",
        "numbers.every(it != \"1\")",
        "(1 = 1) = 1",
        // also where it would never be calculated
        "no and 1 = \"a\"",
        "if yes then yes else 1 = \"a\"",
    ] {
        let err = error("assertion", formula);
        assert!(
            err.starts_with(
                "error[type/mismatch]: output: an equality needs two values of the same type"
            ),
            "{formula}: {err}"
        );
    }
}

#[test]
fn errors_name_the_property_and_suggest_the_check() {
    assert_eq!(
        error("number", "name.count"),
        "error[type/possibly-none]: output: 'count' is not available on [text?], which may be none; \
         check it first with 'if name = some then ... else ...'"
    );
    assert_eq!(
        error("number", "title"),
        "error[type/mismatch]: output: formula 'title' is type [text], but 'number' was expected"
    );
}

#[test]
fn errors_that_depend_on_values_are_left_to_execution() {
    for (type_expr, formula) in [("number", "1.divide(0)"), ("number", "numbers.get(10)")] {
        let m = module(type_expr, formula);
        validate_module(&m).unwrap();
        assert!(execute_module(&m, &BTreeMap::new()).is_err(), "{formula}");
    }
}

#[test]
fn deriveds_are_checked_with_the_types_of_the_others() {
    let source = |first: &str, second: &str| {
        format!(
            "{PROPERTIES}derived:\n  -\n    name: known\n    type: list(text)?\n    formula: {first}\n  -\n    name: lengths\n    type: list(number)?\n    formula: {second}\noutput:\n  type: list(number)?\n  formula: lengths\n"
        )
    };
    let lengths = "if known = some then known.transform(it.count) else none";
    let m = parse_module(&source("names.filter(it = some)", lengths)).unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "list(3, 3)");

    for (first, second) in [
        ("names", lengths),
        ("names.filter(it = some)", "known.transform(it.count)"),
        ("lengths", lengths),
    ] {
        let m = parse_module(&source(first, second)).unwrap();
        assert!(validate_module(&m).is_err(), "{first} | {second}");
    }
}

#[test]
fn omitting_an_optional_input_equals_providing_none() {
    for (type_expr, value) in [
        ("text?", "\"a\""),
        ("number?", "1"),
        ("assertion?", "yes"),
        ("list(number)?", "list(1)"),
    ] {
        let m = parse_module(&format!(
            "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: x\n    type: {type_expr}\noutput:\n  type: assertion\n  formula: x = none\n"
        ))
        .unwrap();
        let run = |raw: Option<&str>| {
            let provided = raw
                .map(|raw| ("x".to_string(), raw.to_string()))
                .into_iter()
                .collect();
            execute_module(&m, &provided)
                .unwrap()
                .output
                .unwrap()
                .to_text()
        };
        for empty in [None, Some("none"), Some("\"\""), Some("list()")] {
            assert_eq!(run(empty), "yes", "[{type_expr}] {empty:?}");
        }
        assert_eq!(run(Some(value)), "no", "[{type_expr}] {value}");
    }
}

#[test]
fn omitting_a_non_optional_input_is_an_error() {
    let m = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: x\n    type: text\noutput:\n  type: text\n  formula: x\n",
    )
    .unwrap();
    assert!(execute_module(&m, &BTreeMap::new()).is_err());
}

#[test]
fn provided_inputs_are_checked() {
    let m = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: person\n    type: text\noutput:\n  type: number\n  formula: person.count\n",
    )
    .unwrap();
    let run = |raw: &str| {
        execute_module(
            &m,
            &BTreeMap::from([("person".to_string(), raw.to_string())]),
        )
    };
    assert_eq!(run("\"Ada\"").unwrap().output.unwrap().to_text(), "3");
    for raw in ["\"\"", "none", "5", "\"a\".trimmed", "unknown"] {
        assert!(run(raw).is_err(), "{raw}");
    }
}

#[test]
fn interpolation_equals_as_text() {
    for (formula, expected) in [
        (r#""Hi, {title}!""#, "Hi, Title!"),
        (r#""{numbers.count}/{numbers.as-text}""#, "3/123"),
        (r#""{numbers.join-as-text(\", \")}""#, "1, 2, 3"),
        (r#""{is-active}""#, "yes"),
        (r#""{author.name}""#, "Ada"),
        (r#""{title.add(\"!\")}""#, "Title!"),
        (r#""{title.add(\"\}\")}""#, "Title}"),
        (r#""\{title\} \\{title}""#, r"{title} \Title"),
        (r#""{if name = some then name else \"-\"}""#, "Ada"),
        (r#"if name = some then "{name}" else "-""#, "Ada"),
        (
            r#"numbers.transform("n{it}").join-as-text(",")"#,
            "n1,n2,n3",
        ),
    ] {
        let result = execute_module(&module("text", formula), &BTreeMap::new())
            .unwrap_or_else(|err| panic!("{formula}: {err}"));
        assert_eq!(result.output.unwrap().to_text(), expected, "{formula}");
    }
}

#[test]
fn invalid_interpolations_are_rejected_during_validation() {
    for formula in [
        r#""{name}""#,
        r#""{names}""#,
        r#""{names.get(1)}""#,
        r#""{title.trimmed}""#,
        r#""{author}""#,
        r#""{none}""#,
        r#""{some}""#,
        r#""{}""#,
        r#""{title""#,
        r#""title}""#,
        r#""{title.add(\"{title}\")}""#,
    ] {
        error("text", formula);
    }
    assert_eq!(
        error("text", r#""{name}""#),
        "error[type/possibly-none]: output: '{name}' cannot be inserted into a text: it is a [text?], which may be none; \
         check it first with 'if name = some then ... else ...'"
    );
    assert_eq!(
        error("text", r#""{title.trimmed}""#),
        "error[type/possibly-none]: output: '{title.trimmed}' cannot be inserted into a text: \
         it is a [text?], which may be none because 'trimmed' returns none when the text only \
         has spaces; declare the result of 'trimmed' as a derived property and check it first \
         with 'if ... = some'"
    );
    assert!(
        error("text", r#""{title.replace(\"T\")}""#)
            .contains("because 'replace' returns none when it leaves an empty text; declare")
    );
}

#[test]
fn lists_are_not_inserted_into_texts() {
    assert_eq!(
        error("text", r#""Numbers: {numbers}""#),
        "error[type/mismatch]: output: '{numbers}' cannot be inserted into a text: it is a [list(number)]; \
         join its items with a separator, as in '{numbers.join-as-text(\\\", \\\")}', \
         or without it, as in '{numbers.as-text}'"
    );
    for formula in [
        r#""{title.as-list}""#,
        r#""{numbers.transform(it.add(1))}""#,
        r#""{if is-active then numbers else list(1)}""#,
        r#""{list(list(1), list(2))}""#,
        r#"list(numbers).transform("{it}").as-text"#,
    ] {
        let err = error("text", formula);
        assert!(err.contains("type/mismatch"), "{formula}: {err}");
        assert!(err.contains("as-text}'"), "{formula}: {err}");
    }
}

#[test]
fn optional_structure_properties_may_be_omitted() {
    let contact = |formula: &str| {
        parse_module(&format!(
            "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: contact\n  formula: {formula}\nstructures:\n  -\n    name: contact\n    properties:\n      -\n        name: nick\n        type: text?\n      -\n        name: name\n        type: text\n      -\n        name: phone\n        type: text?\n"
        ))
        .unwrap()
    };
    for formula in [
        r#"contact(name: "Ada")"#,
        r#"contact(phone: none, name: "Ada")"#,
        r#"contact(name: "Ada", nick: "")"#,
    ] {
        let result = execute_module(&contact(formula), &BTreeMap::new())
            .unwrap_or_else(|err| panic!("{formula}: {err}"));
        assert_eq!(
            result.output.unwrap().to_text(),
            "contact(nick: none, name: Ada, phone: none)",
            "{formula}"
        );
    }
    for formula in [
        r#"contact("Ada")"#,
        r#"contact(phone: "1")"#,
        "contact()",
        r#"contact(name: "Ada", mail: "a")"#,
    ] {
        assert!(validate_module(&contact(formula)).is_err(), "{formula}");
    }
    // by position, reordering the properties would silently swap their values
    for formula in [
        r#"contact(none, "Ada")"#,
        r#"contact(none, "Ada", none)"#,
        r#"contact(none, "Ada", none, none)"#,
    ] {
        let err = validate_module(&contact(formula)).unwrap_err().to_string();
        assert_eq!(
            err,
            "error[type/unnamed-input]: output: structure 'contact' needs the name of each \
             property: 'contact(nick: ..., name: ..., phone: ...)'",
            "{formula}"
        );
    }
}

#[test]
fn structures_with_only_optional_properties_may_be_empty() {
    let m = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: filters\n  formula: filters()\nstructures:\n  -\n    name: filters\n    properties:\n      -\n        name: limit\n        type: number?\n",
    )
    .unwrap();
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "filters(limit: none)");
}

#[test]
fn presence_checks_can_be_joined_with_and() {
    for (type_expr, formula, expected) in [
        (
            "number",
            "if name = some and is-active then name.count else 0",
            "3",
        ),
        (
            "number",
            "if is-active and name = some then name.count else 0",
            "3",
        ),
        (
            "number",
            "if name = some and name.count > 5 then name.count else 0",
            "0",
        ),
        (
            "number",
            "if missing = some and missing.count > 0 then 1 else 0",
            "0",
        ),
        (
            "number",
            "if (name = some and is-active) and name.count = 3 then name.count else 0",
            "3",
        ),
        (
            "text",
            "if name = some and title.count > 1 then \"{name}\" else \"\\{\\}\"",
            "\"Ada\"",
        ),
        ("assertion", "missing = some and missing.count > 0", "no"),
        ("assertion", "name = some and name.count > 0", "yes"),
        (
            "list(text)?",
            "names.filter(it = some and it.count > 2)",
            "list(\"Ada\", \"Leo\")",
        ),
        (
            "number",
            "names.count-filtered(it = some and it.count > 2)",
            "2",
        ),
        (
            "list(number)",
            "names.transform(if it = some then it.count else 0)",
            "list(3, 0, 3)",
        ),
    ] {
        let result = execute_module(&module(type_expr, formula), &BTreeMap::new());
        assert_eq!(
            result.expect(formula).output.unwrap().to_meloc(),
            expected,
            "{formula}"
        );
    }

    for (type_expr, formula) in [
        // the right side cannot be used before the check
        ("assertion", "name.count > 0 and name = some"),
        // `or` and `not` guarantee nothing
        (
            "number",
            "if name = some or is-active then name.count else 0",
        ),
        ("assertion", "name = some or name.count > 0"),
        (
            "number",
            "if not (name = some and is-active) then name.count else 0",
        ),
        (
            "number",
            "if (name = some or is-active) and is-active then name.count else 0",
        ),
        // another condition may be the one that failed
        (
            "number",
            "if name = some and is-active then 1 else name.count",
        ),
        ("list(text)?", "names.filter(it = some or is-active)"),
    ] {
        let err = error(type_expr, formula);
        assert!(
            err.starts_with("error[type/possibly-none]"),
            "{formula}: {err}"
        );
    }
}

const ORDER: &str = r#"doctype: meloc@0.1.0/module
name: t

structures:
  -
    name: owner
    properties:
      -
        name: phone
        type: text?
  -
    name: item
    properties:
      -
        name: name
        type: text
      -
        name: note
        type: text?
      -
        name: owner
        type: owner?

static:
  -
    name: pen
    access: open
    type: item
    value: item(name: "Pen", note: "blue", owner: owner(phone: "555"))
  -
    name: gift
    access: open
    type: item?
    value: item(name: "Cap")
  -
    name: items
    access: open
    type: list(item)
    value: list(pen, item(name: "Cap"))
  -
    name: gifts
    access: open
    type: list(item?)
    value: list(pen, none, item(name: "Cap"))

"#;

fn order(type_expr: &str, formula: &str) -> Result<String, String> {
    let source = format!("{ORDER}output:\n  type: {type_expr}\n  formula: {formula}\n");
    let module = parse_module(&source).map_err(|err| err.to_string())?;
    execute_module(&module, &BTreeMap::new())
        .map(|result| result.output.unwrap().to_text())
        .map_err(|err| err.to_string())
}

#[test]
fn optional_properties_of_structures_can_be_checked() {
    for (type_expr, formula, expected) in [
        (
            "number",
            "if pen.note = some then pen.note.count else 0",
            "4",
        ),
        (
            "list(text)",
            "items.transform(if it.note = some then \"{it.name} ({it.note})\" else it.name)",
            "list(Pen (blue), Cap)",
        ),
        (
            "list(number)",
            "items.transform(if it.note = some and it.note.count > 2 then it.note.count else 0)",
            "list(4, 0)",
        ),
        // each level is checked before reading the next one
        (
            "number",
            "if pen.owner = some and pen.owner.phone = some then pen.owner.phone.count else 0",
            "3",
        ),
        ("text", "if gift = some then gift.name else \"-\"", "Cap"),
        (
            "list(text)",
            "gifts.transform(if it = some and it.note = some then it.note else \"-\")",
            "list(blue, -, -)",
        ),
        // an inner `it` does not lose what is known about other properties
        (
            "list(number)",
            "if pen.note = some then items.transform(pen.note.count) else list(0)",
            "list(4, 4)",
        ),
    ] {
        assert_eq!(
            order(type_expr, formula).as_deref(),
            Ok(expected),
            "{formula}"
        );
    }
}

#[test]
fn other_checks_of_structures_do_not_narrow() {
    for (type_expr, formula) in [
        ("number", "pen.note.count"),
        ("number", "if pen.note != none then pen.note.count else 0"),
        ("number", "if pen.note = some then 0 else pen.note.count"),
        // the check belongs to another value
        ("number", "if gift = some then pen.note.count else 0"),
        (
            "number",
            "if pen.note = some then items.get(1).note.count else 0",
        ),
        (
            "number",
            "if items.get(1).note = some then items.get(1).note.count else 0",
        ),
        (
            "list(list(number))",
            "items.transform(if it.note = some then items.transform(it.note.count) else list(0))",
        ),
        // attributes are not properties
        (
            "number",
            "if pen.name.trimmed = some then pen.name.trimmed.count else 0",
        ),
        // the optional structure itself has not been checked
        ("number", "if pen.owner.phone = some then 1 else 0"),
        // `filter` only changes the type of its own items
        (
            "list(number)?",
            "if items.filter(it.note = some) = some then items.filter(it.note = some).transform(it.note.count) else none",
        ),
    ] {
        let result = order(type_expr, formula);
        assert!(result.is_err(), "{formula}: {result:?}");
    }
    let error = order("number", "pen.note.count").unwrap_err();
    assert!(error.contains("if pen.note = some then"), "{error}");
}

#[test]
fn errors_suggest_the_condition_that_narrows_the_type() {
    let check = |type_expr: &str, formula: &str| {
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: title\n    type: text?\n  -\n    name: other\n    type: text?\nderived:\n  -\n    name: both\n    access: open\n    type: assertion\n    formula: title = some and other = some\noutput:\n  type: {type_expr}\n  formula: {formula}\n"
        );
        validate_module(&parse_module(&source).unwrap()).map_err(|err| err.to_string())
    };
    const SAME: &str = "write it as 'if title = some then ... else ...'";
    const SWAP: &str = "write it as 'if title = some then ... else ...', swapping";

    for formula in [
        "if title = none then \"x\" else title",
        "if none = title then \"x\" else title",
        "if title = \"\" then \"x\" else title",
        "if title != some then \"x\" else title",
        "if not title = some then \"x\" else title",
        "\"a\".add(if title = none then \"x\" else title)",
    ] {
        let err = check("text", formula).unwrap_err();
        assert!(err.contains(SWAP), "{formula}: {err}");
    }
    for formula in [
        "if title != none then title else \"x\"",
        "if some = title then title else \"x\"",
        "if not title = none then title else \"x\"",
    ] {
        let err = check("text", formula).unwrap_err();
        assert!(err.contains(SAME), "{formula}: {err}");
        assert!(!err.contains(SWAP), "{formula}: {err}");
    }
    // what the errors suggest is valid
    check("text", "if title = some then title else \"x\"").unwrap();
    // it is not suggested when it would not solve the error
    for formula in [
        "if title = none then \"x\" else other",
        "if title = none then title else \"x\"",
        "if title = none then other else title",
        "if title = other then title else \"x\"",
    ] {
        let err = check("text", formula).unwrap_err();
        assert!(!err.contains("write it as"), "{formula}: {err}");
    }
}
