//! One example of every error code of the specification (Appendix B).

use meloc_core::{ErrorCode, MelocDiagnostic, execute_module, parse_module, parse_module_bytes};

type Example = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Code, module and provided inputs.
const EXAMPLES: &[Example] = &[
    (
        "format/invalid-document",
        r#"doctype: meloc@0.1.0/module
name: t
output:
	type: number
"#,
        &[],
    ),
    (
        "format/duplicate-key",
        r#"doctype: meloc@0.1.0/module
name: t
name: t
"#,
        &[],
    ),
    (
        "format/not-a-dictionary",
        r#"- a
"#,
        &[],
    ),
    (
        "field/missing",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
"#,
        &[],
    ),
    (
        "field/unknown",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: text?
    default-value: none
"#,
        &[],
    ),
    (
        "field/empty",
        r#"doctype: meloc@0.1.0/module
name: t
display-name:
"#,
        &[],
    ),
    (
        "field/incompatible",
        r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
static:
  -
    name: turn
    type: player
    value: player.x
derived:
  -
    name: a
    type: number
    formula: 1
    result-by-option:
      property: turn
      results:
        x: 1
        o: 2
"#,
        &[],
    ),
    (
        "type/missing-option",
        r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
static:
  -
    name: turn
    type: player
    value: player.x
derived:
  -
    name: a
    type: number
    result-by-option:
      property: turn
      results:
        x: 1
"#,
        &[],
    ),
    (
        "field/wrong-shape",
        r#"doctype: meloc@0.1.0/module
name: t
inputs: age
"#,
        &[],
    ),
    (
        "field/invalid-option",
        r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: a
    type: number
    value: 1
    access: hidden
"#,
        &[],
    ),
    (
        "field/doctype-not-first",
        r#"name: t
doctype: meloc@0.1.0/module
"#,
        &[],
    ),
    (
        "version/invalid-doctype",
        r#"doctype: meloc@0.1/module
name: t
"#,
        &[],
    ),
    (
        "version/invalid-version",
        r#"doctype: meloc@0.1.0/module
name: t
version: 1.0
"#,
        &[],
    ),
    (
        "version/unsupported",
        r#"doctype: meloc@9.0.0/module
name: t
"#,
        &[],
    ),
    (
        "name/invalid",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: MaxValue
    type: number?
"#,
        &[],
    ),
    (
        "name/reserved",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: none
    type: number?
"#,
        &[],
    ),
    (
        "name/duplicate",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number?
  -
    name: age
    type: number?
"#,
        &[],
    ),
    (
        "declaration/invalid-type",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: list(text
"#,
        &[],
    ),
    (
        "declaration/unknown-type",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: string
"#,
        &[],
    ),
    (
        "declaration/unknown-rule",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: number?
    rules:
      count: 1
"#,
        &[],
    ),
    (
        "declaration/invalid-rule-value",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: text?
    rules:
      max-count: 0
"#,
        &[],
    ),
    (
        "declaration/incompatible-rules",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: number?
    rules:
      min-value: 9
      max-value: 1
"#,
        &[],
    ),
    (
        "declaration/circular-dependency",
        r#"doctype: meloc@0.1.0/module
name: t
derived:
  -
    name: a
    type: number
    formula: b
  -
    name: b
    type: number
    formula: a
"#,
        &[],
    ),
    (
        "declaration/endless-structure",
        r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: boss
        type: person
"#,
        &[],
    ),
    (
        "declaration/unused",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number?
"#,
        &[],
    ),
    (
        "syntax/unexpected-end",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 1.add(2
"#,
        &[],
    ),
    (
        "syntax/unexpected-token",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 1 + 1
"#,
        &[],
    ),
    (
        "syntax/unterminated-text",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: text
  formula: "hello
"#,
        &[],
    ),
    (
        "syntax/unknown-escape",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: text
  formula: "a\tb"
"#,
        &[],
    ),
    (
        "syntax/invalid-interpolation",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: text
  formula: "Hello, {}"
"#,
        &[],
    ),
    (
        "syntax/ambiguous-operation",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: assertion
  formula: 1 = 1 = 1
"#,
        &[],
    ),
    (
        "syntax/mixed-inputs",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.clamp(1, max: 3)
"#,
        &[],
    ),
    (
        "syntax/too-deep",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: (((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((1)))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))
"#,
        &[],
    ),
    (
        "type/mismatch",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.add("3")
"#,
        &[],
    ),
    (
        "type/possibly-none",
        r#"doctype: meloc@0.1.0/module
name: t
static:
  -
    name: title
    type: text?
    value: none
output:
  type: number
  formula: title.count
"#,
        &[],
    ),
    (
        "type/mixed-types",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: list(number)
  formula: list(1, "a")
"#,
        &[],
    ),
    (
        "type/no-text-form",
        r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
output:
  type: text
  formula: "By {list(person(name: \"Ada\"))}"
"#,
        &[],
    ),
    (
        "type/not-a-value",
        r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
output:
  type: player
  formula: player
"#,
        &[],
    ),
    (
        "type/unknown-property",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: totl
"#,
        &[],
    ),
    (
        "type/unknown-member",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: text
  formula: 5.uppercase
"#,
        &[],
    ),
    (
        "type/unknown-option",
        r#"doctype: meloc@0.1.0/module
name: t
selects:
  -
    name: player
    options:
      - x
      - o
output:
  type: player
  formula: player.z
"#,
        &[],
    ),
    (
        "type/unknown-constructor",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: persn("Ada")
"#,
        &[],
    ),
    (
        "type/it-not-available",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: it.count
"#,
        &[],
    ),
    (
        "type/compared-with-itself",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: list(1, 2).count-filtered(it = it)
"#,
        &[],
    ),
    (
        "type/missing-input",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.clamp(1)
"#,
        &[],
    ),
    (
        "type/unknown-input",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.add(value: 3)
"#,
        &[],
    ),
    (
        "type/repeated-input",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.clamp(min: 1, min: 2)
"#,
        &[],
    ),
    (
        "type/unnamed-input",
        r#"doctype: meloc@0.1.0/module
name: t
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
output:
  type: person
  formula: person("Ada")
"#,
        &[],
    ),
    (
        "type/too-many-inputs",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.add(1, 2)
"#,
        &[],
    ),
    (
        "type/missing-parentheses",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.add
"#,
        &[],
    ),
    (
        "type/unexpected-parentheses",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.round()
"#,
        &[],
    ),
    (
        "input/missing",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number
    rules:
      min-value: 0
output:
  type: number
  formula: age
"#,
        &[],
    ),
    (
        "input/unknown",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number
    rules:
      min-value: 0
output:
  type: number
  formula: age
"#,
        &[("age", r#"5"#), ("agee", r#"5"#)],
    ),
    (
        "input/invalid-value",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number
    rules:
      min-value: 0
output:
  type: number
  formula: age
"#,
        &[("age", r#"5.add("#)],
    ),
    (
        "input/type-mismatch",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number
    rules:
      min-value: 0
output:
  type: number
  formula: age
"#,
        &[("age", r#""five""#)],
    ),
    (
        "value/rule-not-met",
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: age
    type: number
    rules:
      min-value: 0
output:
  type: number
  formula: age
"#,
        &[("age", r#"-1"#)],
    ),
    (
        "value/division-by-zero",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 1.divide(0)
"#,
        &[],
    ),
    (
        "value/not-whole",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 2.power(0.5)
"#,
        &[],
    ),
    (
        "value/out-of-range",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 5.clamp(3, 1)
"#,
        &[],
    ),
    (
        "value/position-not-found",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: list(1, 2).get(3)
"#,
        &[],
    ),
    (
        "value/no-exact-root",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 2.root(2)
"#,
        &[],
    ),
    (
        "value/limit-exceeded",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: list(number)
  formula: repeated-list(1, 9000000)
"#,
        &[],
    ),
    (
        "test/not-passed",
        r#"doctype: meloc@0.1.0/module
name: t
output:
  type: number
  formula: 1.add(1)
tests:
  -
    expected-output: 3
"#,
        &[],
    ),
];

/// Codes that only the console returns; `meloc-cli` tests them.
const CONSOLE: &[&str] = &["format/file-name-mismatch", "input/repeated"];

fn run(source: &str, inputs: &[(&str, &str)]) -> Result<(), MelocDiagnostic> {
    let provided = inputs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    execute_module(&parse_module(source)?, &provided).map(|_| ())
}

#[test]
fn every_example_returns_its_code_and_place() {
    for (code, source, inputs) in EXAMPLES {
        let err = run(source, inputs).expect_err(code);
        assert_eq!(err.code.as_str(), *code, "{err}");
        assert!(err.place.is_some(), "{code}: {err}");
        assert!(err.to_string().starts_with(&format!("error[{code}]: ")));
    }
}

#[test]
fn every_code_has_an_example() {
    for code in ErrorCode::ALL {
        let code = code.as_str();
        assert!(
            EXAMPLES.iter().any(|(example, ..)| *example == code)
                || CONSOLE.contains(&code)
                || code == "format/invalid-encoding",
            "{code}"
        );
    }
}

#[test]
fn documents_must_be_utf8() {
    let err = parse_module_bytes(b"doctype: \xff\n").unwrap_err();
    assert_eq!(err.code, ErrorCode::FormatInvalidEncoding);
}

#[test]
fn elements_without_a_valid_name_are_located_by_position() {
    let source = |body: &str| format!("doctype: meloc@0.1.0/module\nname: t\n{body}");
    for (body, place) in [
        (
            "inputs:\n  -\n    name: a\n    type: text?\n  -\n    type: text\n",
            "inputs, item 2",
        ),
        (
            "inputs:\n  -\n    name: a\n    type: text?\n  -\n    name: b\n",
            "input 'b'",
        ),
        (
            "inputs:\n  -\n    name: a\n    type: text?\n  -\n    name: B\n    type: text\n",
            "inputs, item 2",
        ),
        (
            "selects:\n  -\n    name: p\n    options:\n      - a\n      - a\n",
            "select 'p': options, item 2",
        ),
        (
            "structures:\n  -\n    name: p\n    properties:\n      -\n        name: x\n        type: foo\n",
            "structure 'p': property 'x'",
        ),
        (
            "structures:\n  -\n    name: p\n    properties:\n      -\n        type: text\n",
            "structure 'p': properties, item 1",
        ),
        ("version: 1\n", "module"),
    ] {
        let err = run(&source(body), &[]).unwrap_err();
        assert_eq!(err.place.as_deref(), Some(place), "{err}");
    }
}

#[test]
fn format_errors_say_the_line_once() {
    let err = run(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n\ttype: number\n",
        &[],
    )
    .unwrap_err();
    assert_eq!(err.span.as_ref().unwrap().line, Some(4));
    assert!(!err.message.contains("line"), "{err}");
}

#[test]
fn powers_of_zero_and_one_never_fail_by_size() {
    let run = |formula: &str| {
        let source = format!(
            "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: number\n  formula: {formula}\n"
        );
        execute_module(&parse_module(&source).unwrap(), &Default::default())
            .map(|result| result.output.unwrap().to_text())
            .map_err(|err| err.code)
    };
    assert_eq!(run("0.power(-1)"), Err(ErrorCode::ValueDivisionByZero));
    for (formula, expected) in [
        ("0.power(0)", "1"),
        ("0.power(9000000000)", "0"),
        ("1.power(-9000000000)", "1"),
        ("(-1).power(9000000001)", "-1"),
        ("(-1).power(-2)", "1"),
        ("2.power(-2)", "0.25"),
    ] {
        assert_eq!(run(formula).as_deref(), Ok(expected), "{formula}");
    }
}
