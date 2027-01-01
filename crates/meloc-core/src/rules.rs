//! Value rules: the `rules` field of properties and outputs (spec §5.1).

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::formula::parser::{Expr, MAX_LEVELS, parse_formula, too_deep};
use crate::formula::types::Type;
use crate::value::RuntimeValue;
use num_rational::BigRational;
use num_traits::One;
use std::collections::BTreeMap;

/// The rules declared for a property, already checked against its type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    is_integer: bool,
    /// Limits as written, such as `("max-value", 9)`.
    limits: Vec<(String, BigRational)>,
    /// Type and rules as written, when any of them is the name of a static
    /// property: they are known after calculating the static properties.
    pending: Option<(String, Vec<(String, String)>)>,
}

type Statics = BTreeMap<String, RuntimeValue>;

impl Rules {
    pub(crate) fn parse(type_expr: &str, fields: &[(String, String)]) -> Result<Self> {
        Self::read(type_expr, fields, None)
    }

    /// The names of the static properties used by the rules.
    pub(crate) fn static_names(&self) -> impl Iterator<Item = &str> {
        self.pending
            .iter()
            .flat_map(|(_, fields)| fields)
            .map(|(_, source)| source.as_str())
            .filter(|source| matches!(parse_formula(source), Ok(Expr::Property(_))))
    }

    /// Checks the rules that depend on static properties.
    pub(crate) fn validate(&self, statics: &Statics) -> Result<()> {
        self.resolved(statics).map(|_| ())
    }

    fn resolved(&self, statics: &Statics) -> Result<Self> {
        match &self.pending {
            Some((type_expr, fields)) => Self::read(type_expr, fields, Some(statics)),
            None => Ok(self.clone()),
        }
    }

    fn read(
        type_expr: &str,
        fields: &[(String, String)],
        statics: Option<&Statics>,
    ) -> Result<Self> {
        if fields.is_empty() {
            return Ok(Self::default());
        }
        let invalid = |code: ErrorCode, message: String| Err(MelocDiagnostic::new(code, message));
        // the type is validated later, so it may still be too deep to read
        if type_expr.matches(['(', '?']).count() > 2 * MAX_LEVELS + 1 {
            return Err(too_deep());
        }
        let mut base = Type::parse(type_expr);
        if let Type::Optional(inner) = base {
            base = *inner;
        }
        let available: &[&str] = match base {
            Type::Number => &["is-integer", "min-value", "max-value"],
            Type::Text | Type::List(_) => &["count", "min-count", "max-count"],
            _ => {
                return invalid(
                    ErrorCode::DeclarationUnknownRule,
                    format!("type '{type_expr}' has no rules"),
                );
            }
        };

        let mut rules = Rules::default();
        for (name, source) in fields {
            if !available.contains(&name.as_str()) {
                return invalid(
                    ErrorCode::DeclarationUnknownRule,
                    format!(
                        "unknown rule '{name}' for type '{type_expr}'; available rules: {}",
                        available.join(", ")
                    ),
                );
            }
            let value = match parse_formula(source) {
                Ok(Expr::Literal(value)) => value,
                Ok(Expr::Property(property)) => match statics {
                    None => {
                        rules.pending = Some((type_expr.to_string(), fields.to_vec()));
                        continue;
                    }
                    Some(statics) => match statics.get(&property) {
                        Some(value) => value.clone(),
                        None => {
                            return invalid(
                                ErrorCode::DeclarationInvalidRuleValue,
                                format!("rule '{name}': '{property}' is not a static property"),
                            );
                        }
                    },
                },
                _ => {
                    return invalid(
                        ErrorCode::DeclarationInvalidRuleValue,
                        format!(
                            "rule '{name}' must be a literal or the name of a static property, found '{source}'"
                        ),
                    );
                }
            };
            match (name.as_str(), value) {
                ("is-integer", RuntimeValue::Assertion(value)) => rules.is_integer = value,
                ("is-integer", _) => {
                    return invalid(
                        ErrorCode::DeclarationInvalidRuleValue,
                        format!("rule 'is-integer' must be yes or no, found '{source}'"),
                    );
                }
                ("min-value" | "max-value", RuntimeValue::Number(value)) => {
                    rules.limits.push((name.clone(), value));
                }
                ("min-value" | "max-value", _) => {
                    return invalid(
                        ErrorCode::DeclarationInvalidRuleValue,
                        format!("rule '{name}' must be a number, found '{source}'"),
                    );
                }
                (_, RuntimeValue::Number(value))
                    if value.is_integer() && value >= BigRational::one() =>
                {
                    rules.limits.push((name.clone(), value));
                }
                _ => {
                    return invalid(
                        ErrorCode::DeclarationInvalidRuleValue,
                        format!(
                            "rule '{name}' must be a whole number greater than or equal to 1, found '{source}'"
                        ),
                    );
                }
            }
        }

        if rules.is_integer
            && let Some((name, _)) = rules.limits.iter().find(|(_, v)| !v.is_integer())
        {
            return invalid(
                ErrorCode::DeclarationIncompatibleRules,
                format!("rule '{name}' must be a whole number when 'is-integer' is yes"),
            );
        }
        if rules.limit("count").is_some() && rules.limits.len() > 1 {
            return invalid(
                ErrorCode::DeclarationIncompatibleRules,
                "rule 'count' is not compatible with 'min-count' or 'max-count'".to_string(),
            );
        }
        for (min, max) in [("min-value", "max-value"), ("min-count", "max-count")] {
            if let (Some(low), Some(high)) = (rules.limit(min), rules.limit(max))
                && low > high
            {
                return invalid(
                    ErrorCode::DeclarationIncompatibleRules,
                    format!("rule '{min}' cannot be greater than '{max}'"),
                );
            }
        }
        Ok(rules)
    }

    fn limit(&self, name: &str) -> Option<&BigRational> {
        self.limits.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Checks a value that already matches its type. Rules do not apply to `none`.
    pub(crate) fn check(&self, place: &str, value: &RuntimeValue, statics: &Statics) -> Result<()> {
        self.check_value(value, statics)
            .map_err(|err| err.within(place))
    }

    pub(crate) fn check_value(&self, value: &RuntimeValue, statics: &Statics) -> Result<()> {
        if self.pending.is_some() {
            return self.resolved(statics)?.check_value(value, statics);
        }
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
            Err(MelocDiagnostic::new(
                ErrorCode::ValueRuleNotMet,
                format!(
                    "{subject} is {}, but '{rule}' is {expected}",
                    RuntimeValue::Number(actual.clone()).to_text()
                ),
            ))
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
