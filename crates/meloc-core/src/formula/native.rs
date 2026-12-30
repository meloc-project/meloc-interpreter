//! Native properties, functions and helpers.

use crate::error::{MelocDiagnostic, Result};
use crate::value::RuntimeValue;
use num_rational::BigRational;
use unicode_segmentation::UnicodeSegmentation;

use super::evaluator::{
    EvalContext, as_assertion, eval, eval_arg, eval_optional_arg, parse_rational, rat, values_equal,
};
use super::parser::Expr;
use super::types::Type;

pub(crate) fn attribute(base: &RuntimeValue, name: &str) -> Result<RuntimeValue> {
    match base {
        RuntimeValue::Number(n) => match name {
            "absolute" => Ok(RuntimeValue::Number(num_traits::Signed::abs(n))),
            "round" => Ok(RuntimeValue::Number(n.round())),
            "round-down" => Ok(RuntimeValue::Number(n.floor())),
            "round-up" => Ok(RuntimeValue::Number(n.ceil())),
            "as-text" => Ok(RuntimeValue::Text(
                RuntimeValue::Number(n.clone()).to_text(),
            )),
            "is-even" => Ok(RuntimeValue::Assertion(n.clone() % rat(2) == rat(0))),
            "is-odd" => Ok(RuntimeValue::Assertion(n.clone() % rat(2) != rat(0))),
            "with-thousand-separators" => Ok(RuntimeValue::Text(with_thousand_separators(n))),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown number property '{name}'"
            ))),
        },
        RuntimeValue::Text(s) => match name {
            "count" => Ok(RuntimeValue::Number(BigRational::new(
                num_bigint::BigInt::from(characters(s).count()),
                num_bigint::BigInt::from(1),
            ))),
            "trimmed" => Ok(RuntimeValue::Text(s.trim().to_string())),
            "spaces-collapsed" => Ok(RuntimeValue::Text(collapse_spaces(s))),
            "as-list" => Ok(RuntimeValue::List(
                characters(s)
                    .map(|c| RuntimeValue::Text(c.to_string()))
                    .collect(),
            )),
            "as-text" => Ok(RuntimeValue::Text(s.clone())),
            "lowercase" => Ok(RuntimeValue::Text(s.to_lowercase())),
            "uppercase" => Ok(RuntimeValue::Text(s.to_uppercase())),
            "capitalized" => Ok(RuntimeValue::Text(capitalize(s))),
            "as-number" => {
                let number = if s.contains(char::is_whitespace) {
                    None
                } else {
                    parse_rational(s).ok()
                };
                number.map(RuntimeValue::Number).ok_or_else(|| {
                    MelocDiagnostic::type_mismatch(format!(
                        "text '{s}' cannot be interpreted as number"
                    ))
                })
            }
            "as-assertion" => match s.as_str() {
                "yes" => Ok(RuntimeValue::Assertion(true)),
                "no" => Ok(RuntimeValue::Assertion(false)),
                _ => Err(MelocDiagnostic::type_mismatch(format!(
                    "text '{s}' cannot be interpreted as assertion; expected 'yes' or 'no'"
                ))),
            },
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown text property '{name}'"
            ))),
        },
        RuntimeValue::List(items) => match name {
            "count" => Ok(RuntimeValue::Number(BigRational::new(
                num_bigint::BigInt::from(items.len()),
                num_bigint::BigInt::from(1),
            ))),
            "sum" => {
                let mut total = BigRational::from_integer(num_bigint::BigInt::from(0));
                for item in items {
                    let RuntimeValue::Number(n) = item else {
                        return Err(MelocDiagnostic::type_mismatch(
                            "list.sum requires all items to be numbers",
                        ));
                    };
                    total = total + n;
                }
                Ok(RuntimeValue::Number(total))
            }
            "reverse" => {
                let mut reversed = items.clone();
                reversed.reverse();
                Ok(RuntimeValue::List(reversed))
            }
            "as-list" => Ok(RuntimeValue::List(items.clone())),
            "as-text" => Ok(RuntimeValue::Text(join_items(items, "")?)),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown list property '{name}'"
            ))),
        },
        RuntimeValue::Option { select, .. } => match name {
            "as-text" => Ok(RuntimeValue::Text(base.to_text())),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown property '{name}' of select '{select}'"
            ))),
        },
        RuntimeValue::Assertion(_) => match name {
            "as-text" => Ok(RuntimeValue::Text(base.to_text())),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown assertion property '{name}'"
            ))),
        },
        RuntimeValue::None | RuntimeValue::Some => Err(MelocDiagnostic::invalid_module(format!(
            "{} has no attributes or functions: '{name}' is not available",
            base.to_meloc()
        ))),
        RuntimeValue::Structure { fields, .. } => {
            match fields.iter().find(|(prop, _)| prop == name) {
                Some((_, value)) => Ok(value.clone()),
                None if name == "values" => Ok(RuntimeValue::List(
                    fields.iter().map(|(_, value)| value.clone()).collect(),
                )),
                None => Err(MelocDiagnostic::invalid_module(format!(
                    "unknown structure property '{name}'"
                ))),
            }
        }
    }
}

pub(crate) fn call_method(
    base: &RuntimeValue,
    name: &str,
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
    _mutate: bool,
) -> Result<RuntimeValue> {
    match (base, name) {
        (RuntimeValue::Number(n), "add") => {
            let a = eval_arg(args, "number", 0, ctx)?;
            let a = as_number(&a)?;
            Ok(RuntimeValue::Number(n.clone() + a))
        }
        (RuntimeValue::Number(n), "subtract") => {
            let a = eval_arg(args, "number", 0, ctx)?;
            let a = as_number(&a)?;
            Ok(RuntimeValue::Number(n.clone() - a))
        }
        (RuntimeValue::Number(n), "multiply") => {
            let a = eval_arg(args, "number", 0, ctx)?;
            let a = as_number(&a)?;
            Ok(RuntimeValue::Number(n.clone() * a))
        }
        (RuntimeValue::Number(n), "divide") => {
            let a = eval_arg(args, "by", 0, ctx)?;
            let a = as_number(&a)?;
            if a == rat(0) {
                return Err(MelocDiagnostic::invalid_module("division by zero"));
            }
            Ok(RuntimeValue::Number(n.clone() / a))
        }
        (RuntimeValue::Number(n), "modulo") => {
            let a = eval_arg(args, "by", 0, ctx)?;
            let a = as_number(&a)?;
            if a == rat(0) {
                return Err(MelocDiagnostic::invalid_module("modulo by zero"));
            }
            // the result has the sign of the divisor
            Ok(RuntimeValue::Number((n.clone() % &a + &a) % a))
        }
        (RuntimeValue::Number(n), "root") => {
            let degree = eval_arg(args, "degree", 0, ctx)?;
            let degree = as_number(&degree)?;
            if !degree.is_integer() || degree <= rat(0) {
                return Err(MelocDiagnostic::type_mismatch(
                    "root degree must be a positive whole number",
                ));
            }
            let degree = num_traits::ToPrimitive::to_u32(&degree).ok_or_else(|| {
                MelocDiagnostic::type_mismatch("root degree must be a positive whole number")
            })?;
            if degree == 0 {
                return Err(MelocDiagnostic::type_mismatch("root degree cannot be zero"));
            }
            if degree == 1 {
                return Ok(RuntimeValue::Number(n.clone()));
            }
            let negative = n.numer() < &num_bigint::BigInt::from(0);
            if negative && degree % 2 == 0 {
                return Err(MelocDiagnostic::type_mismatch(
                    "even root degree cannot be applied to a negative number",
                ));
            }
            let num_abs = num_traits::Signed::abs(n.numer());
            let den = n.denom();
            let Some(num_root) = bigint_nth_root(&num_abs, degree) else {
                return Err(MelocDiagnostic::type_mismatch(format!(
                    "number {n} has no exact root of degree {degree}"
                )));
            };
            let Some(den_root) = bigint_nth_root(den, degree) else {
                return Err(MelocDiagnostic::type_mismatch(format!(
                    "number {n} has no exact root of degree {degree}"
                )));
            };
            let root = BigRational::new(num_root, den_root);
            Ok(RuntimeValue::Number(if negative { -root } else { root }))
        }
        (RuntimeValue::Number(n), "power") => {
            let a = eval_arg(args, "of", 0, ctx)?;
            let a = as_number(&a)?;
            if !a.is_integer() {
                return Err(MelocDiagnostic::type_mismatch(
                    "power exponent must be a whole number",
                ));
            }
            let exponent = num_traits::ToPrimitive::to_i32(&a)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("power exponent out of range"))?;
            let bits = n.numer().bits().max(n.denom().bits());
            check_digits(bits.saturating_mul(exponent.unsigned_abs().into()))?;
            Ok(RuntimeValue::Number(num_traits::Pow::pow(
                n.clone(),
                exponent,
            )))
        }
        (RuntimeValue::Number(n), "round-to") => {
            let a = eval_arg(args, "decimal-places", 0, ctx)?;
            let a = as_number(&a)?;
            if !a.is_integer() {
                return Err(MelocDiagnostic::type_mismatch(
                    "decimal-places must be a whole number",
                ));
            }
            let places = num_traits::ToPrimitive::to_i32(&a)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("decimal-places out of range"))?;
            check_digits(u64::from(places.unsigned_abs()) * 4)?;
            let factor = num_traits::Pow::pow(rat(10), places);
            Ok(RuntimeValue::Number((n.clone() * &factor).round() / factor))
        }
        (RuntimeValue::Number(n), "clamp") => {
            let min = eval_arg(args, "min", 0, ctx)?;
            let min = as_number(&min)?;
            let max = eval_arg(args, "max", 1, ctx)?;
            let max = as_number(&max)?;
            if min > max {
                return Err(MelocDiagnostic::invalid_module(
                    "clamp min cannot be greater than max",
                ));
            }
            if n < &min {
                Ok(RuntimeValue::Number(min))
            } else if n > &max {
                Ok(RuntimeValue::Number(max))
            } else {
                Ok(RuntimeValue::Number(n.clone()))
            }
        }
        (RuntimeValue::Number(n), "with-thousand-separators") => {
            Ok(RuntimeValue::Text(with_thousand_separators(n)))
        }
        (RuntimeValue::Text(s), "contains") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(s.contains(&a)))
        }
        (RuntimeValue::Text(s), "ends-with") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(s.ends_with(&a)))
        }
        (RuntimeValue::Text(s), "starts-with") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(s.starts_with(&a)))
        }
        (RuntimeValue::Text(s), "add") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            match a {
                RuntimeValue::Text(a) => Ok(RuntimeValue::Text(format!("{s}{a}"))),
                _ => Err(MelocDiagnostic::invalid_module(
                    "text.add requires a text argument",
                )),
            }
        }
        (RuntimeValue::Text(s), "replace-first") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let occurrence = as_text(&occurrence)?;
            let replacement = replacement_text(args, ctx)?;
            Ok(RuntimeValue::Text(s.replacen(&occurrence, &replacement, 1)))
        }
        (RuntimeValue::Text(s), "replace") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let occurrence = as_text(&occurrence)?;
            let replacement = replacement_text(args, ctx)?;
            match present_arg(args, "count", 2, ctx)? {
                None => Ok(RuntimeValue::Text(s.replace(&occurrence, &replacement))),
                Some(count) => {
                    let count = replacement_count(&count)?;
                    Ok(RuntimeValue::Text(s.replacen(
                        &occurrence,
                        &replacement,
                        count,
                    )))
                }
            }
        }
        (RuntimeValue::Text(s), "replace-all") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let occurrence = as_text(&occurrence)?;
            let replacement = replacement_text(args, ctx)?;
            Ok(RuntimeValue::Text(s.replace(&occurrence, &replacement)))
        }
        (RuntimeValue::Text(s), "lowercase") => Ok(RuntimeValue::Text(s.to_lowercase())),
        (RuntimeValue::Text(s), "uppercase") => Ok(RuntimeValue::Text(s.to_uppercase())),
        (RuntimeValue::Text(s), "capitalized") => Ok(RuntimeValue::Text(capitalize(s))),
        (RuntimeValue::Text(s), "spaces-collapsed") => Ok(RuntimeValue::Text(collapse_spaces(s))),
        (RuntimeValue::Text(s), "split") => {
            let by = eval_arg(args, "by", 0, ctx)?;
            let by = as_text(&by)?;
            Ok(RuntimeValue::List(
                s.split(&by)
                    .map(|part| RuntimeValue::Text(part.to_string()).empty_as_none())
                    .collect(),
            ))
        }
        (RuntimeValue::List(items), "get") => {
            let index = eval_arg(args, "index", 0, ctx)?;
            let index_value = as_number(&index)?;
            if !index_value.is_integer() || index_value < rat(0) {
                return Err(MelocDiagnostic::type_mismatch(
                    "list index must be a non-negative whole number",
                ));
            }
            let index = num_traits::ToPrimitive::to_usize(&index_value)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("list index out of range"))?;
            if index == 0 || index > items.len() {
                return Err(MelocDiagnostic::invalid_module("list index out of range"));
            }
            Ok(items[index - 1].clone())
        }
        (RuntimeValue::List(items), "add") => {
            let item = eval_arg(args, "item", 0, ctx)?;
            check_item(items, &item, "add")?;
            let mut new_items = items.clone();
            new_items.push(item);
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "set") => {
            let index = eval_arg(args, "index", 0, ctx)?;
            let index_value = as_number(&index)?;
            if !index_value.is_integer() || index_value < rat(0) {
                return Err(MelocDiagnostic::type_mismatch(
                    "list index must be a non-negative whole number",
                ));
            }
            let index = num_traits::ToPrimitive::to_usize(&index_value)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("list index out of range"))?;
            let value = eval_arg(args, "value", 1, ctx)?;
            if index == 0 || index > items.len() {
                return Err(MelocDiagnostic::invalid_module("list index out of range"));
            }
            check_item(items, &value, "set")?;
            let mut new_items = items.clone();
            new_items[index - 1] = value;
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "replace-all") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let replacement = eval_arg(args, "replacement", 1, ctx)?;
            let mut new_items = items.clone();
            for item in &mut new_items {
                if values_equal(item, &occurrence) {
                    *item = replacement.clone();
                }
            }
            check_item(items, &occurrence, "replace")?;
            check_item(items, &replacement, "replace")?;
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "replace") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let replacement = eval_arg(args, "replacement", 1, ctx)?;
            check_item(items, &occurrence, "replace")?;
            check_item(items, &replacement, "replace")?;
            let count = match present_arg(args, "count", 2, ctx)? {
                None => usize::MAX,
                Some(count) => replacement_count(&count)?,
            };
            let mut new_items = items.clone();
            let mut replaced = 0usize;
            for item in &mut new_items {
                if replaced == count {
                    break;
                }
                if values_equal(item, &occurrence) {
                    *item = replacement.clone();
                    replaced += 1;
                }
            }
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "filter") => {
            Ok(RuntimeValue::List(matching_items(items, name, args, ctx)?))
        }
        (RuntimeValue::List(items), "count-filtered") => Ok(RuntimeValue::Number(
            BigRational::from_integer(matching_items(items, name, args, ctx)?.len().into()),
        )),
        (RuntimeValue::List(items), "transform") => {
            if args.is_empty() {
                return Err(MelocDiagnostic::invalid_module(
                    "transform requires an it-expression",
                ));
            }
            let expr = &args[0].1;
            let mut result = Vec::new();
            for item in items {
                let mut new_ctx = ctx.clone();
                new_ctx.it = Some(item.clone());
                result.push(eval(expr, &new_ctx)?);
            }
            Ok(RuntimeValue::List(result))
        }
        (RuntimeValue::List(items), "every") => {
            if args.is_empty() {
                return Err(MelocDiagnostic::invalid_module(
                    "every requires an it-expression",
                ));
            }
            let cond_expr = &args[0].1;
            let mut all = true;
            for item in items {
                let mut new_ctx = ctx.clone();
                new_ctx.it = Some(item.clone());
                if !as_assertion(&eval(cond_expr, &new_ctx)?)? {
                    all = false;
                    break;
                }
            }
            Ok(RuntimeValue::Assertion(all))
        }
        (RuntimeValue::List(items), "sum") => {
            if !args.is_empty() {
                return Err(MelocDiagnostic::invalid_module(
                    "list.sum takes no arguments",
                ));
            }
            let mut total = BigRational::from_integer(num_bigint::BigInt::from(0));
            for item in items {
                let RuntimeValue::Number(n) = item else {
                    return Err(MelocDiagnostic::type_mismatch(
                        "list.sum requires all items to be numbers",
                    ));
                };
                total = total + n;
            }
            Ok(RuntimeValue::Number(total))
        }
        (RuntimeValue::List(items), "join-as-text") => {
            let separator = eval_arg(args, "separator", 0, ctx)?;
            let RuntimeValue::Text(separator) = separator else {
                return Err(MelocDiagnostic::type_mismatch(
                    "join-as-text separator must be text",
                ));
            };
            Ok(RuntimeValue::Text(join_items(items, &separator)?))
        }
        (RuntimeValue::List(a), "join") => {
            let b = eval_arg(args, "list", 0, ctx)?;
            match b {
                RuntimeValue::List(items) => {
                    let mut result = a.clone();
                    result.extend(items);
                    Ok(RuntimeValue::List(result))
                }
                _ => Err(MelocDiagnostic::invalid_module("join requires a list")),
            }
        }
        (base, attr) if args.is_empty() => attribute(base, attr),
        _ => Err(MelocDiagnostic::invalid_module(format!(
            "unknown method '{name}' on value"
        ))),
    }
}

/// Constructor `repeated-list(value, count)`.
pub(crate) fn repeated_list(
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Result<RuntimeValue> {
    let value = eval_arg(args, "value", 0, ctx)?;
    let count = as_number(&eval_arg(args, "count", 1, ctx)?)?;
    if !count.is_integer() || count < rat(1) {
        return Err(MelocDiagnostic::type_mismatch(
            "repeated-list count must be a whole number greater than or equal to 1",
        ));
    }
    let count = num_traits::ToPrimitive::to_usize(&count)
        .ok_or_else(|| MelocDiagnostic::type_mismatch("repeated-list count out of range"))?;
    if size(&value).saturating_mul(count) > MAX_ITEMS {
        return Err(MelocDiagnostic::type_mismatch(format!(
            "repeated-list is too long: this interpreter admits at most {MAX_ITEMS} items, \
             including the nested ones"
        )));
    }
    Ok(RuntimeValue::List(vec![value; count]))
}

/// Items for which the it expression resolves to `yes`.
fn matching_items(
    items: &[RuntimeValue],
    name: &str,
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Result<Vec<RuntimeValue>> {
    let Some((_, cond)) = args.first() else {
        return Err(MelocDiagnostic::invalid_module(format!(
            "{name} requires an it-expression"
        )));
    };
    let mut result = Vec::new();
    for item in items {
        let mut item_ctx = ctx.clone();
        item_ctx.it = Some(item.clone());
        if as_assertion(&eval(cond, &item_ctx)?)? {
            result.push(item.clone());
        }
    }
    Ok(result)
}

/// An optional argument, where passing `none` is the same as omitting it.
fn present_arg(
    args: &[(Option<String>, Expr)],
    named: &str,
    pos: usize,
    ctx: &EvalContext,
) -> Result<Option<RuntimeValue>> {
    Ok(eval_optional_arg(args, named, pos, ctx)?.filter(|v| *v != RuntimeValue::None))
}

/// The `replacement` input of text functions; when absent, it removes the text.
fn replacement_text(args: &[(Option<String>, Expr)], ctx: &EvalContext) -> Result<String> {
    present_arg(args, "replacement", 1, ctx)?.map_or(Ok(String::new()), |v| as_text(&v))
}

/// Rejects a value whose type cannot live in the list. `none` is accepted here
/// because only the static checker knows whether the item type is optional.
fn check_item(items: &[RuntimeValue], value: &RuntimeValue, action: &str) -> Result<()> {
    let mut candidate = items.to_vec();
    candidate.push(value.clone());
    if Type::of_value(&RuntimeValue::List(candidate)).is_none() {
        return Err(MelocDiagnostic::type_mismatch(format!(
            "cannot {action} item: {} does not match the item type",
            crate::validation::runtime_type_name(value)
        )));
    }
    Ok(())
}

fn bigint_nth_root(value: &num_bigint::BigInt, degree: u32) -> Option<num_bigint::BigInt> {
    use num_traits::Signed;
    let target = value.abs();
    if target == num_bigint::BigInt::from(0) {
        return Some(num_bigint::BigInt::from(0));
    }
    let shift = target.bits() / u64::from(degree) + 1;
    let mut lo = num_bigint::BigInt::from(0);
    let mut hi = num_bigint::BigInt::from(1) << shift;
    while lo <= hi {
        let mid = (&lo + &hi) / num_bigint::BigInt::from(2);
        match mid.pow(degree).cmp(&target) {
            std::cmp::Ordering::Equal => return Some(mid),
            std::cmp::Ordering::Less => lo = mid + num_bigint::BigInt::from(1),
            std::cmp::Ordering::Greater => hi = mid - num_bigint::BigInt::from(1),
        }
    }
    None
}

fn collapse_spaces(s: &str) -> String {
    let mut result = String::new();
    let mut previous_was_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !previous_was_space {
                result.push(' ');
                previous_was_space = true;
            }
        } else {
            result.push(ch);
            previous_was_space = false;
        }
    }
    result
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut result: String = first.to_uppercase().collect();
    result.push_str(chars.as_str());
    result
}

/// Largest list that `repeated-list` builds, counting nested items.
const MAX_ITEMS: usize = 1_000_000;

/// Largest number that `power` and `round-to` calculate, in binary digits:
/// about 300 000 decimal ones.
const MAX_BITS: u64 = 1_000_000;

fn check_digits(bits: u64) -> Result<()> {
    if bits > MAX_BITS {
        return Err(MelocDiagnostic::type_mismatch(
            "the result has too many digits for this interpreter",
        ));
    }
    Ok(())
}

/// Number of simple values that a value holds.
fn size(value: &RuntimeValue) -> usize {
    match value {
        RuntimeValue::List(items) => items.iter().map(size).sum(),
        RuntimeValue::Structure { fields, .. } => fields.iter().map(|(_, v)| size(v)).sum(),
        _ => 1,
    }
}

fn join_items(items: &[RuntimeValue], separator: &str) -> Result<String> {
    let parts = items.iter().map(|item| match item {
        RuntimeValue::None => Err(MelocDiagnostic::type_mismatch(
            "a none item cannot be converted into text",
        )),
        RuntimeValue::List(items) => join_items(items, ""),
        other => Ok(other.to_text()),
    });
    Ok(parts.collect::<Result<Vec<_>>>()?.join(separator))
}

fn as_number(v: &RuntimeValue) -> Result<BigRational> {
    match v {
        RuntimeValue::Number(n) => Ok(n.clone()),
        _ => Err(MelocDiagnostic::invalid_module("expected a number")),
    }
}

/// Formats a number with thousand separators following ISO 80000-1: groups of
/// three digits in the integer part separated by a space; sign and fractional
/// part (including canonical repeating form) are preserved unchanged.
fn with_thousand_separators(n: &BigRational) -> String {
    let text = RuntimeValue::Number(n.clone()).to_text();
    let (sign, rest) = if let Some(rest) = text.strip_prefix('-') {
        ("-", rest)
    } else {
        ("", text.as_str())
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let grouped: String = int_part
        .chars()
        .rev()
        .collect::<Vec<_>>()
        .chunks(3)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .rev()
        .collect();
    match frac_part {
        Some(frac) => format!("{sign}{grouped}.{frac}"),
        None => format!("{sign}{grouped}"),
    }
}

/// The characters of a text as a person sees them: extended grapheme clusters.
pub(crate) fn characters(text: &str) -> impl Iterator<Item = &str> {
    text.graphemes(true)
}

fn replacement_count(value: &RuntimeValue) -> Result<usize> {
    let value = as_number(value)?;
    if !value.is_integer() || value < rat(1) {
        return Err(MelocDiagnostic::type_mismatch(
            "replacement count must be a whole number greater than or equal to 1",
        ));
    }
    num_traits::ToPrimitive::to_usize(&value)
        .ok_or_else(|| MelocDiagnostic::type_mismatch("replacement count out of range"))
}

fn as_text(v: &RuntimeValue) -> Result<String> {
    match v {
        RuntimeValue::Text(s) => Ok(s.clone()),
        _ => Err(MelocDiagnostic::type_mismatch(format!(
            "expected a text, found {}",
            crate::validation::runtime_type_name(v)
        ))),
    }
}
