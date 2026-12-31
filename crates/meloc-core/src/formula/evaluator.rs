//! Expression evaluator for Meloc formulas.

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::model::{Select, Structure};
use crate::validation::{runtime_type_name, value_matches_type};
use crate::value::RuntimeValue;
use num_rational::BigRational;
use std::collections::BTreeMap;
use std::str::FromStr;

use super::native::{attribute, call_method, repeated_list, rounded_root, within_limits};
use super::parser::{BinOp, Expr, parse_formula};
use super::types::{Type, bind};

#[derive(Clone)]
pub struct EvalContext {
    pub inputs: BTreeMap<String, RuntimeValue>,
    pub statics: BTreeMap<String, RuntimeValue>,
    /// User-defined structures, keyed by name, preserving property order.
    pub structures: BTreeMap<String, Structure>,
    /// Named enumerations, keyed by name.
    pub selects: BTreeMap<String, Select>,
    /// Derived properties already evaluated, in declaration order.
    pub deriveds: BTreeMap<String, RuntimeValue>,
    pub it: Option<RuntimeValue>,
    /// What the closest `accumulate` has calculated so far.
    pub accumulated: Option<RuntimeValue>,
}

impl EvalContext {
    pub fn new(
        inputs: BTreeMap<String, RuntimeValue>,
        structures: BTreeMap<String, Structure>,
    ) -> Self {
        Self {
            inputs,
            statics: BTreeMap::new(),
            structures,
            selects: BTreeMap::new(),
            deriveds: BTreeMap::new(),
            it: None,
            accumulated: None,
        }
    }

    pub fn with_statics(
        inputs: BTreeMap<String, RuntimeValue>,
        statics: BTreeMap<String, RuntimeValue>,
        structures: BTreeMap<String, Structure>,
    ) -> Self {
        Self {
            inputs,
            statics,
            structures,
            selects: BTreeMap::new(),
            deriveds: BTreeMap::new(),
            it: None,
            accumulated: None,
        }
    }

    pub fn with_selects(mut self, selects: &[Select]) -> Self {
        self.selects = selects_by_name(selects);
        self
    }
}

pub(crate) fn selects_by_name(selects: &[Select]) -> BTreeMap<String, Select> {
    selects
        .iter()
        .map(|select| (select.name.clone(), select.clone()))
        .collect()
}

pub fn check_formula(source: &str) -> Result<()> {
    let _ = parse_formula(source)?;
    Ok(())
}

pub fn evaluate_formula(source: &str, ctx: &EvalContext) -> Result<RuntimeValue> {
    let expr = parse_formula(source)?;
    eval(&expr, ctx)
}

/// A minimal evaluation explanation: formula, context, AST and result.
#[derive(Debug, Clone)]
pub struct Evaluation {
    pub value: RuntimeValue,
    pub trace: Vec<String>,
}

/// Parse and evaluate a formula, collecting a minimal `--explain` trace.
pub fn evaluate_formula_with_explain(source: &str, ctx: &EvalContext) -> Result<Evaluation> {
    let expr = parse_formula(source)?;
    let mut trace = Vec::new();
    trace.push(format!("formula: {source}"));
    if ctx.inputs.is_empty() {
        trace.push("context.inputs: <empty>".to_string());
    } else {
        for (name, value) in &ctx.inputs {
            trace.push(format!("context.input.{name}: {}", value.to_meloc()));
        }
    }
    if ctx.statics.is_empty() {
        trace.push("context.statics: <empty>".to_string());
    } else {
        for (name, value) in &ctx.statics {
            trace.push(format!("context.static.{name}: {}", value.to_meloc()));
        }
    }
    trace.push(format!("ast: {expr:?}"));
    let value = eval(&expr, ctx)?;
    trace.push(format!("result: {}", value.to_meloc()));
    Ok(Evaluation { value, trace })
}

/// Evaluates an expression. Every value of a formula goes through here, so this
/// is where empty texts and empty lists become `none`.
pub(crate) fn eval(expr: &Expr, ctx: &EvalContext) -> Result<RuntimeValue> {
    eval_raw(expr, ctx).map(RuntimeValue::empty_as_none)
}

fn eval_raw(expr: &Expr, ctx: &EvalContext) -> Result<RuntimeValue> {
    match expr {
        Expr::Literal(v) => Ok(v.clone()),
        Expr::InterpolatedText(parts) => {
            let mut result = String::new();
            for part in parts {
                match eval(part, ctx)? {
                    RuntimeValue::Text(text) => result.push_str(&text),
                    value => {
                        return Err(MelocDiagnostic::new(
                            ErrorCode::TypeMismatch,
                            format!(
                                "{} cannot be interpolated into a text",
                                runtime_type_name(&value)
                            ),
                        ));
                    }
                }
            }
            within_limits(RuntimeValue::Text(result))
        }
        Expr::Property(name) => {
            if name == "it" {
                ctx.it.clone().ok_or_else(|| {
                    MelocDiagnostic::new(
                        ErrorCode::TypeItNotAvailable,
                        "'it' is not available here",
                    )
                })
            } else if name == "accumulated" {
                ctx.accumulated.clone().ok_or_else(|| {
                    MelocDiagnostic::new(
                        ErrorCode::TypeItNotAvailable,
                        "'accumulated' is not available here",
                    )
                })
            } else {
                ctx.inputs
                    .get(name)
                    .or_else(|| ctx.statics.get(name))
                    .or_else(|| ctx.deriveds.get(name))
                    .cloned()
                    .ok_or_else(|| {
                        MelocDiagnostic::new(
                            ErrorCode::TypeUnknownProperty,
                            format!("unknown property '{name}'"),
                        )
                    })
            }
        }
        Expr::PropertyAccess { base, name } => {
            if let Expr::Property(select) = &**base
                && let Some(def) = ctx.selects.get(select)
                && def.options.contains(name)
            {
                return Ok(RuntimeValue::Option {
                    select: select.clone(),
                    option: name.clone(),
                });
            }
            if let Some(root) = rounded_root(base, name, &[], ctx) {
                return root.and_then(within_limits);
            }
            let base_val = eval(base, ctx)?;
            attribute(&base_val, name).and_then(within_limits)
        }
        Expr::StructureConstructor { name, args } if name == "repeated-list" => {
            repeated_list(args, ctx)
        }
        Expr::StructureConstructor { name, args } => {
            let structure = ctx.structures.get(name).ok_or_else(|| {
                MelocDiagnostic::new(
                    ErrorCode::TypeUnknownConstructor,
                    format!("unknown structure '{name}'"),
                )
            })?;
            let names: Vec<&str> = structure
                .properties
                .iter()
                .map(|p| p.name.as_str())
                .collect();
            let bound = bind(&format!("structure '{name}'"), &names, args)?;
            let mut fields: Vec<(String, RuntimeValue)> = Vec::new();
            for (prop, arg) in structure.properties.iter().zip(bound) {
                let value = match arg {
                    Some(arg) => eval(arg, ctx)?,
                    None if Type::parse(&prop.type_expr).accepts(&Type::None) => RuntimeValue::None,
                    None => {
                        return Err(MelocDiagnostic::new(
                            ErrorCode::TypeMissingInput,
                            format!("structure '{name}': property '{}' is missing", prop.name),
                        ));
                    }
                };
                if !value_matches_type(&value, &prop.type_expr) {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        format!(
                            "structure '{name}': property '{}' is type [{}], but '{}' was expected",
                            prop.name,
                            runtime_type_name(&value),
                            prop.type_expr
                        ),
                    ));
                }
                prop.rules.check(
                    &format!("structure '{name}': property '{}'", prop.name),
                    &value,
                    &ctx.statics,
                )?;
                fields.push((prop.name.clone(), value));
            }
            Ok(RuntimeValue::Structure {
                name: name.clone(),
                fields,
            })
        }
        Expr::MethodCall {
            base,
            name,
            args,
            mutate,
        } => {
            if let Some(root) = rounded_root(base, name, args, ctx) {
                return root.and_then(within_limits);
            }
            let base_val = eval(base, ctx)?;
            call_method(&base_val, name, args, ctx, *mutate).and_then(within_limits)
        }
        Expr::ListConstructor(items) => {
            let mut values = Vec::new();
            for item in items {
                values.push(eval(item, ctx)?);
            }
            let list = RuntimeValue::List(values);
            if Type::of_value(&list).is_none() {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMixedTypes,
                    "list constructor cannot create a multi-type list",
                ));
            }
            Ok(list)
        }
        Expr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            if as_assertion(&eval(cond, ctx)?)? {
                eval(then_branch, ctx)
            } else {
                eval(else_branch, ctx)
            }
        }
        Expr::Binary { op, left, right } => {
            let l = eval(left, ctx)?;
            // the right side is not needed when the left one decides
            if let (BinOp::And, RuntimeValue::Assertion(false))
            | (BinOp::Or, RuntimeValue::Assertion(true)) = (op, &l)
            {
                return Ok(l);
            }
            let r = eval(right, ctx)?;
            apply_binary(*op, l, r)
        }
        Expr::Not(inner) => {
            let v = eval(inner, ctx)?;
            match v {
                RuntimeValue::Assertion(b) => Ok(RuntimeValue::Assertion(!b)),
                _ => Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "not requires an assertion",
                )),
            }
        }
    }
}

pub(crate) fn as_assertion(value: &RuntimeValue) -> Result<bool> {
    match value {
        RuntimeValue::Assertion(v) => Ok(*v),
        _ => Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!("expected an assertion, found {}", runtime_type_name(value)),
        )),
    }
}

fn apply_binary(op: BinOp, l: RuntimeValue, r: RuntimeValue) -> Result<RuntimeValue> {
    match op {
        BinOp::And => {
            let lb = match l {
                RuntimeValue::Assertion(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "and requires assertions",
                    ));
                }
            };
            let rb = match r {
                RuntimeValue::Assertion(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "and requires assertions",
                    ));
                }
            };
            Ok(RuntimeValue::Assertion(lb && rb))
        }
        BinOp::Or => {
            let lb = match l {
                RuntimeValue::Assertion(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "or requires assertions",
                    ));
                }
            };
            let rb = match r {
                RuntimeValue::Assertion(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "or requires assertions",
                    ));
                }
            };
            Ok(RuntimeValue::Assertion(lb || rb))
        }
        BinOp::Equals => Ok(RuntimeValue::Assertion(values_equal(&l, &r))),
        BinOp::NotEquals => Ok(RuntimeValue::Assertion(!values_equal(&l, &r))),
        BinOp::Gt | BinOp::Gte | BinOp::Lt | BinOp::Lte => {
            let ln = match l {
                RuntimeValue::Number(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "comparison requires numbers",
                    ));
                }
            };
            let rn = match r {
                RuntimeValue::Number(v) => v,
                _ => {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "comparison requires numbers",
                    ));
                }
            };
            let result = match op {
                BinOp::Gt => ln > rn,
                BinOp::Gte => ln >= rn,
                BinOp::Lt => ln < rn,
                BinOp::Lte => ln <= rn,
                _ => false,
            };
            Ok(RuntimeValue::Assertion(result))
        }
    }
}

pub(crate) fn values_equal(l: &RuntimeValue, r: &RuntimeValue) -> bool {
    match (l, r) {
        (RuntimeValue::None, RuntimeValue::None) => true,
        (RuntimeValue::Some, RuntimeValue::Some) => true,
        (RuntimeValue::Assertion(a), RuntimeValue::Assertion(b)) => a == b,
        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => a == b,
        (RuntimeValue::Text(a), RuntimeValue::Text(b)) => a == b,
        (RuntimeValue::Option { .. }, RuntimeValue::Option { .. }) => l == r,
        (RuntimeValue::List(a), RuntimeValue::List(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| values_equal(x, y))
        }
        (
            RuntimeValue::Structure {
                name: a,
                fields: fa,
            },
            RuntimeValue::Structure {
                name: b,
                fields: fb,
            },
        ) => {
            a == b
                && fa.len() == fb.len()
                && fa
                    .iter()
                    .zip(fb)
                    .all(|((pn, pv), (qn, qv))| pn == qn && values_equal(pv, qv))
        }
        (RuntimeValue::None, _) | (_, RuntimeValue::None) => false,
        // `some` on either side checks presence
        (RuntimeValue::Some, _) => !matches!(r, RuntimeValue::None),
        (_, RuntimeValue::Some) => !matches!(l, RuntimeValue::None),
        _ => false,
    }
}

pub(crate) fn eval_arg(
    args: &[(Option<String>, Expr)],
    named: &str,
    pos: usize,
    ctx: &EvalContext,
) -> Result<RuntimeValue> {
    let has_named = args.iter().any(|(n, _)| n.is_some());
    let arg = if has_named {
        args.iter().find(|(n, _)| n.as_deref() == Some(named))
    } else {
        args.get(pos)
    }
    .ok_or_else(|| {
        MelocDiagnostic::new(
            ErrorCode::TypeMissingInput,
            format!("missing argument '{named}'"),
        )
    })?;
    eval(&arg.1, ctx)
}

pub(crate) fn eval_optional_arg(
    args: &[(Option<String>, Expr)],
    named: &str,
    pos: usize,
    ctx: &EvalContext,
) -> Result<Option<RuntimeValue>> {
    let has_named = args.iter().any(|(n, _)| n.is_some());
    let arg = if has_named {
        args.iter().find(|(n, _)| n.as_deref() == Some(named))
    } else {
        args.get(pos)
    };
    match arg {
        Some(arg) => Ok(Some(eval(&arg.1, ctx)?)),
        None => Ok(None),
    }
}

pub fn rat(n: i64) -> BigRational {
    BigRational::new(num_bigint::BigInt::from(n), num_bigint::BigInt::from(1))
}

pub fn parse_rational(s: &str) -> Result<BigRational> {
    let original = s.trim();
    let invalid = || {
        MelocDiagnostic::new(
            ErrorCode::SyntaxUnexpectedToken,
            format!("invalid number '{original}'"),
        )
    };

    // Repeating decimals: `0.3...` means 0.333..., `0.33...` the same value.
    // Fraction syntax like `1/3` is not accepted in Meloc.
    let (repeating, body) = match original.strip_suffix("...") {
        Some(rest) => (true, rest),
        None => (false, original),
    };

    let (int_part, frac_part) = match body.split_once('.') {
        Some((a, b)) => {
            if b.contains('.') {
                return Err(invalid());
            }
            (a, b)
        }
        None => (body, ""),
    };

    let (sign, int_digits) = match int_part.strip_prefix('-') {
        Some(digits) => (-1i32, digits),
        None => (1i32, int_part),
    };
    let is_digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let has_point = body.contains('.');
    if !is_digits(int_digits) || (has_point || repeating) && !is_digits(frac_part) {
        return Err(invalid());
    }

    let whole = num_bigint::BigInt::from_str(int_digits).map_err(|_| invalid())?;

    let rational = if repeating {
        // `0.9...`, `0.99...` => 1; `0.09...`, `0.099...` => 1/10.
        // A non-repeating prefix before `...` is preserved. If the digits
        // already contain a repeated block, use its shortest length.
        let (prefix, repetend) = split_repeating_digits(frac_part);
        let prefix_len = prefix.len();
        let repetend_len = repetend.len();
        let prefix_value = if prefix.is_empty() {
            num_bigint::BigInt::from(0)
        } else {
            num_bigint::BigInt::from_str(prefix).map_err(|_| invalid())?
        };
        let repetend_value = num_bigint::BigInt::from_str(repetend).map_err(|_| invalid())?;
        let scale = num_bigint::BigInt::from(10u32).pow(prefix_len as u32);
        let repetend_denominator = (num_bigint::BigInt::from(10u32).pow(repetend_len as u32)
            - num_bigint::BigInt::from(1))
            * &scale;
        BigRational::new(whole, num_bigint::BigInt::from(1))
            + BigRational::new(prefix_value, scale.clone())
            + BigRational::new(repetend_value, repetend_denominator)
    } else if frac_part.is_empty() {
        BigRational::new(whole, num_bigint::BigInt::from(1))
    } else {
        let numerator_str = format!("{int_digits}{frac_part}");
        let numerator = num_bigint::BigInt::from_str(&numerator_str).map_err(|_| invalid())?;
        let denominator = num_bigint::BigInt::from(10u32).pow(frac_part.len() as u32);
        BigRational::new(numerator, denominator)
    };

    Ok(if sign < 0 { -rational } else { rational })
}

fn split_repeating_digits(frac: &str) -> (&str, &str) {
    // Choose the shortest repetend; prefer an explicitly repeated block.
    let len = frac.len();
    // `not_repeated` puts already-repeated blocks first; then shortest k; then smallest prefix.
    let mut best: Option<(bool, usize, usize)> = None;
    for k in 1..=len {
        for p in 0..=(len.saturating_sub(k)) {
            let region_len = len - p;
            if region_len < k || !region_len.is_multiple_of(k) {
                continue;
            }
            let rep = &frac[p..p + k];
            let mut matches = true;
            let mut i = p + k;
            while i < len {
                if &frac[i..i + k] != rep {
                    matches = false;
                    break;
                }
                i += k;
            }
            if !matches {
                continue;
            }
            let repeated = region_len > k;
            let candidate = (!repeated, k, p);
            if best.is_none() || candidate < best.unwrap() {
                best = Some(candidate);
            }
        }
    }
    if let Some((_, k, p)) = best {
        (&frac[..p], &frac[p..p + k])
    } else {
        // Fallback: repeat only the last digit after a non-repeating prefix.
        let (prefix, last) = frac.split_at(len - 1);
        (prefix, last)
    }
}
