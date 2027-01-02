//! Parser for Meloc formulas.

use super::evaluator::parse_rational;
use super::lexer::{TextPart, Token, tokenize};
use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::value::RuntimeValue;
use num_traits::Signed;
use std::fmt;

#[derive(Debug, Clone)]
pub(crate) enum Expr {
    Literal(RuntimeValue),
    /// Text with interpolations; every part resolves to a text.
    InterpolatedText(Vec<Expr>),
    Property(String),
    PropertyAccess {
        base: Box<Expr>,
        name: String,
    },
    MethodCall {
        base: Box<Expr>,
        name: String,
        args: Vec<(Option<String>, Expr)>,
        mutate: bool,
    },
    ListConstructor(Vec<Expr>),
    /// Constructor call for a user-defined structure: `person(name: "world", age: 45)`.
    StructureConstructor {
        name: String,
        args: Vec<(Option<String>, Expr)>,
    },
    If {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Not(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinOp {
    And,
    Or,
    Equals,
    NotEquals,
    Gt,
    Gte,
    Lt,
    Lte,
}

/// The expressions that are directly inside another one.
pub(crate) fn parts(expr: &Expr) -> Vec<&Expr> {
    match expr {
        Expr::Literal(_) | Expr::Property(_) => Vec::new(),
        Expr::InterpolatedText(items) | Expr::ListConstructor(items) => items.iter().collect(),
        Expr::PropertyAccess { base, .. } | Expr::Not(base) => vec![base],
        Expr::MethodCall { base, args, .. } => std::iter::once(&**base)
            .chain(args.iter().map(|(_, arg)| arg))
            .collect(),
        Expr::StructureConstructor { args, .. } => args.iter().map(|(_, arg)| arg).collect(),
        Expr::If {
            cond,
            then_branch,
            else_branch,
        } => vec![cond, then_branch, else_branch],
        Expr::Binary { left, right, .. } => vec![left, right],
    }
}

impl BinOp {
    /// Operations with a lower number need parentheses inside the others.
    fn priority(self) -> u8 {
        match self {
            BinOp::And | BinOp::Or => 1,
            BinOp::Equals | BinOp::NotEquals => 3,
            BinOp::Gt | BinOp::Gte | BinOp::Lt | BinOp::Lte => 4,
        }
    }
}

impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Equals => "=",
            BinOp::NotEquals => "!=",
            BinOp::Gt => ">",
            BinOp::Gte => ">=",
            BinOp::Lt => "<",
            BinOp::Lte => "<=",
        })
    }
}

/// Escapes a formula to write it inside a text. Its braces are already escaped.
fn interpolated(formula: &str) -> String {
    let mut text = String::new();
    let mut characters = formula.chars();
    while let Some(c) = characters.next() {
        match (c, characters.as_str().chars().next()) {
            ('\\', Some(brace @ ('{' | '}'))) => {
                characters.next();
                text.extend(['\\', brace]);
            }
            ('\\', Some(escaped)) => {
                characters.next();
                text.push_str("\\\\");
                if matches!(escaped, '\\' | '"') {
                    text.push('\\');
                }
                text.push(escaped);
            }
            ('"', _) => text.push_str("\\\""),
            _ => text.push(c),
        }
    }
    text
}

/// Writes the formula again, with only the parentheses that it needs.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inside = |expr: &Expr, least: u8| {
            let priority = match expr {
                Expr::If { .. } => 0,
                Expr::Binary { op, .. } => op.priority(),
                Expr::Not(_) => 2,
                // `-7.round` would not be clear
                Expr::Literal(RuntimeValue::Number(n)) if n.is_negative() => 5,
                _ => 6,
            };
            let needs_parentheses = priority < least || matches!(expr, Expr::If { .. });
            if needs_parentheses {
                format!("({expr})")
            } else {
                expr.to_string()
            }
        };
        let list = |args: &[(Option<String>, Expr)]| {
            let args: Vec<String> = (args.iter())
                .map(|(name, arg)| match name {
                    Some(name) => format!("{name}: {arg}"),
                    None => arg.to_string(),
                })
                .collect();
            args.join(", ")
        };
        match self {
            Expr::Literal(value) => f.write_str(&value.to_meloc()),
            Expr::InterpolatedText(parts) => {
                f.write_str("\"")?;
                for part in parts {
                    match part {
                        Expr::Literal(text) => {
                            // without its quotes
                            let text = text.to_meloc();
                            f.write_str(&text[1..text.len() - 1])?;
                        }
                        Expr::PropertyAccess { base, .. } => {
                            write!(f, "{{{}}}", interpolated(&base.to_string()))?;
                        }
                        other => write!(f, "{{{}}}", interpolated(&other.to_string()))?,
                    }
                }
                f.write_str("\"")
            }
            Expr::Property(name) => f.write_str(name),
            Expr::PropertyAccess { base, name } => write!(f, "{}.{name}", inside(base, 6)),
            Expr::MethodCall {
                base,
                name,
                args,
                mutate,
            } => {
                let sign = if *mutate { "//" } else { "." };
                write!(f, "{}{sign}{name}({})", inside(base, 6), list(args))
            }
            Expr::ListConstructor(items) => {
                let items: Vec<String> = items.iter().map(Expr::to_string).collect();
                write!(f, "list({})", items.join(", "))
            }
            Expr::StructureConstructor { name, args } => write!(f, "{name}({})", list(args)),
            Expr::If {
                cond,
                then_branch,
                else_branch,
            } => write!(f, "if {cond} then {then_branch} else {else_branch}"),
            Expr::Binary { op, left, right } => {
                // only a chain of `and`, or of `or`, has no parentheses
                let least = match &**left {
                    Expr::Binary { op: first, .. }
                        if first == op && matches!(op, BinOp::And | BinOp::Or) =>
                    {
                        op.priority()
                    }
                    _ => op.priority() + 1,
                };
                let right = inside(right, op.priority() + 1);
                write!(f, "{} {op} {right}", inside(left, least))
            }
            Expr::Not(inner) => write!(f, "not {}", inside(inner, 2)),
        }
    }
}

/// Most levels of a formula or a type. Each parenthesis, call, operation,
/// `if` or text with interpolations is one level above what it contains.
/// Formulas are read and calculated recursively, so without a limit the
/// deepest ones would exhaust the stack.
pub(crate) const MAX_LEVELS: usize = 100;

pub(crate) fn too_deep() -> MelocDiagnostic {
    MelocDiagnostic::new(
        ErrorCode::SyntaxTooDeep,
        format!(
            "the limits of this interpreter do not allow it: a formula or a type has at most \
             {MAX_LEVELS} levels; divide the formula into several derived properties"
        ),
    )
}

pub(crate) fn parse_formula(source: &str) -> Result<Expr> {
    parse_levels(source).map(|(expr, _)| expr)
}

/// Parses a formula and counts its levels.
fn parse_levels(source: &str) -> Result<(Expr, usize)> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr()?;
    if parser.pos + 1 != parser.tokens.len() {
        return Err(parser.unexpected("an operation or the end of the formula"));
    }
    Ok((expr, parser.levels))
}

/// Builds a text; an interpolated `{x}` is `x.as-text`. Lists are rejected
/// when the types are checked.
fn text_expr(parts: Vec<TextPart>) -> Result<(Expr, usize)> {
    let literal = |text: String| Expr::Literal(RuntimeValue::Text(super::native::unified(text)));
    if let [TextPart::Literal(text)] = parts.as_slice() {
        return Ok((literal(text.clone()), 0));
    }
    let mut levels = 0;
    let parts = parts
        .into_iter()
        .map(|part| match part {
            TextPart::Literal(text) => Ok(literal(text)),
            TextPart::Formula(source) => {
                let (expr, inner) = parse_levels(&source)?;
                levels = levels.max(inner);
                Ok(Expr::PropertyAccess {
                    base: Box::new(expr),
                    name: "as-text".to_string(),
                })
            }
        })
        .collect::<Result<_>>()?;
    Ok((Expr::InterpolatedText(parts), levels + 1))
}

pub(crate) struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    /// Expressions being read, one inside another.
    depth: usize,
    /// Levels of the last expression read.
    levels: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
            levels: 0,
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn unexpected(&self, expected: &str) -> MelocDiagnostic {
        match self.peek() {
            Token::Eof => MelocDiagnostic::new(
                ErrorCode::SyntaxUnexpectedEnd,
                format!("the formula ends where {expected} was expected"),
            ),
            found => MelocDiagnostic::new(
                ErrorCode::SyntaxUnexpectedToken,
                format!("found {found} where {expected} was expected"),
            ),
        }
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.nested(Self::parse_if)
    }

    /// Reads an expression that is inside another one.
    fn nested(&mut self, read: impl FnOnce(&mut Self) -> Result<Expr>) -> Result<Expr> {
        // the formula itself is not inside another expression
        if self.depth > MAX_LEVELS {
            return Err(too_deep());
        }
        self.depth += 1;
        let expr = read(self);
        self.depth -= 1;
        expr
    }

    /// Adds one level above expressions with up to `inner` levels.
    fn add_level(&mut self, inner: usize) -> Result<()> {
        self.levels = inner + 1;
        if self.levels > MAX_LEVELS {
            return Err(too_deep());
        }
        Ok(())
    }

    fn parse_if(&mut self) -> Result<Expr> {
        if let Token::Ident(k) = self.peek().clone()
            && k == "if"
        {
            self.advance();
            let cond = self.parse_expr()?;
            let mut inner = self.levels;
            self.expect_ident("then")?;
            let then_branch = self.parse_expr()?;
            inner = inner.max(self.levels);
            self.expect_ident("else")?;
            let else_branch = self.parse_expr()?;
            self.add_level(inner.max(self.levels))?;
            return Ok(Expr::If {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
            });
        }
        self.parse_logic()
    }

    /// Reads a chain of `and`, or one of `or`. None of them goes first, so both
    /// need parentheses to be together.
    fn parse_logic(&mut self) -> Result<Expr> {
        let mut left = self.parse_not()?;
        let mut chained = None;
        loop {
            let op = match self.peek() {
                Token::Ident(k) if k == "and" => BinOp::And,
                Token::Ident(k) if k == "or" => BinOp::Or,
                _ => return Ok(left),
            };
            if let Some(first) = chained.filter(|first| *first != op) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::SyntaxAmbiguousOperation,
                    format!(
                        "'and' and 'or' cannot be mixed without parentheses: \
                         write '(a {first} b) {op} c' or 'a {first} (b {op} c)'"
                    ),
                ));
            }
            chained = Some(op);
            self.advance();
            let inner = self.levels;
            let right = self.parse_not()?;
            self.add_level(inner.max(self.levels))?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    /// `not a = b` denies the whole operation: `not (a = b)`.
    fn parse_not(&mut self) -> Result<Expr> {
        if matches!(self.peek(), Token::Ident(k) if k == "not") {
            self.advance();
            let denied = self.nested(Self::parse_not)?;
            self.add_level(self.levels)?;
            return Ok(Expr::Not(Box::new(denied)));
        }
        self.parse_equality()
    }

    fn parse_equality(&mut self) -> Result<Expr> {
        let left = self.parse_comparison()?;
        let op = match self.peek() {
            Token::Equals => BinOp::Equals,
            Token::NotEquals => BinOp::NotEquals,
            _ => return Ok(left),
        };
        self.advance();
        let inner = self.levels;
        let right = self.parse_comparison()?;
        self.add_level(inner.max(self.levels))?;
        if matches!(self.peek(), Token::Equals | Token::NotEquals) {
            return Err(MelocDiagnostic::new(
                ErrorCode::SyntaxAmbiguousOperation,
                "chained equalities need parentheses: \
                 write '(a = b) = c', or 'a = b and b = c' to compare all of them",
            ));
        }
        Ok(Expr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_comparison(&mut self) -> Result<Expr> {
        let mut left = self.parse_postfix()?;
        loop {
            let op = match self.peek() {
                Token::Gt => BinOp::Gt,
                Token::Gte => BinOp::Gte,
                Token::Lt => BinOp::Lt,
                Token::Lte => BinOp::Lte,
                _ => break,
            };
            self.advance();
            let inner = self.levels;
            let right = self.parse_postfix()?;
            self.add_level(inner.max(self.levels))?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek().clone() {
                Token::Dot => {
                    let inner = self.levels;
                    self.advance();
                    let name = self.expect_ident_value()?;
                    if self.peek() == &Token::LParen {
                        self.advance();
                        let args = self.parse_args()?;
                        self.add_level(inner.max(self.levels))?;
                        self.expect(&Token::RParen)?;
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args,
                            mutate: false,
                        };
                    } else {
                        self.add_level(inner)?;
                        expr = Expr::PropertyAccess {
                            base: Box::new(expr),
                            name,
                        };
                    }
                }
                Token::SlashSlash => {
                    let inner = self.levels;
                    self.advance();
                    let name = self.expect_ident_value()?;
                    if self.peek() == &Token::LParen {
                        self.advance();
                        let args = self.parse_args()?;
                        self.add_level(inner.max(self.levels))?;
                        self.expect(&Token::RParen)?;
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args,
                            mutate: true,
                        };
                    } else {
                        // mutation of attribute; treat as method with no args
                        self.add_level(inner)?;
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args: Vec::new(),
                            mutate: true,
                        };
                    }
                }
                Token::LParen => {
                    // Structure constructor: `person(name: "world", age: 45)`.
                    if let Expr::Property(name) = expr {
                        self.advance();
                        let args = self.parse_args()?;
                        self.add_level(self.levels)?;
                        self.expect(&Token::RParen)?;
                        expr = Expr::StructureConstructor { name, args };
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        self.levels = 0;
        match self.peek().clone() {
            Token::Number(n) => {
                self.advance();
                let value = parse_rational(&n)?;
                Ok(Expr::Literal(RuntimeValue::Number(value)))
            }
            Token::Text(parts) => {
                self.advance();
                let (expr, levels) = text_expr(parts)?;
                self.levels = levels;
                Ok(expr)
            }
            Token::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.add_level(self.levels)?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }
            Token::Minus => {
                self.advance();
                if let Token::Number(n) = self.peek().clone() {
                    self.advance();
                    let value = parse_rational(&n)?;
                    Ok(Expr::Literal(RuntimeValue::Number(-value)))
                } else {
                    Err(self.unexpected("a number after '-'"))
                }
            }
            // only the right side of an equality or a comparison gets here
            Token::Ident(name) if name == "not" => Err(MelocDiagnostic::new(
                ErrorCode::SyntaxAmbiguousOperation,
                "'not' needs parentheses on the right side of an operation: write 'a = (not b)'",
            )),
            Token::Ident(name) if ["and", "else", "if", "or", "then"].contains(&name.as_str()) => {
                Err(self.unexpected("a value"))
            }
            Token::Ident(name) => {
                self.advance();
                if name == "list" && self.peek() == &Token::LParen {
                    self.advance();
                    let mut items = Vec::new();
                    let mut inner = 0;
                    if self.peek() != &Token::RParen {
                        loop {
                            items.push(self.parse_expr()?);
                            inner = inner.max(self.levels);
                            if self.peek() == &Token::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.add_level(inner)?;
                    self.expect(&Token::RParen)?;
                    Ok(Expr::ListConstructor(items))
                } else if name == "none" {
                    Ok(Expr::Literal(RuntimeValue::None))
                } else if name == "some" {
                    Ok(Expr::Literal(RuntimeValue::Some))
                } else if name == "yes" {
                    Ok(Expr::Literal(RuntimeValue::Assertion(true)))
                } else if name == "no" {
                    Ok(Expr::Literal(RuntimeValue::Assertion(false)))
                } else {
                    Ok(Expr::Property(name))
                }
            }
            _ => Err(self.unexpected("a value")),
        }
    }

    /// Afterwards, `levels` holds the levels of the deepest argument.
    fn parse_args(&mut self) -> Result<Vec<(Option<String>, Expr)>> {
        let mut args = Vec::new();
        let mut inner = 0;
        self.levels = 0;
        if self.peek() == &Token::RParen {
            return Ok(args);
        }
        let mut saw_named = false;
        let mut saw_positional = false;
        loop {
            if self.peek() == &Token::Minus
                && let Some(Token::Ident(name)) = self.tokens.get(self.pos + 1)
            {
                return Err(MelocDiagnostic::new(
                    ErrorCode::SyntaxUnexpectedToken,
                    format!(
                        "invalid argument '-{name}': named arguments are written as '{name}: value'"
                    ),
                ));
            }
            if let Token::Ident(name) = self.peek().clone() {
                if self.tokens.get(self.pos + 1) == Some(&Token::Colon) {
                    saw_named = true;
                    self.advance(); // name
                    self.advance(); // colon
                    let value = self.parse_expr()?;
                    args.push((Some(name), value));
                } else {
                    saw_positional = true;
                    let value = self.parse_expr()?;
                    args.push((None, value));
                }
            } else {
                saw_positional = true;
                let value = self.parse_expr()?;
                args.push((None, value));
            }
            inner = inner.max(self.levels);
            if self.peek() == &Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.levels = inner;
        if saw_named && saw_positional {
            return Err(MelocDiagnostic::new(
                ErrorCode::SyntaxMixedInputs,
                "cannot mix named and positional arguments in a call",
            ));
        }
        Ok(args)
    }

    fn expect_ident(&mut self, expected: &str) -> Result<()> {
        match self.peek().clone() {
            Token::Ident(name) if name == expected => {
                self.advance();
                Ok(())
            }
            _ => Err(self.unexpected(&format!("'{expected}'"))),
        }
    }

    fn expect_ident_value(&mut self) -> Result<String> {
        match self.peek().clone() {
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.unexpected("a name")),
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<()> {
        if self.peek() == expected {
            self.advance();
            Ok(())
        } else {
            Err(self.unexpected(&expected.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_formula;

    #[test]
    fn a_formula_is_written_as_it_was_read() {
        for source in [
            "a > 100",
            "(a = some and b != \"x\") or not c",
            "(a or b) and c",
            "a and b and c",
            "a or b or c",
            "a and (b or c)",
            "a and (b and c)",
            "not a = b",
            "not (a and b)",
            "not not a",
            "(not a) = b",
            "(a = b) = c",
            "a = b > c",
            "(a or b).as-text",
            "(-7).modulo(3)",
            "a > -7",
            "7.5.round-to(2)",
            "if a then 1 else if b then 2 else 3",
            "(if a then b else c).count > 0.1(6)",
            "a or (if b then c else d)",
            "items.filter(it.code = outer-it.code and it.n >= 1)",
            "debts.accumulate(start: 0, step: accumulated.add(it))",
            "person(name: \"Ada\", age: none)",
            "list(kind.a, yes, no)",
            r#""a \"b\" {x.add(1)}, \{c\} {if d then e else \"f\"}\"""#,
            r#""{a.replace(\"\\\\\", \"\\\"\")} {b.add(\"\{\")}""#,
        ] {
            let expr = parse_formula(source).unwrap();
            let written = expr.to_string();
            assert_eq!(written, source);
            let again = parse_formula(&written).unwrap();
            assert_eq!(format!("{again:?}"), format!("{expr:?}"));
        }
    }
}
