//! Native properties, functions and helpers.

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::value::{RuntimeValue, decimals};
use num_rational::BigRational;
use unicode_normalization::{UnicodeNormalization, is_nfc};
use unicode_segmentation::UnicodeSegmentation;

use super::alphabet::Place;
use super::evaluator::{
    EvalContext, as_assertion, eval, eval_arg, eval_optional_arg, parse_rational, rat, values_equal,
};
use super::parser::Expr;
use super::types::{Type, bind};

pub(crate) fn attribute(base: &RuntimeValue, name: &str) -> Result<RuntimeValue> {
    match base {
        RuntimeValue::Number(n) => match name {
            "absolute" => Ok(RuntimeValue::Number(num_traits::Signed::abs(n))),
            "round" => Ok(RuntimeValue::Number(n.round())),
            "round-down" => Ok(RuntimeValue::Number(n.floor())),
            "round-up" => Ok(RuntimeValue::Number(n.ceil())),
            "as-text" => {
                check_writable(base)?;
                Ok(RuntimeValue::Text(base.to_text()))
            }
            "is-even" => Ok(RuntimeValue::Assertion(n.clone() % rat(2) == rat(0))),
            "is-odd" => Ok(RuntimeValue::Assertion(
                n.is_integer() && n.clone() % rat(2) != rat(0),
            )),
            _ => Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownMember,
                format!("unknown number property '{name}'"),
            )),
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
                Ok(number.map_or(RuntimeValue::None, RuntimeValue::Number))
            }
            "as-assertion" => match s.as_str() {
                "yes" => Ok(RuntimeValue::Assertion(true)),
                "no" => Ok(RuntimeValue::Assertion(false)),
                _ => Ok(RuntimeValue::None),
            },
            _ => Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownMember,
                format!("unknown text property '{name}'"),
            )),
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
                        return Err(MelocDiagnostic::new(
                            ErrorCode::TypeMismatch,
                            "list.sum requires all items to be numbers",
                        ));
                    };
                    total = total + n;
                    check_number(&total)?;
                }
                Ok(RuntimeValue::Number(total))
            }
            "highest" | "lowest" => {
                let numbers = items.iter().map(as_number).collect::<Result<Vec<_>>>()?;
                let found = if name == "highest" {
                    numbers.into_iter().max()
                } else {
                    numbers.into_iter().min()
                };
                // an empty list is `none`, which has no properties
                Ok(found.map_or(RuntimeValue::None, RuntimeValue::Number))
            }
            "reverse" => {
                let mut reversed = items.clone();
                reversed.reverse();
                Ok(RuntimeValue::List(reversed))
            }
            "as-text" => Ok(RuntimeValue::Text(join_items(items, "")?)),
            _ => Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownMember,
                format!("unknown list property '{name}'"),
            )),
        },
        RuntimeValue::Option { select, .. } => match name {
            "as-text" => Ok(RuntimeValue::Text(base.to_text())),
            _ => Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownMember,
                format!("unknown property '{name}' of select '{select}'"),
            )),
        },
        RuntimeValue::Assertion(_) => match name {
            "as-text" => Ok(RuntimeValue::Text(base.to_text())),
            _ => Err(MelocDiagnostic::new(
                ErrorCode::TypeUnknownMember,
                format!("unknown assertion property '{name}'"),
            )),
        },
        RuntimeValue::None | RuntimeValue::Some => Err(MelocDiagnostic::new(
            ErrorCode::TypeUnknownMember,
            format!(
                "{} has no attributes or functions: '{name}' is not available",
                base.to_meloc()
            ),
        )),
        RuntimeValue::Structure { fields, .. } => {
            match fields.iter().find(|(prop, _)| prop == name) {
                Some((_, value)) => Ok(value.clone()),
                None => Err(MelocDiagnostic::new(
                    ErrorCode::TypeUnknownMember,
                    format!("unknown structure property '{name}'"),
                )),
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
                return Err(MelocDiagnostic::new(
                    ErrorCode::ValueDivisionByZero,
                    "division by zero",
                ));
            }
            Ok(RuntimeValue::Number(n.clone() / a))
        }
        (RuntimeValue::Number(n), "modulo") => {
            let a = eval_arg(args, "by", 0, ctx)?;
            let a = as_number(&a)?;
            if a == rat(0) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::ValueDivisionByZero,
                    "modulo by zero",
                ));
            }
            // the result has the sign of the divisor
            Ok(RuntimeValue::Number((n.clone() % &a + &a) % a))
        }
        (RuntimeValue::Number(n), "root") => {
            let (size, negative, degree) = root_parts(n, args, ctx)?;
            let numerator = size.numer().nth_root(degree);
            let denominator = size.denom().nth_root(degree);
            if &numerator.pow(degree) != size.numer() || &denominator.pow(degree) != size.denom() {
                return Err(no_exact_root(
                    n,
                    degree,
                    "; round it right after the root, such as 'root(2).round-to(4)'",
                ));
            }
            let root = BigRational::new(numerator, denominator);
            Ok(RuntimeValue::Number(if negative { -root } else { root }))
        }
        (RuntimeValue::Number(n), "power") => {
            let a = as_number(&eval_arg(args, "of", 0, ctx)?)?;
            check_whole("of", &a)?;
            if *n == rat(0) && a < rat(0) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::ValueDivisionByZero,
                    "zero cannot have a negative exponent",
                ));
            }
            // 0, 1 and -1 never grow
            if n.is_integer() && n.numer().bits() <= 1 {
                let is_even = (&a / rat(2)).is_integer();
                return Ok(RuntimeValue::Number(
                    if a == rat(0) || (is_even && *n != rat(0)) {
                        rat(1)
                    } else {
                        n.clone()
                    },
                ));
            }
            let exponent = num_traits::ToPrimitive::to_i32(&a).ok_or_else(too_many_digits)?;
            let bits = n.numer().bits().max(n.denom().bits());
            check_digits(bits.saturating_mul(exponent.unsigned_abs().into()))?;
            Ok(RuntimeValue::Number(num_traits::Pow::pow(
                n.clone(),
                exponent,
            )))
        }
        (RuntimeValue::Number(n), "round-to") => {
            let places = decimal_places(args, ctx)?;
            let factor = num_traits::Pow::pow(rat(10), places);
            Ok(RuntimeValue::Number((n.clone() * &factor).round() / factor))
        }
        (RuntimeValue::Number(n), "round-as-text") => number_as_text(n, args, ctx),
        (RuntimeValue::Number(n), "clamp") => {
            let min = eval_arg(args, "min", 0, ctx)?;
            let min = as_number(&min)?;
            let max = eval_arg(args, "max", 1, ctx)?;
            let max = as_number(&max)?;
            if min > max {
                return Err(MelocDiagnostic::new(
                    ErrorCode::ValueOutOfRange,
                    format!(
                        "input 'min' must not be greater than 'max', found {} and {}",
                        RuntimeValue::Number(min.clone()).to_text(),
                        RuntimeValue::Number(max.clone()).to_text()
                    ),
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
        (RuntimeValue::Text(s), "contains") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(!occurrences(s, &a).is_empty()))
        }
        (RuntimeValue::Text(s), "ends-with") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(
                s.ends_with(&a) && Characters::of(s).starts_at(s.len() - a.len()),
            ))
        }
        (RuntimeValue::Text(s), "starts-with") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            let a = as_text(&a)?;
            Ok(RuntimeValue::Assertion(
                s.starts_with(&a) && Characters::of(s).starts_at(a.len()),
            ))
        }
        (RuntimeValue::Text(s), "comes-before") => {
            let a = as_text(&eval_arg(args, "text", 0, ctx)?)?;
            Ok(RuntimeValue::Assertion(Place::of(s) < Place::of(&a)))
        }
        (RuntimeValue::Text(s), "add") => {
            let a = eval_arg(args, "text", 0, ctx)?;
            match a {
                RuntimeValue::Text(a) => Ok(RuntimeValue::Text(format!("{s}{a}"))),
                _ => Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "text.add requires a text argument",
                )),
            }
        }
        (RuntimeValue::Text(s), "replace") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let occurrence = as_text(&occurrence)?;
            let replacement = replacement_text(args, ctx)?;
            let count = match present_arg(args, "count", 2, ctx)? {
                None => usize::MAX,
                Some(count) => replacement_count(&count)?,
            };
            replaced_text(s, &occurrence, &replacement, count)
        }
        (RuntimeValue::Text(s), "lowercase") => Ok(RuntimeValue::Text(s.to_lowercase())),
        (RuntimeValue::Text(s), "uppercase") => Ok(RuntimeValue::Text(s.to_uppercase())),
        (RuntimeValue::Text(s), "capitalized") => Ok(RuntimeValue::Text(capitalize(s))),
        (RuntimeValue::Text(s), "spaces-collapsed") => Ok(RuntimeValue::Text(collapse_spaces(s))),
        (RuntimeValue::Text(s), "split") => {
            let by = eval_arg(args, "by", 0, ctx)?;
            let by = as_text(&by)?;
            let mut parts = Vec::new();
            let mut start = 0;
            for found in occurrences(s, &by) {
                parts.push(&s[start..found]);
                start = found + by.len();
            }
            parts.push(&s[start..]);
            Ok(RuntimeValue::List(
                (parts.into_iter())
                    .map(|part| RuntimeValue::Text(part.to_string()).empty_as_none())
                    .collect(),
            ))
        }
        (RuntimeValue::List(items), "get") => {
            let index = position(items, &eval_arg(args, "index", 0, ctx)?)?;
            Ok(items[index].clone())
        }
        (RuntimeValue::List(items), "add") => {
            let item = eval_arg(args, "item", 0, ctx)?;
            check_item(items, &item, "add")?;
            let mut new_items = items.clone();
            new_items.push(item);
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "set") => {
            let index = position(items, &eval_arg(args, "index", 0, ctx)?)?;
            let value = eval_arg(args, "value", 1, ctx)?;
            check_item(items, &value, "set")?;
            let mut new_items = items.clone();
            new_items[index] = value;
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
        (RuntimeValue::List(items), "contains") => {
            let wanted = eval_arg(args, "item", 0, ctx)?;
            check_item(items, &wanted, "find")?;
            Ok(RuntimeValue::Assertion(
                items.iter().any(|item| values_equal(item, &wanted)),
            ))
        }
        (RuntimeValue::List(items), "sort-ascending" | "sort-descending") => {
            let Some((_, key)) = args.first() else {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    format!("{name} requires an it-expression"),
                ));
            };
            let mut keyed = Vec::new();
            for item in items {
                let mut item_ctx = ctx.clone();
                item_ctx.outer_it = item_ctx.it.replace(item.clone());
                keyed.push((SortKey::of(&eval(key, &item_ctx)?)?, item.clone()));
            }
            // both sorts are stable: ties keep their order
            if name == "sort-ascending" {
                keyed.sort_by(|(a, _), (b, _)| a.cmp(b));
            } else {
                keyed.sort_by(|(a, _), (b, _)| b.cmp(a));
            }
            Ok(RuntimeValue::List(
                keyed.into_iter().map(|(_, item)| item).collect(),
            ))
        }
        (RuntimeValue::List(items), "accumulate") => {
            let bound = bind("list.accumulate", &["start", "step"], args)?;
            let [Some(start), Some(step)] = bound[..] else {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMissingInput,
                    "accumulate requires 'start' and 'step'",
                ));
            };
            let mut accumulated = eval(start, ctx)?;
            for item in items {
                let mut item_ctx = ctx.clone();
                item_ctx.outer_it = item_ctx.it.replace(item.clone());
                item_ctx.accumulated = Some(accumulated);
                accumulated = eval(step, &item_ctx)?;
            }
            Ok(accumulated)
        }
        (RuntimeValue::List(items), "filter") => {
            Ok(RuntimeValue::List(matching_items(items, name, args, ctx)?))
        }
        (RuntimeValue::List(items), "count-filtered") => Ok(RuntimeValue::Number(
            BigRational::from_integer(matching_items(items, name, args, ctx)?.len().into()),
        )),
        (RuntimeValue::List(items), "transform") => {
            if args.is_empty() {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "transform requires an it-expression",
                ));
            }
            let expr = &args[0].1;
            let mut result = Vec::new();
            let mut total = 0usize;
            for item in items {
                let mut new_ctx = ctx.clone();
                new_ctx.outer_it = new_ctx.it.replace(item.clone());
                let value = eval(expr, &new_ctx)?;
                total = total.saturating_add(size(&value));
                check_items(total)?;
                result.push(value);
            }
            Ok(RuntimeValue::List(result))
        }
        (RuntimeValue::List(items), "every" | "at-least-one") => {
            if args.is_empty() {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    format!("{name} requires an it-expression"),
                ));
            }
            let cond_expr = &args[0].1;
            // the first item with this answer decides the result
            let decisive = name == "at-least-one";
            for item in items {
                let mut new_ctx = ctx.clone();
                new_ctx.outer_it = new_ctx.it.replace(item.clone());
                if as_assertion(&eval(cond_expr, &new_ctx)?)? == decisive {
                    return Ok(RuntimeValue::Assertion(decisive));
                }
            }
            Ok(RuntimeValue::Assertion(!decisive))
        }
        (RuntimeValue::List(items), "sum") => {
            if !args.is_empty() {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "list.sum takes no arguments",
                ));
            }
            let mut total = BigRational::from_integer(num_bigint::BigInt::from(0));
            for item in items {
                let RuntimeValue::Number(n) = item else {
                    return Err(MelocDiagnostic::new(
                        ErrorCode::TypeMismatch,
                        "list.sum requires all items to be numbers",
                    ));
                };
                total = total + n;
                check_number(&total)?;
            }
            Ok(RuntimeValue::Number(total))
        }
        (RuntimeValue::List(items), "join-as-text") => {
            let separator = eval_arg(args, "separator", 0, ctx)?;
            let RuntimeValue::Text(separator) = separator else {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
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
                _ => Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "join requires a list",
                )),
            }
        }
        (base, attr) if args.is_empty() => attribute(base, attr),
        _ => Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!("unknown method '{name}' on value"),
        )),
    }
}

/// Constructor `repeated-list(value, count)`.
pub(crate) fn repeated_list(
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Result<RuntimeValue> {
    let value = eval_arg(args, "value", 0, ctx)?;
    let count = as_number(&eval_arg(args, "count", 1, ctx)?)?;
    check_at_least_one("count", &count)?;
    let count = num_traits::ToPrimitive::to_usize(&count).unwrap_or(usize::MAX);
    check_items(size(&value).saturating_mul(count))?;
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
        return Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!("{name} requires an it-expression"),
        ));
    };
    let mut result = Vec::new();
    for item in items {
        let mut item_ctx = ctx.clone();
        item_ctx.outer_it = item_ctx.it.replace(item.clone());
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
        return Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!(
                "cannot {action} item: {} does not match the item type",
                crate::validation::runtime_type_name(value)
            ),
        ));
    }
    Ok(())
}

/// The absolute value of the number, whether it is negative, and the degree.
fn root_parts(
    n: &BigRational,
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Result<(BigRational, bool, u32)> {
    let degree = as_number(&eval_arg(args, "degree", 0, ctx)?)?;
    check_at_least_one("degree", &degree)?;
    let degree = num_traits::ToPrimitive::to_u32(&degree)
        .ok_or_else(|| limit_exceeded("the largest degree of a root is 4294967295"))?;
    let negative = num_traits::Signed::is_negative(n);
    if negative && degree % 2 == 0 {
        return Err(no_exact_root(n, degree, ""));
    }
    Ok((num_traits::Signed::abs(n), negative, degree))
}

fn no_exact_root(n: &BigRational, degree: u32, advice: &str) -> MelocDiagnostic {
    MelocDiagnostic::new(
        ErrorCode::ValueNoExactRoot,
        format!(
            "number {} has no exact root of degree {degree}{advice}",
            RuntimeValue::Number(n.clone()).to_text()
        ),
    )
}

/// A root followed by a rounding, such as `2.root(2).round-to(4)`, is a single
/// operation: the root may have endless decimals, but its rounding is exact.
/// Returns nothing when the formula is not one of them.
pub(crate) fn rounded_root(
    base: &Expr,
    rounding: &str,
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Option<Result<RuntimeValue>> {
    let Expr::MethodCall {
        base,
        name,
        args: root_args,
        mutate: false,
    } = base
    else {
        return None;
    };
    if name != "root"
        || ![
            "round",
            "round-to",
            "round-up",
            "round-down",
            "round-as-text",
        ]
        .contains(&rounding)
    {
        return None;
    }
    let calculate = || {
        let n = as_number(&super::evaluator::eval(base, ctx)?)?;
        let (size, negative, degree) = root_parts(&n, root_args, ctx)?;
        let places = if matches!(rounding, "round-to" | "round-as-text") {
            decimal_places(args, ctx)?
        } else {
            0
        };
        check_digits((u64::from(places.unsigned_abs()) * 4 + 1).saturating_mul(degree.into()))?;
        // twice the root, in units of the last decimal place
        let factor: BigRational = num_traits::Pow::pow(rat(10), places);
        let power: BigRational = num_traits::Pow::pow(rat(2) * &factor, degree) * size;
        let double = power.floor().to_integer().nth_root(degree);
        let exact = BigRational::from_integer(double.pow(degree)) == power;
        let one = || num_bigint::BigInt::from(1);
        let down: num_bigint::BigInt = &double / 2;
        let up = if exact && &double % 2 == num_bigint::BigInt::from(0) {
            down.clone()
        } else {
            &down + one()
        };
        let units = match (rounding, negative) {
            ("round-up", false) | ("round-down", true) => up,
            ("round-up", true) | ("round-down", false) => down,
            _ => (double + one()) / 2,
        };
        let root = BigRational::from_integer(units) / factor;
        let root = if negative { -root } else { root };
        if rounding == "round-as-text" {
            return number_as_text(&root, args, ctx);
        }
        Ok(RuntimeValue::Number(root))
    };
    Some(calculate())
}

/// The `round-as-text` of a number. Without a decimal separator, it uses the
/// point with which every number is written.
fn number_as_text(
    n: &BigRational,
    args: &[(Option<String>, Expr)],
    ctx: &EvalContext,
) -> Result<RuntimeValue> {
    let places = decimal_places(args, ctx)?;
    let point = separator(args, "decimal-separator", 1, ctx)?.unwrap_or_else(|| ".".to_string());
    let thousands = separator(args, "thousands-separator", 2, ctx)?;
    if thousands.as_ref() == Some(&point) {
        return Err(MelocDiagnostic::new(
            ErrorCode::ValueOutOfRange,
            format!(
                "inputs 'decimal-separator' and 'thousands-separator' must be different, \
                 found '{point}' in both"
            ),
        ));
    }
    let shown = usize::try_from(places).unwrap_or(0);
    let factor: BigRational = num_traits::Pow::pow(rat(10), places);
    let rounded = (n * &factor).round() / factor;
    let units: BigRational = rounded * num_traits::Pow::pow(rat(10), shown as i32);
    let units = units.to_integer();
    let digits = units.magnitude().to_string();
    let digits = "0".repeat((shown + 1).saturating_sub(digits.len())) + &digits;
    let (whole, decimals) = digits.split_at(digits.len() - shown);
    let mut text = String::new();
    if units.sign() == num_bigint::Sign::Minus {
        text.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if let Some(thousands) = &thousands
            && index > 0
            && (whole.len() - index) % 3 == 0
        {
            text.push_str(thousands);
        }
        text.push(digit);
    }
    if shown > 0 {
        text.push_str(&point);
        text.push_str(decimals);
    }
    within_limits(RuntimeValue::Text(text))
}

/// A character to divide the digits of a number.
fn separator(
    args: &[(Option<String>, Expr)],
    input: &str,
    pos: usize,
    ctx: &EvalContext,
) -> Result<Option<String>> {
    let Some(value) = present_arg(args, input, pos, ctx)? else {
        return Ok(None);
    };
    let text = as_text(&value)?;
    let mut characters = text.chars();
    match (characters.next(), characters.next()) {
        (Some(c), None) if !c.is_alphanumeric() && c != '-' => Ok(Some(text)),
        _ => Err(MelocDiagnostic::new(
            ErrorCode::ValueOutOfRange,
            format!(
                "input '{input}' must be a single character other than a letter, a digit, \
                 or '-', found '{text}'"
            ),
        )),
    }
}

fn decimal_places(args: &[(Option<String>, Expr)], ctx: &EvalContext) -> Result<i32> {
    let places = as_number(&eval_arg(args, "decimal-places", 0, ctx)?)?;
    check_whole("decimal-places", &places)?;
    let places = num_traits::ToPrimitive::to_i32(&places).ok_or_else(too_many_digits)?;
    check_digits(u64::from(places.unsigned_abs()) * 4)?;
    Ok(places)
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

/// Largest list that a formula builds, counting nested items.
const MAX_ITEMS: usize = 1_000_000;

/// Largest text that a formula builds, in bytes.
const MAX_TEXT_BYTES: usize = 10_000_000;

/// Largest number that a formula calculates, in binary digits: about 300 000
/// decimal ones.
const MAX_BITS: u64 = 1_000_000;

/// Rejects the results that are too big. Without it, a few steps of
/// `accumulate` that double a value would exhaust the memory.
pub(crate) fn within_limits(value: RuntimeValue) -> Result<RuntimeValue> {
    let value = match value {
        // joining two texts can put a letter next to its accent
        RuntimeValue::Text(text) => RuntimeValue::Text(unified(text)),
        value => value,
    };
    match &value {
        RuntimeValue::Number(n) => check_number(n)?,
        RuntimeValue::Text(s) => check_text(s.len())?,
        RuntimeValue::List(_) => check_items(size(&value))?,
        _ => {}
    }
    Ok(value)
}

fn check_number(n: &BigRational) -> Result<()> {
    check_digits(n.numer().bits().max(n.denom().bits()))
}

/// Rejects the values with a number that has too many decimals to be written,
/// such as `1.divide(1000000007)`. It can still be used in calculations.
pub(crate) fn check_writable(value: &RuntimeValue) -> Result<()> {
    match value {
        RuntimeValue::Number(n) if decimals(n).is_none() => Err(limit_exceeded(
            "a number is written with at most 300 000 decimals, or 10 000 that repeat; use 'round-to' first",
        )),
        RuntimeValue::List(items) => items.iter().try_for_each(check_writable),
        RuntimeValue::Structure { fields, .. } => fields
            .iter()
            .try_for_each(|(_, value)| check_writable(value)),
        _ => Ok(()),
    }
}

fn check_text(bytes: usize) -> Result<()> {
    if bytes > MAX_TEXT_BYTES {
        return Err(limit_exceeded("a text has at most 10 000 000 bytes"));
    }
    Ok(())
}

fn check_items(items: usize) -> Result<()> {
    if items > MAX_ITEMS {
        return Err(limit_exceeded(
            "a list has at most 1 000 000 items, including the nested ones",
        ));
    }
    Ok(())
}

/// Replaces up to `count` occurrences, after checking the size of the result.
fn replaced_text(
    text: &str,
    occurrence: &str,
    replacement: &str,
    count: usize,
) -> Result<RuntimeValue> {
    let mut found = occurrences(text, occurrence);
    found.truncate(count);
    let kept = text.len() - found.len() * occurrence.len();
    check_text(kept.saturating_add(found.len().saturating_mul(replacement.len())))?;
    let mut result = String::new();
    let mut start = 0;
    for position in found {
        result.push_str(&text[start..position]);
        result.push_str(replacement);
        start = position + occurrence.len();
    }
    result.push_str(&text[start..]);
    Ok(RuntimeValue::Text(result))
}

fn limit_exceeded(limit: &str) -> MelocDiagnostic {
    MelocDiagnostic::new(
        ErrorCode::ValueLimitExceeded,
        format!("the limits of this interpreter do not allow it: {limit}"),
    )
}

fn too_many_digits() -> MelocDiagnostic {
    limit_exceeded("a result has at most about 300 000 decimal digits")
}

fn check_whole(input: &str, value: &BigRational) -> Result<()> {
    if value.is_integer() {
        return Ok(());
    }
    Err(MelocDiagnostic::new(
        ErrorCode::ValueNotWhole,
        format!(
            "input '{input}' must be a whole number, found {}",
            RuntimeValue::Number(value.clone()).to_text()
        ),
    ))
}

fn check_at_least_one(input: &str, value: &BigRational) -> Result<()> {
    check_whole(input, value)?;
    if *value >= rat(1) {
        return Ok(());
    }
    Err(MelocDiagnostic::new(
        ErrorCode::ValueOutOfRange,
        format!(
            "input '{input}' must be greater than or equal to 1, found {}",
            RuntimeValue::Number(value.clone()).to_text()
        ),
    ))
}

/// Turns a 1-based position into an index of `items`.
fn position(items: &[RuntimeValue], value: &RuntimeValue) -> Result<usize> {
    let value = as_number(value)?;
    check_whole("index", &value)?;
    num_traits::ToPrimitive::to_usize(&value)
        .filter(|position| (1..=items.len()).contains(position))
        .map(|position| position - 1)
        .ok_or_else(|| {
            MelocDiagnostic::new(
                ErrorCode::ValuePositionNotFound,
                format!(
                    "the list has no position {}: it has {} item(s)",
                    RuntimeValue::Number(value.clone()).to_text(),
                    items.len()
                ),
            )
        })
}

fn check_digits(bits: u64) -> Result<()> {
    if bits > MAX_BITS {
        return Err(too_many_digits());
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
    let mut result = String::new();
    for (position, item) in items.iter().enumerate() {
        if position > 0 {
            result.push_str(separator);
        }
        match item {
            RuntimeValue::None => {
                return Err(MelocDiagnostic::new(
                    ErrorCode::TypeMismatch,
                    "a none item cannot be converted into text",
                ));
            }
            RuntimeValue::List(items) => result.push_str(&join_items(items, "")?),
            other => {
                check_writable(other)?;
                result.push_str(&other.to_text());
            }
        }
        check_text(result.len())?;
    }
    Ok(result)
}

fn as_number(v: &RuntimeValue) -> Result<BigRational> {
    match v {
        RuntimeValue::Number(n) => Ok(n.clone()),
        _ => Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            "expected a number",
        )),
    }
}

/// What a list is sorted by. The type of the it expression ensures that all the
/// keys of a list are of the same kind.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Number(BigRational),
    Text(Place),
}

impl SortKey {
    fn of(value: &RuntimeValue) -> Result<Self> {
        match value {
            RuntimeValue::Text(text) => Ok(Self::Text(Place::of(text))),
            _ => as_number(value).map(Self::Number),
        }
    }
}

/// Writes in a single way (NFC) the characters that can be encoded in several,
/// such as `é`, so that texts that look the same for that reason are equal.
pub(crate) fn unified(text: String) -> String {
    if is_nfc(&text) {
        text
    } else {
        text.nfc().collect()
    }
}

/// The characters of a text as a person sees them: extended grapheme clusters.
pub(crate) fn characters(text: &str) -> impl Iterator<Item = &str> {
    text.graphemes(true)
}

/// Where the characters of a text start, in bytes.
struct Characters<'a> {
    text: &'a str,
    /// Empty when every byte is a character.
    starts: Vec<usize>,
}

impl<'a> Characters<'a> {
    fn of(text: &'a str) -> Self {
        let starts = if text.is_ascii() {
            Vec::new()
        } else {
            (text.grapheme_indices(true).map(|(start, _)| start)).collect()
        };
        Self { text, starts }
    }

    /// Whether a character starts or the text ends there. The `\n` of a Windows
    /// line break also counts, because authors cannot write `\r`.
    fn starts_at(&self, position: usize) -> bool {
        self.starts.is_empty()
            || position == self.text.len()
            || self.text[..position].ends_with('\r')
            || self.starts.binary_search(&position).is_ok()
    }
}

/// Where each occurrence starts, without overlaps. It only finds whole
/// characters: a person is not found inside the emoji of a family.
fn occurrences(text: &str, wanted: &str) -> Vec<usize> {
    let mut found = Vec::new();
    if wanted.is_empty() || !text.contains(wanted) {
        return found;
    }
    let characters = Characters::of(text);
    let mut from = 0;
    while let Some(position) = text[from..].find(wanted) {
        let start = from + position;
        let end = start + wanted.len();
        if characters.starts_at(start) && characters.starts_at(end) {
            found.push(start);
            from = end;
        } else {
            from = start + text[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

fn replacement_count(value: &RuntimeValue) -> Result<usize> {
    let value = as_number(value)?;
    check_at_least_one("count", &value)?;
    // a count that does not fit is greater than any amount of matches
    Ok(num_traits::ToPrimitive::to_usize(&value).unwrap_or(usize::MAX))
}

fn as_text(v: &RuntimeValue) -> Result<String> {
    match v {
        RuntimeValue::Text(s) => Ok(s.clone()),
        _ => Err(MelocDiagnostic::new(
            ErrorCode::TypeMismatch,
            format!(
                "expected a text, found {}",
                crate::validation::runtime_type_name(v)
            ),
        )),
    }
}
