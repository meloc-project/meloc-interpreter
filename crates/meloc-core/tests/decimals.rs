//! How numbers are written, and the limit of their decimals (spec §5.3, §6.9).

use meloc_core::{RuntimeValue, execute_module, formula::rat, parse_module};
use std::collections::BTreeMap;

/// Long division, digit by digit: slow, but easy to trust.
fn long_division(numerator: u64, denominator: u64) -> String {
    let mut digits = String::new();
    let mut seen = Vec::new();
    let mut rest = numerator % denominator;
    while rest != 0 && !seen.contains(&rest) {
        seen.push(rest);
        digits.push_str(&(rest * 10 / denominator).to_string());
        rest = rest * 10 % denominator;
    }
    let whole = numerator / denominator;
    match (digits.is_empty(), rest) {
        (true, _) => whole.to_string(),
        (_, 0) => format!("{whole}.{digits}"),
        _ => {
            let start = seen.iter().position(|r| *r == rest).unwrap();
            let (fixed, repeating) = digits.split_at(start);
            format!("{whole}.{fixed}({repeating})")
        }
    }
}

fn run(type_expr: &str, formula: &str) -> Result<String, String> {
    let source = format!(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: {type_expr}\n  formula: {formula}\n"
    );
    execute_module(&parse_module(&source).unwrap(), &BTreeMap::new())
        .map(|result| result.output.unwrap().to_meloc())
        .map_err(|err| err.to_string())
}

#[test]
fn numbers_are_written_as_in_a_long_division() {
    for denominator in 1..=260 {
        for numerator in [0, 1, 2, 7, 10, 99, 100, 259, 1000, 12345] {
            let expected = long_division(numerator, denominator);
            let value = rat(numerator as i64) / rat(denominator as i64);
            assert_eq!(
                RuntimeValue::Number(value.clone()).to_meloc(),
                expected,
                "{numerator}/{denominator}"
            );
            if numerator > 0 {
                assert_eq!(
                    RuntimeValue::Number(-value).to_meloc(),
                    format!("-{expected}")
                );
            }
        }
    }
}

#[test]
fn numbers_with_too_many_decimals_cannot_be_written() {
    for (type_expr, formula) in [
        ("text", "1.divide(1000000007).as-text"),
        ("text", "\"{1.divide(1000000007)}\""),
        ("text", "1.divide(1000000007).with-thousand-separators"),
        ("text", "list(1, 1.divide(1000000007)).as-text"),
        ("number", "1.divide(1000000007)"),
        ("list(number)", "list(1, 1.divide(1000000007))"),
        // a divisor that does not fit in 64 bits
        (
            "number",
            "1.divide(10.power(40).add(1).multiply(1000000007))",
        ),
        ("number", "1.divide(3.power(60000))"),
        // terminating, but too long
        ("number", "2.power(-300001)"),
        ("number", "5.power(-300001)"),
    ] {
        let err = run(type_expr, formula).expect_err(formula);
        assert!(
            err.starts_with("error[value/limit-exceeded]: output: "),
            "{formula}: {err}"
        );
    }
}

#[test]
fn numbers_with_too_many_decimals_can_be_calculated() {
    for (formula, expected) in [
        ("1.divide(1000000007).multiply(1000000007)", "1"),
        ("1.divide(1000000007).round-to(10)", "0.000000001"),
    ] {
        assert_eq!(run("number", formula).as_deref(), Ok(expected), "{formula}");
    }
}

#[test]
fn the_longest_decimals_can_be_written() {
    // 9967 repeats every 9966 decimals, and 10007 every 10006
    let written = run("number", "1.divide(9967)").unwrap();
    assert_eq!(written, long_division(1, 9967));
    assert!(run("number", "1.divide(10007)").is_err());
    assert_eq!(run("number", "2.power(-300000)").unwrap().len(), 300_002);
}

#[test]
fn written_numbers_are_read_as_the_same_number() {
    for denominator in 1..=120 {
        for numerator in [1, 7, 16, 1000] {
            let written = long_division(numerator, denominator);
            let formula = format!("{written} = {numerator}.divide({denominator})");
            assert_eq!(
                run("assertion", &formula).as_deref(),
                Ok("yes"),
                "{formula}"
            );
        }
    }
}

#[test]
fn different_numbers_are_written_differently() {
    assert_eq!(run("number", "1.divide(6)").as_deref(), Ok("0.1(6)"));
    assert_eq!(run("number", "16.divide(99)").as_deref(), Ok("0.(16)"));
}

#[test]
fn dots_do_not_say_which_decimals_repeat() {
    let err = run("number", "0.16...").unwrap_err();
    assert!(err.starts_with("error[syntax/unexpected-token]"), "{err}");
    assert!(err.contains("0.1(6)"), "{err}");
}

#[test]
fn errors_show_those_numbers_as_a_division() {
    let err = run("number", "2.power(-1.divide(1000000007))").unwrap_err();
    assert!(err.contains("(-1).divide(1000000007)"), "{err}");
}
