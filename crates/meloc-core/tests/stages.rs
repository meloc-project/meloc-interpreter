//! Validation by stages (spec §9.1): all the errors of a stage are reported,
//! and the next one only starts when there are none.

use meloc_core::{parse_module, validate_module};

/// The code and the place of every error.
fn errors(source: &str) -> Vec<String> {
    let source = format!("doctype: meloc@0.1.0/module\n{source}");
    parse_module(&source)
        .and_then(|module| validate_module(&module))
        .unwrap_err()
        .all()
        .map(|err| format!("{} {}", err.code, err.place.as_deref().unwrap()))
        .collect()
}

#[test]
fn fields() {
    let found = errors(
        r#"name: t
colour: red
static:
  -
    name: a
    type: number
    rules:
      max-size: 3
  -
    type: number
    value: 1
    access: public
derived:
  -
    name: b
    type: numbr
output:
  typo: number
"#,
    );
    assert_eq!(
        found,
        [
            "field/unknown module",
            "declaration/unknown-rule static 'a'",
            "field/missing static 'a'",
            "field/invalid-option static, item 2",
            "field/missing static, item 2",
            // its type is checked in the next stage
            "field/missing derived 'b'",
            "field/unknown output",
            "field/missing output",
            "field/missing output",
        ]
    );
}

#[test]
fn an_unsupported_version_goes_before_the_fields() {
    let err = parse_module("doctype: meloc@0.2.0/module\nname: t\nactions: x\n").unwrap_err();
    assert_eq!(err.code.as_str(), "version/unsupported");
    assert_eq!(err.all().count(), 1);
}

#[test]
fn declarations() {
    let found = errors(
        r#"name: T
structures:
  -
    name: Person
    properties:
      -
        name: age
        type: numbr
selects:
  -
    name: kind
    options:
      - a
      - a
      - B
inputs:
  -
    name: kind
    type: Person?
  -
    name: who
    type: list(Person)
derived:
  -
    name: who
    type: nope
    formula: wrong(
"#,
    );
    assert_eq!(
        found,
        [
            "name/invalid module",
            "name/invalid structures, item 1",
            "name/duplicate select 'kind': options, item 2",
            "name/invalid select 'kind': options, item 3",
            // the types that use 'Person' are not errors by themselves
            "name/duplicate inputs, item 1",
            "name/duplicate derived, item 1",
            "declaration/unknown-type derived, item 1",
            "declaration/unknown-type structure 'Person': property 'age'",
        ]
    );
}

#[test]
fn formulas() {
    let found = errors(
        r#"name: t
static:
  -
    name: base
    type: number
    value: "a"
selects:
  -
    name: kind
    options:
      - x
      - y
structures:
  -
    name: person
    properties:
      -
        name: parent
        type: person
inputs:
  -
    name: k
    type: kind
derived:
  -
    name: total
    type: number
    formula: bse.add(1)
  -
    name: double
    type: number
    formula: total.multiply(2)
  -
    name: rate
    type: number
    result-by-option:
      property: k
      results:
        x: "a"
  -
    name: p
    type: number
    formula: q
  -
    name: q
    type: number
    formula: p
output:
  type: text
  formula: double
"#,
    );
    assert_eq!(
        found,
        [
            "declaration/endless-structure structure 'person'",
            "type/mismatch static 'base'",
            "type/unknown-property derived 'total'",
            // 'double' is correct, because 'total' declares its type
            "type/mismatch derived 'rate', result 'x'",
            "type/missing-option derived 'rate'",
            "declaration/circular-dependency derived 'p'",
            "type/mismatch output",
        ]
    );
}

#[test]
fn static_values() {
    let found = errors(
        r#"name: t
static:
  -
    name: a
    type: number
    value: 1.divide(0)
  -
    name: uses-a
    type: number
    value: a.add(1)
  -
    name: uses-it-too
    type: number
    value: uses-a.add(1)
  -
    name: b
    type: number
    value: 5
    rules:
      max-value: 3
inputs:
  -
    name: i
    type: number
    rules:
      max-value: a
  -
    name: j
    type: number
    rules:
      max-value: nothing
"#,
    );
    assert_eq!(
        found,
        [
            "value/division-by-zero static 'a'",
            "value/rule-not-met static 'b'",
            "declaration/invalid-rule-value input 'j'",
        ]
    );
}

#[test]
fn unused_properties() {
    // `shown` is open, the rules of `checked` can reject the inputs, and the
    // ones of `price` use `limit`; a test is not a use
    let found = errors(
        r#"name: t
inputs:
  -
    name: price
    type: number
    rules:
      max-value: limit
  -
    name: cost
    type: number
  -
    name: kind
    type: customer?
  -
    name: weight
    type: number
  -
    name: note
    type: text?
static:
  -
    name: limit
    type: number
    value: half.multiply(2)
  -
    name: half
    type: number
    value: 50
  -
    name: old-limit
    type: number
    value: 40
derived:
  -
    name: shown
    access: open
    type: number
    formula: price.add(1)
  -
    name: checked
    type: number
    rules:
      min-value: 0
    formula: price.subtract(cost)
  -
    name: discount
    type: number
    result-by-option:
      property: kind
      results:
        none: 0
        member: 5
  -
    name: heavy
    type: assertion
    formula: weight > 10
output:
  type: number
  formula: price.subtract(discount)
selects:
  -
    name: customer
    options:
      - member
tests:
  -
    inputs:
      price: old-limit
      cost: 1
      weight: 11
    expected-derived:
      heavy: no
"#,
    );
    // `weight` is only a consequence of `heavy`, and the test fails later
    assert_eq!(
        found,
        [
            "declaration/unused input 'note'",
            "declaration/unused static 'old-limit'",
            "declaration/unused derived 'heavy'",
        ]
    );
}

#[test]
fn unused_types() {
    // `line` is built, `address` is a property of `person`, and `size` is read;
    // `node` only uses itself, and `box` is a property and a structure
    let found = errors(
        r#"name: t
inputs:
  -
    name: who
    type: list(person?)
  -
    name: box
    type: number
output:
  type: number
  formula: if size.big = size.small then line(x: 1).x else who.count.add(box)
selects:
  -
    name: size
    options:
      - big
      - small
  -
    name: color
    options:
      - red
structures:
  -
    name: person
    properties:
      -
        name: home
        type: address?
  -
    name: address
    properties:
      -
        name: city
        type: text
  -
    name: line
    properties:
      -
        name: x
        type: number
  -
    name: node
    properties:
      -
        name: next
        type: node?
  -
    name: box
    properties:
      -
        name: x
        type: number
"#,
    );
    assert_eq!(
        found,
        [
            "declaration/unused select 'color'",
            "declaration/unused structure 'node'",
            "declaration/unused structure 'box'",
        ]
    );
}

#[test]
fn tests_of_the_module() {
    let found = errors(
        r#"name: t
inputs:
  -
    name: a
    type: number
derived:
  -
    name: double
    type: number
    formula: a.multiply(2)
output:
  type: number
  formula: double
tests:
  -
    inputs:
      a: 1
    expected-derived:
      double: 3
      triple: 3
    expected-output: 4
  -
    inputs:
      a: 1
    expected-output: 2
  -
    expected-output: 2
"#,
    );
    assert_eq!(
        found,
        [
            "test/not-passed tests, item 1: expected-derived 'double'",
            "type/unknown-property tests, item 1: expected-derived 'triple'",
            "test/not-passed tests, item 1: expected-output",
            "input/missing tests, item 3: input 'a'",
        ]
    );
}
