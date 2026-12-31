//! Runtime values used during execution.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeValue {
    None,
    Some,
    Assertion(bool),
    Number(BigRational),
    Text(String),
    List(Vec<RuntimeValue>),
    /// An option of a select: `player.x`.
    Option {
        select: String,
        option: String,
    },
    /// A user-defined structure instance, preserving property declaration order.
    Structure {
        name: String,
        fields: Vec<(String, RuntimeValue)>,
    },
}

impl RuntimeValue {
    /// An empty text and an empty list are other ways to write `none`.
    pub(crate) fn empty_as_none(self) -> Self {
        match self {
            RuntimeValue::Text(s) if s.is_empty() => RuntimeValue::None,
            RuntimeValue::List(items) if items.is_empty() => RuntimeValue::None,
            other => other,
        }
    }

    pub fn to_meloc(&self) -> String {
        match self {
            RuntimeValue::None => "none".to_string(),
            RuntimeValue::Some => "some".to_string(),
            RuntimeValue::Assertion(v) => {
                if *v {
                    "yes".to_string()
                } else {
                    "no".to_string()
                }
            }
            RuntimeValue::Number(n) => number_to_text(n),
            RuntimeValue::Text(s) => {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('\n', "\\n")
                    .replace('"', "\\\"")
                    .replace('{', "\\{")
                    .replace('}', "\\}");
                format!("\"{}\"", escaped)
            }
            RuntimeValue::List(items) => {
                let inner: Vec<String> = items.iter().map(RuntimeValue::to_meloc).collect();
                format!("list({})", inner.join(", "))
            }
            RuntimeValue::Option { select, option } => format!("{select}.{option}"),
            RuntimeValue::Structure { name, fields } => {
                let inner: Vec<String> = fields
                    .iter()
                    .map(|(prop, value)| format!("{prop}: {}", value.to_meloc()))
                    .collect();
                format!("{name}({})", inner.join(", "))
            }
        }
    }

    pub fn to_text(&self) -> String {
        match self {
            RuntimeValue::Text(s) => s.clone(),
            RuntimeValue::Option { option, .. } => option.clone(),
            RuntimeValue::List(items) => {
                let inner: Vec<String> = items.iter().map(RuntimeValue::to_text).collect();
                format!("list({})", inner.join(", "))
            }
            RuntimeValue::Structure { name, fields } => {
                let inner: Vec<String> = fields
                    .iter()
                    .map(|(prop, value)| format!("{prop}: {}", value.to_text()))
                    .collect();
                format!("{name}({})", inner.join(", "))
            }
            other => other.to_meloc(),
        }
    }
}

impl fmt::Display for RuntimeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_meloc())
    }
}

/// Most decimals that a number is written with, before the ones that repeat.
const MAX_DECIMALS: usize = 300_000;

/// Most decimals that can repeat. Looking for them is slow, so it is lower.
const MAX_REPEATING: usize = 10_000;

/// Writes a number in Meloc syntax: terminating decimals are exact, and
/// the decimals that repeat go between parentheses, as in `0.1(6)`. A number
/// with too many decimals is written as the division that calculates it.
fn number_to_text(n: &BigRational) -> String {
    let sign = if n.numer().is_negative() { "-" } else { "" };
    let numerator = n.numer().abs();
    let Some((fixed, repeating)) = decimals(n) else {
        return if sign.is_empty() {
            format!("{numerator}.divide({})", n.denom())
        } else {
            format!("(-{numerator}).divide({})", n.denom())
        };
    };
    let places = fixed + repeating;
    if places == 0 {
        return format!("{sign}{numerator}");
    }
    // all the digits, with at least one before the point
    let digits = (numerator * power_of_ten(places) / n.denom()).to_string();
    let zeros = "0".repeat((places + 1).saturating_sub(digits.len()));
    let digits = zeros + &digits;
    let (whole, decimals) = digits.split_at(digits.len() - places);
    let (fixed, repeating) = decimals.split_at(fixed);
    if repeating.is_empty() {
        return format!("{sign}{whole}.{fixed}");
    }
    format!("{sign}{whole}.{fixed}({repeating})")
}

/// How many decimals a number has before the ones that repeat, and how many
/// repeat. `None` when there are too many of any of them.
pub(crate) fn decimals(n: &BigRational) -> Option<(usize, usize)> {
    let (rest, twos) = without_factor(n.denom(), 2);
    let (rest, fives) = without_factor(&rest, 5);
    let fixed = twos.max(fives);
    if fixed > MAX_DECIMALS {
        return None;
    }
    if rest.is_one() {
        return Some((fixed, 0));
    }
    // The decimals repeat after the first k for which 10^k leaves a remainder
    // of 1, and 10^k cannot be smaller than the divisor.
    if rest.bits() > 4 * MAX_REPEATING as u64 {
        return None;
    }
    let repeating = match rest.to_u64() {
        Some(rest) => {
            let step = |r: u64| (u128::from(r) * 10 % u128::from(rest)) as u64;
            std::iter::successors(Some(step(1)), |r| Some(step(*r)))
                .take(MAX_REPEATING)
                .position(|r| r == 1)
        }
        None => std::iter::successors(Some(BigInt::from(10)), |r| Some(r * 10 % &rest))
            .take(MAX_REPEATING)
            .position(|r| r.is_one()),
    };
    repeating.map(|position| (fixed, position + 1))
}

/// Divides `n` by `factor` as many times as possible, and counts them.
fn without_factor(n: &BigInt, factor: u32) -> (BigInt, usize) {
    // factor^1, factor^2, factor^4...
    let mut powers = vec![BigInt::from(factor)];
    while powers[powers.len() - 1] < *n {
        let last = &powers[powers.len() - 1];
        powers.push(last * last);
    }
    let mut rest = n.clone();
    let mut times = 0;
    for (exponent, power) in powers.iter().enumerate().rev() {
        if (&rest % power).is_zero() {
            rest /= power;
            times += 1 << exponent;
        }
    }
    (rest, times)
}

fn power_of_ten(exponent: usize) -> BigInt {
    num_traits::pow(BigInt::from(10), exponent)
}
