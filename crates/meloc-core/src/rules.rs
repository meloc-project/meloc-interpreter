//! Value rules: the `rules` field of properties and outputs (spec §5.1).

use crate::error::{MelocDiagnostic, Result};
use crate::formula::parser::{Expr, parse_formula};
use crate::formula::types::Type;
use crate::value::RuntimeValue;
use num_rational::BigRational;
use num_traits::One;

/// The rules declared for a property, already checked against its type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    is_integer: bool,
    /// Limits as written, such as `("max-value", 9)`.
    limits: Vec<(String, BigRational)>,
}

impl Rules {
    pub(crate) fn parse(place: &str, type_expr: &str, fields: &[(String, String)]) -> Result<Self> {
        if fields.is_empty() {
            return Ok(Self::default());
        }
        let invalid = |message: String| {
            Err(MelocDiagnostic::invalid_module(format!(
                "{place}: {message}"
            )))
        };
        let mut base = Type::parse(type_expr);
        if let Type::Optional(inner) = base {
            base = *inner;
        }
        let available: &[&str] = match base {
            Type::Number => &["is-integer", "min-value", "max-value"],
            Type::Text | Type::List(_) => &["count", "min-count", "max-count"],
            _ => return invalid(format!("type '{type_expr}' has no rules")),
        };

        let mut rules = Rules::default();
        for (name, source) in fields {
            if !available.contains(&name.as_str()) {
                return invalid(format!(
                    "unknown rule '{name}' for type '{type_expr}'; available rules: {}",
                    available.join(", ")
                ));
            }
            let value = match parse_formula(source) {
                Ok(Expr::Literal(value)) => value,
                _ => {
                    return invalid(format!(
                        "rule '{name}' must be a literal value, found '{source}'"
                    ));
                }
            };
            match (name.as_str(), value) {
                ("is-integer", RuntimeValue::Assertion(value)) => rules.is_integer = value,
                ("is-integer", _) => return invalid("rule 'is-integer' must be yes or no".into()),
                ("min-value" | "max-value", RuntimeValue::Number(value)) => {
                    rules.limits.push((name.clone(), value));
                }
                ("min-value" | "max-value", _) => {
                    return invalid(format!("rule '{name}' must be a number"));
                }
                (_, RuntimeValue::Number(value))
                    if value.is_integer() && value >= BigRational::one() =>
                {
                    rules.limits.push((name.clone(), value));
                }
                _ => {
                    return invalid(format!(
                        "rule '{name}' must be a whole number greater than or equal to 1"
                    ));
                }
            }
        }

        if rules.is_integer
            && let Some((name, _)) = rules.limits.iter().find(|(_, v)| !v.is_integer())
        {
            return invalid(format!(
                "rule '{name}' must be a whole number when 'is-integer' is yes"
            ));
        }
        if rules.limit("count").is_some() && rules.limits.len() > 1 {
            return invalid(
                "rule 'count' is not compatible with 'min-count' or 'max-count'".to_string(),
            );
        }
        for (min, max) in [("min-value", "max-value"), ("min-count", "max-count")] {
            if let (Some(low), Some(high)) = (rules.limit(min), rules.limit(max))
                && low > high
            {
                return invalid(format!("rule '{min}' cannot be greater than '{max}'"));
            }
        }
        Ok(rules)
    }

    fn limit(&self, name: &str) -> Option<&BigRational> {
        self.limits.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Checks a value that already matches its type. Rules do not apply to `none`.
    pub(crate) fn check(&self, place: &str, value: &RuntimeValue) -> Result<()> {
        let whole = |n: usize| BigRational::from_integer(n.into());
        let (subject, actual) = match value {
            RuntimeValue::Number(n) => ("value", n.clone()),
            RuntimeValue::Text(text) => (
                "count",
                whole(crate::formula::native::characters(text).count()),
            ),
            RuntimeValue::List(items) => ("count", whole(items.len())),
            _ => return Ok(()),
        };
        let broken = |rule: &str, expected: String| {
            Err(MelocDiagnostic::rule_not_met(format!(
                "{place}: {subject} is {}, but '{rule}' is {expected}",
                RuntimeValue::Number(actual.clone()).to_text()
            )))
        };
        if self.is_integer && !actual.is_integer() {
            return broken("is-integer", "yes".to_string());
        }
        for (name, limit) in &self.limits {
            let met = match name.as_str() {
                "min-value" | "min-count" => actual >= *limit,
                "max-value" | "max-count" => actual <= *limit,
                _ => actual == *limit,
            };
            if !met {
                return broken(name, RuntimeValue::Number(limit.clone()).to_text());
            }
        }
        Ok(())
    }
}
