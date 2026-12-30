//! Runtime values used during execution.

use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use std::collections::HashMap;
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
            RuntimeValue::Number(n) => rational_to_text(n),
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

/// Format a rational using Meloc number syntax: terminating decimals are
/// exact; non-terminating decimals use the canonical repeating form `0.3...`.
fn rational_to_text(n: &BigRational) -> String {
    let sign = if n.numer().is_negative() { "-" } else { "" };
    let numerator = n.numer().abs();
    let denominator = n.denom().abs();

    let integer = &numerator / &denominator;
    let mut remainder = &numerator % &denominator;
    if remainder.is_zero() {
        return format!("{sign}{integer}");
    }

    let mut digits = String::new();
    let mut seen: HashMap<num_bigint::BigInt, usize> = HashMap::new();
    let (non_repeating, repeating) = loop {
        if remainder.is_zero() {
            break (digits.as_str(), "");
        }
        if let Some(&start) = seen.get(&remainder) {
            let (a, b) = digits.split_at(start);
            break (a, b);
        }
        seen.insert(remainder.clone(), digits.len());
        remainder *= num_bigint::BigInt::from(10);
        let digit = (&remainder / &denominator).to_u8().unwrap();
        digits.push(char::from(b'0' + digit));
        remainder %= &denominator;
    };

    if repeating.is_empty() {
        format!("{sign}{integer}.{non_repeating}")
    } else {
        format!("{sign}{integer}.{non_repeating}{repeating}...")
    }
}
