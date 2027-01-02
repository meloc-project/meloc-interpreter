use meloc_core::{parse_module, untested_cases};

const ORDER: &str = r#"name: t
inputs:
  -
    name: subtotal
    type: number
output:
  type: number
  formula: if subtotal > 100 then subtotal.multiply(0.9) else subtotal
"#;

fn cases(source: &str) -> Vec<String> {
    let source = format!("doctype: meloc@0.1.0/module\n{source}");
    let module = parse_module(&source).unwrap();
    let cases = untested_cases(&module).unwrap();
    cases.iter().map(ToString::to_string).collect()
}

/// The order module, with a test for each subtotal and its expected output.
fn order(tests: &[(u32, u32)]) -> Vec<String> {
    let tests: String = (tests.iter())
        .map(|(subtotal, output)| {
            format!("  -\n    inputs:\n      subtotal: {subtotal}\n    expected-output: {output}\n")
        })
        .collect();
    cases(&format!("{ORDER}tests:\n{tests}"))
}

#[test]
fn conditions_and_limits() {
    assert_eq!(
        order(&[(200, 180)]),
        [
            "output: 'subtotal > 100' is never no",
            "output: 'subtotal > 100' is never tested at its limit, \
             when 'subtotal' is equal to '100'",
        ]
    );
    assert_eq!(
        order(&[(200, 180), (50, 50)]),
        ["output: 'subtotal > 100' is never tested at its limit, \
             when 'subtotal' is equal to '100'"]
    );
    assert!(order(&[(200, 180), (100, 100)]).is_empty());
}

#[test]
fn a_module_without_tests_has_everything_untested() {
    assert_eq!(cases(ORDER), ["output: no test checks its result"]);
}

#[test]
fn an_unused_branch_hides_what_is_inside() {
    let found = cases(
        r#"name: t
inputs:
  -
    name: a
    type: number
output:
  type: number
  formula:
    > if a < 0 then (if a < -5 then 1 else 2)
    > else if a = 1 and a.add(1) >= 3 then 3
    > else 4
tests:
  -
    inputs:
      a: 0
    expected-output: 4
"#,
    );
    assert_eq!(
        found,
        [
            "output: 'a < 0' is never yes",
            "output: 'a = 1 and a.add(1) >= 3' is never yes",
            "output: 'a.add(1) >= 3' is never calculated",
        ]
    );
}

#[test]
fn options_and_their_formulas() {
    let source = r#"name: t
selects:
  -
    name: customer
    options:
      - regular
      - member
inputs:
  -
    name: kind
    type: customer?
  -
    name: total
    type: number
derived:
  -
    name: discount
    type: number
    result-by-option:
      property: kind
      results:
        none: 0
        regular: 0
        member: if total > 10 then 1 else 0
output:
  type: number
  formula: discount
tests:
  -
    inputs:
      kind: customer.member
      total: 10
    expected-output: 0
"#;
    assert_eq!(
        cases(source),
        [
            "derived 'discount': 'kind' is never 'none'",
            "derived 'discount': 'kind' is never 'regular'",
            "derived 'discount', result 'member': 'total > 10' is never yes",
        ]
    );
}

#[test]
fn it_expressions() {
    let found = cases(
        r#"name: t
inputs:
  -
    name: ages
    type: list(number)
output:
  type: number
  formula: ages.transform(if it >= 18 then 1 else 0).accumulate(0, accumulated.add(it))
tests:
  -
    inputs:
      ages: list(18, 30)
    expected-output: 2
"#,
    );
    assert_eq!(found, ["output: 'it >= 18' is never no"]);
}

#[test]
fn a_formula_is_only_tested_when_its_result_is_checked() {
    let source = r#"name: t
inputs:
  -
    name: a
    type: assertion
derived:
  -
    name: base
    type: number
    formula: if a then 1 else 2
  -
    name: double
    access: open
    type: number
    formula: base.multiply(2)
  -
    name: other
    type: number
    formula: if a then 3 else 4
output:
  type: number
  formula: other
tests:
  -
    inputs:
      a: yes
    expected-derived:
      double: 2
"#;
    assert_eq!(
        cases(source),
        [
            "derived 'base': 'a' is never no",
            "derived 'other': no test checks its result",
            "output: no test checks its result",
        ]
    );
}

/// The cases of an assertion that checks `a`, with a test for each value.
fn answers(type_expr: &str, formula: &str, tests: &[(&str, &str)]) -> Vec<String> {
    let tests: String = (tests.iter())
        .map(|(a, output)| {
            format!("  -\n    inputs:\n      a: {a}\n    expected-output: {output}\n")
        })
        .collect();
    cases(&format!(
        "name: t\ninputs:\n  -\n    name: a\n    type: text\n\
         output:\n  type: {type_expr}\n  formula: {formula}\ntests:\n{tests}"
    ))
}

#[test]
fn assertions_need_all_their_answers() {
    let has_link = r#"a.contains("http")"#;
    let (link, text) = ((r#""http://a""#, "yes"), (r#""hi""#, "no"));
    assert_eq!(
        answers("assertion", has_link, &[link]),
        ["output: its result is never no"]
    );
    assert_eq!(
        answers("assertion", has_link, &[text]),
        ["output: its result is never yes"]
    );
    assert!(answers("assertion", has_link, &[link, text]).is_empty());
    assert_eq!(
        answers("assertion?", "a.as-assertion", &[(r#""yes""#, "yes")]),
        [
            "output: its result is never no",
            "output: its result is never none",
        ]
    );
    // other types have no answers
    assert!(answers("text", "a", &[(r#""hi""#, r#""hi""#)]).is_empty());
    assert!(answers("number?", "a.as-number", &[(r#""1""#, "1")]).is_empty());
}

/// Each result of `result-by-option` can give only one answer.
#[test]
fn a_result_by_option_gives_the_answers_together() {
    let module = |tests: &str| {
        cases(&format!(
            r#"name: t
selects:
  -
    name: status
    options:
      - playing
      - paused
inputs:
  -
    name: current
    type: status
derived:
  -
    name: can-resume
    type: assertion
    result-by-option:
      property: current
      results:
        playing: no
        paused: yes
output:
  type: text
  formula: "Resume: {{can-resume}}"
tests:
{tests}"#
        ))
    };
    let playing =
        "  -\n    inputs:\n      current: status.playing\n    expected-output: \"Resume: no\"\n";
    let paused = "  -\n    inputs:\n      current: status.paused\n    expected-derived:\n      can-resume: yes\n";
    assert_eq!(
        module(playing),
        [
            "derived 'can-resume': 'current' is never 'paused'",
            "derived 'can-resume': its result is never yes",
        ]
    );
    assert!(module(&format!("{playing}{paused}")).is_empty());
}

#[test]
fn an_invalid_module_has_an_error() {
    let source = format!(
        "doctype: meloc@0.1.0/module\n{ORDER}tests:\n  -\n    inputs:\n      subtotal: 1\n    expected-output: 2\n"
    );
    let err = untested_cases(&parse_module(&source).unwrap()).unwrap_err();
    assert_eq!(err.code.as_str(), "test/not-passed");
}
