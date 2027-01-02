//! Static type checker for Meloc formulas.
//!
//! Determines the type of a formula without evaluating it, from the declared
//! types and the signatures in the native registry (`crate::native::NATIVES`).

use super::evaluator::selects_by_name;
use super::parser::{BinOp, Expr, parse_formula};
use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::model::{Select, Structure};
use crate::native::{CONSTRUCTOR, NATIVES, SELECT};
use crate::value::RuntimeValue;
use std::collections::BTreeMap;
use std::fmt;

type Args = [(Option<String>, Expr)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Type {
    /// The type of `none`: valid only where an optional type is expected.
    None,
    /// The type of `some`: valid only in comparisons.
    Some,
    Assertion,
    Number,
    Text,
    List(Box<Type>),
    /// A structure or a select, by name.
    Named(String),
    Optional(Box<Type>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::None => f.write_str("none"),
            Type::Some => f.write_str("some"),
            Type::Assertion => f.write_str("assertion"),
            Type::Number => f.write_str("number"),
            Type::Text => f.write_str("text"),
            Type::List(item) => write!(f, "list({item})"),
            Type::Named(name) => f.write_str(name),
            Type::Optional(inner) => write!(f, "{inner}?"),
        }
    }
}

impl Type {
    /// Reads an already validated type expression.
    pub(crate) fn parse(expr: &str) -> Type {
        Self::parse_generic(expr, &Type::None)
    }

    /// Like `parse`, replacing the signature variable `T` with `item`.
    fn parse_generic(expr: &str, item: &Type) -> Type {
        let expr = expr.trim();
        if let Some(inner) = expr.strip_suffix('?') {
            return Self::parse_generic(inner, item).optional();
        }
        if let Some(inner) = expr
            .strip_prefix("list(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return Type::List(Box::new(Self::parse_generic(inner, item)));
        }
        match expr {
            "assertion" => Type::Assertion,
            "number" => Type::Number,
            "text" => Type::Text,
            "T" => item.clone(),
            name => Type::Named(name.to_string()),
        }
    }

    fn optional(self) -> Type {
        match self {
            Type::None | Type::Optional(_) => self,
            other => Type::Optional(Box::new(other)),
        }
    }

    fn has_optional(&self) -> bool {
        match self {
            Type::None | Type::Optional(_) => true,
            Type::List(item) => item.has_optional(),
            _ => false,
        }
    }

    /// Whether the type is only known to hold `none`, itself or its items.
    fn is_open(&self) -> bool {
        match self {
            Type::None => true,
            Type::List(inner) | Type::Optional(inner) => inner.is_open(),
            _ => false,
        }
    }

    /// Whether every value of this type contains a value of type `name`. Lists
    /// do, because they always have at least one item.
    pub(crate) fn requires(&self, name: &str) -> bool {
        match self {
            Type::Named(own) => own == name,
            Type::List(item) => item.requires(name),
            _ => false,
        }
    }

    /// The error of a value of type `actual` where `self` is expected.
    pub(crate) fn error_code(&self, actual: &Type) -> ErrorCode {
        if *actual == Type::Some {
            ErrorCode::TypeNotAValue
        } else if self.accepts(&actual.without_optional()) {
            ErrorCode::TypePossiblyNone
        } else {
            ErrorCode::TypeMismatch
        }
    }

    fn without_optional(&self) -> Type {
        match self {
            Type::Optional(inner) => inner.without_optional(),
            Type::List(item) => Type::List(Box::new(item.without_optional())),
            other => other.clone(),
        }
    }

    /// The structure held by this type or by the items of its lists.
    fn structure_inside(&self, env: &TypeEnv) -> Option<&str> {
        match self {
            Type::Named(name) if env.structures.contains_key(name) => Some(name),
            Type::List(inner) | Type::Optional(inner) => inner.structure_inside(env),
            _ => None,
        }
    }

    /// Whether a value of type `actual` is valid where `self` is expected.
    pub(crate) fn accepts(&self, actual: &Type) -> bool {
        match (self, actual) {
            (Type::Some, _) | (_, Type::Some) => false,
            (Type::Optional(_), Type::None) => true,
            (Type::Optional(e), Type::Optional(a)) => e.accepts(a),
            (Type::Optional(e), a) => e.accepts(a),
            (Type::List(e), Type::List(a)) => e.accepts(a),
            (e, a) => e == a,
        }
    }

    /// The narrowest type that accepts both types, if there is one.
    pub(crate) fn unify(self, other: Type) -> Option<Type> {
        match (self, other) {
            (Type::Some, _) | (_, Type::Some) => None,
            (Type::None, t) | (t, Type::None) => Some(t.optional()),
            (Type::Optional(a), Type::Optional(b)) => Some(a.unify(*b)?.optional()),
            (Type::Optional(a), b) | (b, Type::Optional(a)) => Some(a.unify(b)?.optional()),
            (Type::List(a), Type::List(b)) => Some(Type::List(Box::new(a.unify(*b)?))),
            (a, b) => (a == b).then_some(a),
        }
    }

    /// The type of a runtime value, or `None` for a multi-type list.
    pub(crate) fn of_value(value: &RuntimeValue) -> Option<Type> {
        Some(match value {
            RuntimeValue::None => Type::None,
            RuntimeValue::Some => Type::Some,
            RuntimeValue::Assertion(_) => Type::Assertion,
            RuntimeValue::Number(_) => Type::Number,
            RuntimeValue::Text(_) => Type::Text,
            RuntimeValue::Structure { name, .. } => Type::Named(name.clone()),
            RuntimeValue::Option { select, .. } => Type::Named(select.clone()),
            RuntimeValue::List(items) => Type::List(Box::new(unify_all(
                items.iter().map(Type::of_value).collect::<Option<_>>()?,
            )?)),
        })
    }
}

/// Unifies the item types of a list. A list of `some` has no valid type.
fn unify_all(types: Vec<Type>) -> Option<Type> {
    let mut types = types.into_iter();
    let first = types.next().unwrap_or(Type::None);
    if first == Type::Some {
        return None;
    }
    types.try_fold(first, Type::unify)
}

/// The different types of `types`, for error messages.
fn type_names(types: &[Type]) -> String {
    let mut names: Vec<String> = Vec::new();
    for name in types.iter().map(|t| format!("[{t}]")) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

/// What a formula can see while being checked.
#[derive(Clone)]
pub(crate) struct TypeEnv<'a> {
    pub(crate) properties: BTreeMap<String, Type>,
    pub(crate) structures: &'a BTreeMap<String, Structure>,
    pub(crate) selects: BTreeMap<String, Select>,
    it: Option<Type>,
    outer_it: Option<Type>,
    accumulated: Option<Type>,
    /// What is known about the properties already checked with `= some`, by
    /// their full name: `phone`, `it` or `it.note`.
    checked: BTreeMap<String, Type>,
}

impl<'a> TypeEnv<'a> {
    pub(crate) fn new(structures: &'a BTreeMap<String, Structure>, selects: &[Select]) -> Self {
        Self {
            properties: BTreeMap::new(),
            structures,
            selects: selects_by_name(selects),
            it: None,
            outer_it: None,
            accumulated: None,
            checked: BTreeMap::new(),
        }
    }

    pub(crate) fn declare(&mut self, name: &str, type_expr: &str) {
        self.properties
            .insert(name.to_string(), Type::parse(type_expr));
    }

    /// The scope of an it expression. Its `it` is another value, so nothing
    /// that was known about the outer one is valid.
    fn with_it(&self, item: Type) -> Self {
        let mut env = self.clone();
        env.forget("outer-it");
        // what was known about `it` is now known about `outer-it`
        for (name, known) in &self.checked {
            if name == "it" || name.starts_with("it.") {
                env.checked.insert(format!("outer-{name}"), known.clone());
            }
        }
        env.forget("it");
        env.outer_it = env.it.replace(item);
        env
    }

    /// The scope of the `step` of `accumulate`.
    fn with_accumulated(&self, item: Type, accumulated: Type) -> Self {
        let mut env = self.with_it(item);
        env.forget("accumulated");
        env.accumulated = Some(accumulated);
        env
    }

    /// Drops what was known about `word`, which now holds another value.
    fn forget(&mut self, word: &str) {
        let inside = format!("{word}.");
        self.checked
            .retain(|name, _| name != word && !name.starts_with(&inside));
    }

    /// What can be seen where `cond` is `yes` (spec §6.8).
    fn narrowed(&self, cond: &Expr) -> Self {
        let mut env = self.clone();
        for property in presence_checks(cond) {
            if let Some((name, Type::Optional(inner))) = checkable(property, &env) {
                env.checked.insert(name, *inner);
            }
        }
        env
    }
}

/// The full name and type of an expression whose type can be narrowed: a
/// property, `it`, or a property of a structure read from one of them.
fn checkable(expr: &Expr, env: &TypeEnv) -> Option<(String, Type)> {
    let name = match expr {
        Expr::Property(name) => name.clone(),
        Expr::PropertyAccess { base, name } => {
            let (base, Type::Named(structure)) = checkable(base, env)? else {
                return None;
            };
            let properties = &env.structures.get(&structure)?.properties;
            properties.iter().find(|p| p.name == *name)?;
            format!("{base}.{name}")
        }
        _ => return None,
    };
    Some((name, infer(expr, env).ok()?))
}

/// The full name of a property, as `checkable` writes it.
fn full_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Property(name) => Some(name.clone()),
        Expr::PropertyAccess { base, name } => Some(format!("{}.{name}", full_name(base)?)),
        _ => None,
    }
}

/// Determines the type of a formula without evaluating it.
pub(crate) fn formula_type(source: &str, env: &TypeEnv) -> Result<Type> {
    infer(&parse_formula(source)?, env)
}

fn invalid<T>(code: ErrorCode, message: impl Into<String>) -> Result<T> {
    Err(MelocDiagnostic::new(code, message))
}

fn infer(expr: &Expr, env: &TypeEnv) -> Result<Type> {
    if let Some(known) = full_name(expr).and_then(|name| env.checked.get(&name)) {
        return Ok(known.clone());
    }
    match expr {
        Expr::Literal(RuntimeValue::Text(text)) if text.is_empty() => Ok(Type::None),
        Expr::InterpolatedText(parts) => {
            for part in parts {
                expect(&Type::Text, part, "interpolation", env)
                    .map_err(|err| interpolation_error(part, env).unwrap_or(err))?;
                if let Some(err) = interpolated_list(part, env) {
                    return Err(err);
                }
            }
            Ok(Type::Text)
        }
        Expr::Literal(value) => Ok(Type::of_value(value).expect("literals have a single type")),
        Expr::Property(name) if name == "it" => env.it.clone().ok_or_else(|| {
            MelocDiagnostic::new(ErrorCode::TypeItNotAvailable, "'it' is not available here")
        }),
        Expr::Property(name) if name == "outer-it" => env.outer_it.clone().ok_or_else(|| {
            MelocDiagnostic::new(
                ErrorCode::TypeItNotAvailable,
                "'outer-it' is only available in an it expression inside another one",
            )
        }),
        Expr::Property(name) if name == "accumulated" => env.accumulated.clone().ok_or_else(|| {
            MelocDiagnostic::new(
                ErrorCode::TypeItNotAvailable,
                "'accumulated' is only available in the 'step' of 'accumulate'",
            )
        }),
        Expr::Property(name) => {
            if let Some(select) = env.selects.get(name) {
                return invalid(
                    ErrorCode::TypeNotAValue,
                    format!(
                        "select '{name}' is not a value; use one of its options, such as '{name}.{}'",
                        select.options[0]
                    ),
                );
            }
            env.properties.get(name).cloned().ok_or_else(|| {
                MelocDiagnostic::new(
                    ErrorCode::TypeUnknownProperty,
                    format!("unknown property '{name}'"),
                )
            })
        }
        Expr::PropertyAccess { base, name } => member(base, name, None, env),
        Expr::MethodCall { mutate: true, .. } => invalid(
            ErrorCode::SyntaxUnexpectedToken,
            "mutation ('//') is not supported",
        ),
        Expr::MethodCall {
            base, name, args, ..
        } => member(base, name, Some(args), env),
        Expr::ListConstructor(items) => {
            if items.is_empty() {
                return Ok(Type::None);
            }
            let types: Vec<Type> = items
                .iter()
                .map(|item| infer(item, env))
                .collect::<Result<_>>()?;
            match unify_all(types.clone()) {
                Some(item) => Ok(Type::List(Box::new(item))),
                None if types.contains(&Type::Some) => {
                    invalid(ErrorCode::TypeNotAValue, "'some' is not a concrete value")
                }
                None => invalid(
                    ErrorCode::TypeMixedTypes,
                    format!(
                        "all the items of a list must have the same type, found {}",
                        type_names(&types)
                    ),
                ),
            }
        }
        Expr::StructureConstructor { name, args } => constructor(name, args, env),
        Expr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expect(&Type::Assertion, cond, "the condition of 'if'", env)?;
            let then_env = env.narrowed(cond);
            let mut else_env = env.clone();
            // with more conditions, any of them could be the one that failed
            if let Some(property) = presence_check(cond)
                && let Some((name, Type::Optional(_))) = checkable(property, env)
            {
                else_env.checked.insert(name, Type::None);
            }
            let then_type = infer(then_branch, &then_env)?;
            let else_type = infer(else_branch, &else_env)?;
            let message =
                format!("'then' and 'else' have different types: [{then_type}] and [{else_type}]");
            match then_type.unify(else_type) {
                Some(t) => Ok(t),
                None => invalid(ErrorCode::TypeMixedTypes, message),
            }
        }
        Expr::Binary { op, left, right } => {
            match op {
                BinOp::Equals | BinOp::NotEquals => {
                    comparable(infer(left, env)?, infer(right, env)?, env)?;
                }
                BinOp::And => {
                    expect(&Type::Assertion, left, "a logic operation", env)?;
                    // the right side is only calculated when the left one is `yes`
                    let env = &env.narrowed(left);
                    expect(&Type::Assertion, right, "a logic operation", env)?;
                }
                BinOp::Or => {
                    expect(&Type::Assertion, left, "a logic operation", env)?;
                    expect(&Type::Assertion, right, "a logic operation", env)?;
                }
                BinOp::Gt | BinOp::Gte | BinOp::Lt | BinOp::Lte => {
                    // each side is only inferred once: it can have more comparisons
                    let check =
                        |found, side| expect_found(&Type::Number, found, side, "a comparison", env);
                    let left_type = infer(left, env)?;
                    if !is_text(&left_type) {
                        check(&left_type, left)?;
                    }
                    let right_type = infer(right, env)?;
                    if is_text(&left_type) && is_text(&right_type) {
                        return invalid(
                            ErrorCode::TypeMismatch,
                            format!(
                                "a comparison expects [number], but found [{left_type}]; to know \
                                 which text goes first in alphabetical order, use 'comes-before'"
                            ),
                        );
                    }
                    check(&left_type, left)?;
                    check(&right_type, right)?;
                }
            }
            if !matches!(op, BinOp::And | BinOp::Or) {
                not_with_itself(left, right, env)?;
            }
            Ok(Type::Assertion)
        }
        Expr::Not(inner) => {
            expect(&Type::Assertion, inner, "a logic operation", env)?;
            Ok(Type::Assertion)
        }
    }
}

/// Two values can only be equal when their types are compatible. Any value can
/// be compared with `none` and `some`.
fn comparable(left: Type, right: Type, env: &TypeEnv) -> Result<()> {
    if left == Type::Some || right == Type::Some || left.clone().unify(right.clone()).is_some() {
        return Ok(());
    }
    let hint = match (left.without_optional(), right.without_optional()) {
        (Type::Named(name), Type::Text) | (Type::Text, Type::Named(name)) => env
            .selects
            .get(&name)
            .and_then(|select| select.options.first())
            .map(|option| format!("; write an option of the select, such as '{name}.{option}'"))
            .unwrap_or_default(),
        _ => String::new(),
    };
    invalid(
        ErrorCode::TypeMismatch,
        format!(
            "an equality needs two values of the same type, but found [{left}] and [{right}]{hint}"
        ),
    )
}

fn expect(expected: &Type, expr: &Expr, place: &str, env: &TypeEnv) -> Result<()> {
    expect_found(expected, &infer(expr, env)?, expr, place, env)
}

/// Like `expect`, when the type of the expression is already known.
fn expect_found(
    expected: &Type,
    actual: &Type,
    expr: &Expr,
    place: &str,
    env: &TypeEnv,
) -> Result<()> {
    if expected.accepts(actual) {
        return Ok(());
    }
    let hint = match actual {
        Type::Optional(inner) if expected.accepts(inner) => {
            condition_hint(expr, expected, env).unwrap_or_else(|| presence_hint(expr, env))
        }
        _ => String::new(),
    };
    invalid(
        expected.error_code(actual),
        format!("{place} expects [{expected}], but found [{actual}]{hint}"),
    )
}

fn is_text(found: &Type) -> bool {
    match found {
        Type::Optional(inner) => **inner == Type::Text,
        _ => *found == Type::Text,
    }
}

/// Comparing a property with itself always gives the same result. It is easy
/// to do in nested it expressions, where `it` hides the outer one.
fn not_with_itself(left: &Expr, right: &Expr, env: &TypeEnv) -> Result<()> {
    let Some(name) = full_name(left).filter(|name| full_name(right).as_ref() == Some(name)) else {
        return Ok(());
    };
    let uses_it = env.outer_it.is_some() && (name == "it" || name.starts_with("it."));
    let hint = if uses_it {
        format!("; to use the item of the outer list, write 'outer-{name}'")
    } else {
        String::new()
    };
    invalid(
        ErrorCode::TypeComparedWithItself,
        format!("'{name}' is compared with itself, so the result is always the same{hint}"),
    )
}

/// The properties that must hold a value for a condition to be `yes`: those
/// written as `property = some`, alone or joined by `and`.
fn presence_checks(cond: &Expr) -> Vec<&Expr> {
    match cond {
        Expr::Binary {
            op: BinOp::And,
            left,
            right,
        } => [presence_checks(left), presence_checks(right)].concat(),
        _ => presence_check(cond).into_iter().collect(),
    }
}

/// The property checked by a condition written exactly as `property = some`.
/// Only `checkable` knows whether it is really a property.
fn presence_check(cond: &Expr) -> Option<&Expr> {
    match cond {
        Expr::Binary {
            op: BinOp::Equals,
            left,
            right,
        } => match (&**left, &**right) {
            (checked, Expr::Literal(RuntimeValue::Some)) => Some(checked),
            _ => None,
        },
        _ => None,
    }
}

/// The error of an interpolated value that may be `none`. Its author did not
/// write the `as-text` that the interpolation adds, so it is not mentioned.
fn interpolation_error(part: &Expr, env: &TypeEnv) -> Option<MelocDiagnostic> {
    let Expr::PropertyAccess { base, .. } = part else {
        return None;
    };
    let base_type = infer(base, env).ok()?;
    if !matches!(base_type, Type::Optional(_)) {
        return None;
    }
    Some(MelocDiagnostic::new(
        ErrorCode::TypePossiblyNone,
        format!(
            "{} cannot be inserted into a text: it is a [{base_type}], which may be none{}",
            interpolated_name(base),
            presence_hint(base, env)
        ),
    ))
}

/// The error of an interpolated list. Its items would be joined without any
/// separator, so that `list(4, 8)` would silently look like 48.
fn interpolated_list(part: &Expr, env: &TypeEnv) -> Option<MelocDiagnostic> {
    let Expr::PropertyAccess { base, .. } = part else {
        return None;
    };
    let base_type = infer(base, env).ok()?;
    if !matches!(base_type, Type::List(_)) {
        return None;
    }
    let name = full_name(base).unwrap_or_else(|| "...".to_string());
    Some(MelocDiagnostic::new(
        ErrorCode::TypeMismatch,
        format!(
            "{} cannot be inserted into a text: it is a [{base_type}]; join its items with a \
             separator, as in '{{{name}.join-as-text(\\\", \\\")}}', or without it, as in \
             '{{{name}.as-text}}'",
            interpolated_name(base)
        ),
    ))
}

fn interpolated_name(base: &Expr) -> String {
    match full_name(base) {
        Some(name) => format!("'{{{name}}}'"),
        None => "a value between braces".to_string(),
    }
}

/// Explains where the `none` comes from when a text is converted or shortened.
fn conversion_reason(expr: &Expr) -> Option<String> {
    let (Expr::PropertyAccess { name, .. } | Expr::MethodCall { name, .. }) = expr else {
        return None;
    };
    let when = match name.as_str() {
        "as-number" => "the text is not a number",
        "as-assertion" => "the text is not 'yes' or 'no'",
        "trimmed" => "the text only has spaces",
        "replace" => "it leaves an empty text",
        _ => return None,
    };
    Some(format!(" because '{name}' returns none when {when}"))
}

fn conversion_hint(expr: &Expr) -> Option<String> {
    let reason = conversion_reason(expr)?;
    let (Expr::PropertyAccess { base, name } | Expr::MethodCall { base, name, .. }) = expr else {
        return None;
    };
    // the arguments of a function are not repeated
    let call = match expr {
        Expr::MethodCall { .. } => format!("{name}(...)"),
        _ => name.clone(),
    };
    Some(match full_name(base) {
        // a derived property cannot use `it`
        Some(base) if base == "it" || base.starts_with("it.") => format!(
            "{reason}; convert all the items first and remove the empty ones, with 'transform({base}.{call}).filter(it = some)'"
        ),
        _ => format!(
            "{reason}; declare the result of '{name}' as a derived property and check it first with 'if ... = some'"
        ),
    })
}

/// Suggests `= some` when the condition of an `if` is another check, such as
/// `name = none`, and writing it that way gives the `expected` type.
fn condition_hint(expr: &Expr, expected: &Type, env: &TypeEnv) -> Option<String> {
    let Expr::If {
        cond,
        then_branch,
        else_branch,
    } = expr
    else {
        return None;
    };
    let (property, holds_a_value) = other_presence_check(cond)?;
    let (name, Type::Optional(inner)) = checkable(property, env)? else {
        return None;
    };
    let (with_value, without_value) = if holds_a_value {
        (then_branch, else_branch)
    } else {
        (else_branch, then_branch)
    };
    let infer_with = |branch: &Expr, known: Type| {
        let mut env = env.clone();
        env.checked.insert(name.clone(), known);
        infer(branch, &env).ok()
    };
    let fixed = infer_with(with_value, *inner)?.unify(infer_with(without_value, Type::None)?)?;
    if !expected.accepts(&fixed) {
        return None;
    }
    let swap = if holds_a_value {
        ""
    } else {
        ", swapping what follows 'then' and 'else'"
    };
    Some(format!(
        "; write it as 'if {name} = some then ... else ...'{swap}"
    ))
}

/// The property checked by a condition equivalent to `property = some` or to
/// `property = none`, and whether it holds a value when the condition is `yes`.
fn other_presence_check(cond: &Expr) -> Option<(&Expr, bool)> {
    let (op, left, right) = match cond {
        Expr::Not(cond) => {
            let (property, holds_a_value) = other_presence_check(cond)?;
            return Some((property, !holds_a_value));
        }
        Expr::Binary { op, left, right } => (op, &**left, &**right),
        _ => return None,
    };
    let is_equal = match op {
        BinOp::Equals => true,
        BinOp::NotEquals => false,
        _ => return None,
    };
    let is_some = |expr: &Expr| match expr {
        Expr::Literal(RuntimeValue::Some) => Some(true),
        Expr::Literal(RuntimeValue::None) => Some(false),
        Expr::Literal(RuntimeValue::Text(text)) if text.is_empty() => Some(false),
        _ => None,
    };
    let (property, is_some) = match (is_some(left), is_some(right)) {
        (None, Some(is_some)) => (left, is_some),
        (Some(is_some), None) => (right, is_some),
        _ => return None,
    };
    Some((property, is_some == is_equal))
}

/// Explains why the whole result of a formula may be `none`, if it is known.
pub(crate) fn possibly_none_note(source: &str, expected: &Type, env: &TypeEnv) -> String {
    let Ok(expr) = parse_formula(source) else {
        return String::new();
    };
    let conversion = || match checkable(&expr, env) {
        Some(_) => None,
        None => conversion_reason(&expr),
    };
    condition_hint(&expr, expected, env)
        .or_else(conversion)
        .unwrap_or_default()
}

fn presence_hint(expr: &Expr, env: &TypeEnv) -> String {
    match expr {
        Expr::Property(name) if name == "it" => {
            "; remove empty items first with 'filter(it = some)'".to_string()
        }
        _ => match checkable(expr, env) {
            Some((name, _)) => {
                format!("; check it first with 'if {name} = some then ... else ...'")
            }
            None => conversion_hint(expr).unwrap_or_else(|| {
                "; declare it as a derived property and check it first with 'if ... = some'"
                    .to_string()
            }),
        },
    }
}

/// Type of `base.name` or `base.name(args)`.
fn member(base: &Expr, name: &str, args: Option<&Args>, env: &TypeEnv) -> Result<Type> {
    if let Expr::Property(select) = base
        && let Some(def) = env.selects.get(select)
    {
        if args.is_none() && def.options.iter().any(|option| option == name) {
            return Ok(Type::Named(select.clone()));
        }
        return invalid(
            ErrorCode::TypeUnknownOption,
            format!(
                "select '{select}' has no option '{name}'; available options: {}",
                def.options.join(", ")
            ),
        );
    }
    let base_type = infer(base, env)?;
    let (type_name, item) = match &base_type {
        Type::None | Type::Some => {
            return invalid(
                ErrorCode::TypeUnknownMember,
                format!("{base_type} has no attributes or functions: '{name}' is not available"),
            );
        }
        Type::Optional(_) => {
            return invalid(
                ErrorCode::TypePossiblyNone,
                format!(
                    "'{name}' is not available on [{base_type}], which may be none{}",
                    presence_hint(base, env)
                ),
            );
        }
        Type::Named(name) if env.selects.contains_key(name) => (SELECT, None),
        Type::Named(structure) => return structure_property(structure, name, args, env),
        Type::Assertion => ("assertion", None),
        Type::Number => ("number", None),
        Type::Text => ("text", None),
        Type::List(item) => ("list", Some((**item).clone())),
    };
    let what = format!("{type_name}.{name}");
    if let Some(item) = &item {
        if matches!(name, "sum" | "highest" | "lowest") && *item != Type::Number {
            return invalid(
                ErrorCode::TypeMismatch,
                format!("{what} requires a list of numbers, found [{base_type}]"),
            );
        }
        if matches!(name, "as-text" | "join-as-text") && item.has_optional() {
            return invalid(
                ErrorCode::TypePossiblyNone,
                format!(
                    "{what} cannot convert [{base_type}], whose items may be none; remove them first with 'filter(it = some)'"
                ),
            );
        }
    }
    if let Some(item) = &item
        && matches!(name, "as-text" | "join-as-text")
        && let Some(structure) = item.structure_inside(env)
    {
        return invalid(
            ErrorCode::TypeNoTextForm,
            format!(
                "{what} cannot convert [{base_type}]: structure '{structure}' has no 'as-text'"
            ),
        );
    }
    native_call(type_name, name, &what, item, args, env)
}

/// Checks a call against its signature in the native registry.
fn native_call(
    type_name: &str,
    name: &str,
    what: &str,
    mut item: Option<Type>,
    args: Option<&Args>,
    env: &TypeEnv,
) -> Result<Type> {
    let Some(def) = NATIVES
        .iter()
        .find(|d| d.type_name == type_name && d.name == name)
    else {
        return invalid(
            ErrorCode::TypeUnknownMember,
            format!("unknown {type_name} property or function '{name}'"),
        );
    };
    let (head, result) = def.signature.split_once(" → ").expect("signature result");
    let params = head.split_once('(').map(|(_, p)| &p[..p.len() - 1]);
    let args = match (params, args) {
        (Some(_), None) => {
            return invalid(
                ErrorCode::TypeMissingParentheses,
                format!("{what} requires its inputs in parentheses"),
            );
        }
        (None, Some(_)) => {
            return invalid(
                ErrorCode::TypeUnexpectedParentheses,
                format!("{what} does not accept parentheses"),
            );
        }
        (_, args) => args.unwrap_or(&[]),
    };

    if name == "accumulate" {
        let item = item.expect("'accumulate' belongs to lists");
        return accumulate(what, item, args, env);
    }
    if params == Some("it expression") {
        let item = item.expect("it expressions belong to lists");
        return it_call(name, what, item, result, args, env);
    }

    let params: Vec<(&str, &str)> = params
        .into_iter()
        .flat_map(|p| p.split(", "))
        .map(|p| p.split_once(": ").expect("signature input"))
        .collect();
    let names: Vec<&str> = params.iter().map(|(name, _)| *name).collect();
    let bound = bind(what, &names, args)?;

    // `T` is still open for `repeated-list` and for lists that only hold none.
    if matches!(item, None | Some(Type::None)) {
        for ((_, type_expr), arg) in params.iter().zip(&bound) {
            if let ("T", Some(arg)) = (*type_expr, arg) {
                let arg_type = infer(arg, env)?;
                let previous = item.clone();
                item = match item {
                    Some(t) => t.unify(arg_type.clone()),
                    None => (arg_type != Type::Some).then_some(arg_type.clone()),
                };
                if item.is_none() {
                    return invalid(
                        ErrorCode::TypeMixedTypes,
                        format!(
                            "{what} received items of different types: {}",
                            type_names(&previous.into_iter().chain([arg_type]).collect::<Vec<_>>())
                        ),
                    );
                }
            }
        }
    }
    let item = item.unwrap_or(Type::None);

    for ((param, type_expr), arg) in params.iter().zip(&bound) {
        let expected = Type::parse_generic(type_expr, &item);
        match arg {
            Some(arg) => expect(&expected, arg, &format!("{what}: input '{param}'"), env)?,
            None if type_expr.ends_with('?') => {}
            None => {
                return invalid(
                    ErrorCode::TypeMissingInput,
                    format!("{what}: missing input '{param}'"),
                );
            }
        }
    }
    Ok(Type::parse_generic(result, &item))
}

/// Checks a list function that receives an it expression.
fn it_call(
    name: &str,
    what: &str,
    item: Type,
    result: &str,
    args: &Args,
    env: &TypeEnv,
) -> Result<Type> {
    let [(None, body)] = args else {
        return invalid(
            ErrorCode::TypeMissingInput,
            format!("{what} requires exactly one it expression"),
        );
    };
    let it_env = env.with_it(item.clone());
    if name == "transform" {
        return match infer(body, &it_env)? {
            Type::Some => invalid(ErrorCode::TypeNotAValue, "'some' is not a concrete value"),
            body_type => Ok(Type::List(Box::new(body_type))),
        };
    }
    if matches!(name, "sort-ascending" | "sort-descending") {
        match infer(body, &it_env)? {
            Type::Number | Type::Text => {}
            actual if is_text(&actual) => expect(&Type::Text, body, what, &it_env)?,
            actual if Type::Number.error_code(&actual) == ErrorCode::TypeMismatch => {
                return invalid(
                    ErrorCode::TypeMismatch,
                    format!("{what} expects [number] or [text], but found [{actual}]"),
                );
            }
            _ => expect(&Type::Number, body, what, &it_env)?,
        }
        return Ok(Type::parse_generic(result, &item));
    }
    expect(&Type::Assertion, body, what, &it_env)?;
    let item = match item {
        Type::Optional(inner)
            if name == "filter"
                && presence_checks(body)
                    .iter()
                    .any(|checked| matches!(checked, Expr::Property(name) if name == "it")) =>
        {
            *inner
        }
        item => item,
    };
    Ok(Type::parse_generic(result, &item))
}

/// Checks `accumulate(start, step)`. The type of `start` is the one of the
/// result, so that `accumulated` has the same type in every step.
fn accumulate(what: &str, item: Type, args: &Args, env: &TypeEnv) -> Result<Type> {
    let bound = bind(what, &["start", "step"], args)?;
    let missing = |name| {
        MelocDiagnostic::new(
            ErrorCode::TypeMissingInput,
            format!("{what}: missing input '{name}'"),
        )
    };
    let start = infer(bound[0].ok_or_else(|| missing("start"))?, env)?;
    let step = bound[1].ok_or_else(|| missing("step"))?;
    if start == Type::Some {
        return invalid(ErrorCode::TypeNotAValue, "'some' is not a concrete value");
    }
    if start.is_open() {
        return invalid(
            ErrorCode::TypeMismatch,
            format!(
                "{what}: input 'start' is [{start}], which does not say what type it will hold; use a property with a declared type"
            ),
        );
    }
    let step_env = env.with_accumulated(item, start.clone());
    expect(&start, step, &format!("{what}: input 'step'"), &step_env)?;
    Ok(start)
}

fn structure_property(
    structure: &str,
    name: &str,
    args: Option<&Args>,
    env: &TypeEnv,
) -> Result<Type> {
    let Some(def) = env.structures.get(structure) else {
        return invalid(
            ErrorCode::TypeUnknownConstructor,
            format!("unknown structure '{structure}'"),
        );
    };
    if args.is_some() {
        return invalid(
            ErrorCode::TypeUnexpectedParentheses,
            format!("'{structure}.{name}' does not accept parentheses"),
        );
    }
    if let Some(property) = def.properties.iter().find(|p| p.name == name) {
        return Ok(Type::parse(&property.type_expr));
    }
    invalid(
        ErrorCode::TypeUnknownMember,
        format!("structure '{structure}' has no property '{name}'"),
    )
}

fn constructor(name: &str, args: &Args, env: &TypeEnv) -> Result<Type> {
    if NATIVES
        .iter()
        .any(|d| d.type_name == CONSTRUCTOR && d.name == name)
    {
        return native_call(CONSTRUCTOR, name, name, None, Some(args), env);
    }
    let Some(structure) = env.structures.get(name) else {
        return invalid(
            ErrorCode::TypeUnknownConstructor,
            format!("unknown structure '{name}'"),
        );
    };
    let names: Vec<&str> = structure
        .properties
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    // by position, reordering the properties would silently swap their values
    if args.iter().any(|(name, _)| name.is_none()) {
        return invalid(
            ErrorCode::TypeUnnamedInput,
            format!(
                "structure '{name}' needs the name of each property: '{name}({}: ...)'",
                names.join(": ..., ")
            ),
        );
    }
    let bound = bind(&format!("structure '{name}'"), &names, args)?;
    for (property, arg) in structure.properties.iter().zip(bound) {
        let place = format!("structure '{name}': property '{}'", property.name);
        let expected = Type::parse(&property.type_expr);
        match arg {
            Some(arg) => expect(&expected, arg, &place, env)?,
            None if expected.accepts(&Type::None) => {}
            None => return invalid(ErrorCode::TypeMissingInput, format!("{place} is missing")),
        }
    }
    Ok(Type::Named(name.to_string()))
}

/// Pairs every parameter with its argument, if given. The parser already
/// rejects calls that mix positional and named arguments.
pub(crate) fn bind<'a>(
    what: &str,
    params: &[&str],
    args: &'a Args,
) -> Result<Vec<Option<&'a Expr>>> {
    let mut bound = vec![None; params.len()];
    for (position, (name, value)) in args.iter().enumerate() {
        let index = match name {
            None => position,
            Some(name) => match params.iter().position(|p| p == name) {
                Some(index) => index,
                None => {
                    return invalid(
                        ErrorCode::TypeUnknownInput,
                        format!(
                            "{what} has no input '{name}'; available inputs: {}",
                            params.join(", ")
                        ),
                    );
                }
            },
        };
        match bound.get_mut(index) {
            None => {
                return invalid(
                    ErrorCode::TypeTooManyInputs,
                    format!(
                        "{what} accepts {} input(s), got {}",
                        params.len(),
                        args.len()
                    ),
                );
            }
            Some(Some(_)) => {
                return invalid(
                    ErrorCode::TypeRepeatedInput,
                    format!("{what}: input '{}' is repeated", params[index]),
                );
            }
            Some(slot) => *slot = Some(value),
        }
    }
    Ok(bound)
}
