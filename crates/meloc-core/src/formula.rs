//! Minimal formula parser and evaluator for Meloc (MVP).

use crate::error::{MelocDiagnostic, Result};
use crate::value::RuntimeValue;
use num_rational::BigRational;
use std::collections::BTreeMap;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(String),
    Text(String),
    Ident(String),
    LParen,
    RParen,
    Comma,
    Dot,
    SlashSlash,
    Equals,
    NotEquals,
    Gt,
    Gte,
    Lt,
    Lte,
    Question,
    Minus,
    Colon,
    Eof,
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(RuntimeValue),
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

#[derive(Debug, Clone, Copy)]
enum BinOp {
    And,
    Or,
    Equals,
    NotEquals,
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Clone)]
pub struct EvalContext {
    pub inputs: BTreeMap<String, RuntimeValue>,
    pub statics: BTreeMap<String, RuntimeValue>,
    pub it: Option<RuntimeValue>,
}

impl EvalContext {
    pub fn new(inputs: BTreeMap<String, RuntimeValue>) -> Self {
        Self {
            inputs,
            statics: BTreeMap::new(),
            it: None,
        }
    }

    pub fn with_statics(
        inputs: BTreeMap<String, RuntimeValue>,
        statics: BTreeMap<String, RuntimeValue>,
    ) -> Self {
        Self {
            inputs,
            statics,
            it: None,
        }
    }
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

fn parse_formula(source: &str) -> Result<Expr> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr()?;
    if parser.pos + 1 != parser.tokens.len() {
        return Err(MelocDiagnostic::invalid_module(format!(
            "unexpected token in formula: {:?}",
            parser.tokens[parser.pos]
        )));
    }
    Ok(expr)
}

fn tokenize(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut pos = 0;
    let mut tokens = Vec::new();

    while pos < chars.len() {
        let c = chars[pos];
        if c.is_whitespace() {
            pos += 1;
            continue;
        }
        if c == '"' {
            // read until closing quote, honoring \" escape
            pos += 1;
            let mut content = String::new();
            let mut closed = false;
            while pos < chars.len() {
                if chars[pos] == '"' {
                    closed = true;
                    pos += 1;
                    break;
                }
                if chars[pos] == '\\' && pos + 1 < chars.len() && chars[pos + 1] == '"' {
                    content.push('"');
                    pos += 2;
                    continue;
                }
                if chars[pos] == '\\' && pos + 1 < chars.len() && chars[pos + 1] == '\\' {
                    content.push('\\');
                    pos += 2;
                    continue;
                }
                content.push(chars[pos]);
                pos += 1;
            }
            if !closed {
                return Err(MelocDiagnostic::invalid_module(
                    "unterminated text literal in formula",
                ));
            }
            tokens.push(Token::Text(content));
            continue;
        }
        if c.is_ascii_digit() {
            let start = pos;
            while pos < chars.len() && chars[pos].is_ascii_digit() {
                pos += 1;
            }
            // consume a decimal point only if a digit follows; otherwise '.' is property access
            if pos < chars.len()
                && chars[pos] == '.'
                && pos + 1 < chars.len()
                && chars[pos + 1].is_ascii_digit()
            {
                pos += 1;
                while pos < chars.len() && chars[pos].is_ascii_digit() {
                    pos += 1;
                }
                // repeating decimal notation: 0.3..., 3.3...
                if pos + 2 < chars.len()
                    && chars[pos] == '.'
                    && chars[pos + 1] == '.'
                    && chars[pos + 2] == '.'
                {
                    pos += 3;
                }
            }
            tokens.push(Token::Number(chars[start..pos].iter().collect()));
            continue;
        }
        if c.is_ascii_lowercase() {
            let start = pos;
            while pos < chars.len()
                && (chars[pos].is_ascii_lowercase()
                    || chars[pos].is_ascii_digit()
                    || chars[pos] == '-')
            {
                pos += 1;
            }
            tokens.push(Token::Ident(chars[start..pos].iter().collect()));
            continue;
        }
        // two-char operators
        if pos + 1 < chars.len() {
            let two: String = chars[pos..pos + 2].iter().collect();
            match two.as_str() {
                "!=" => {
                    tokens.push(Token::NotEquals);
                    pos += 2;
                    continue;
                }
                ">=" => {
                    tokens.push(Token::Gte);
                    pos += 2;
                    continue;
                }
                "<=" => {
                    tokens.push(Token::Lte);
                    pos += 2;
                    continue;
                }
                "//" => {
                    tokens.push(Token::SlashSlash);
                    pos += 2;
                    continue;
                }
                _ => {}
            }
        }
        match c {
            '(' => {
                tokens.push(Token::LParen);
                pos += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                pos += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                pos += 1;
            }
            '.' => {
                tokens.push(Token::Dot);
                pos += 1;
            }
            '=' => {
                tokens.push(Token::Equals);
                pos += 1;
            }
            '>' => {
                tokens.push(Token::Gt);
                pos += 1;
            }
            '<' => {
                tokens.push(Token::Lt);
                pos += 1;
            }
            '?' => {
                tokens.push(Token::Question);
                pos += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                pos += 1;
            }
            ':' => {
                tokens.push(Token::Colon);
                pos += 1;
            }
            _ => {
                return Err(MelocDiagnostic::invalid_module(format!(
                    "unexpected character in formula: '{c}'"
                )));
            }
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_if()
    }

    fn parse_if(&mut self) -> Result<Expr> {
        if let Token::Ident(k) = self.peek().clone() {
            if k == "if" {
                self.advance();
                let cond = self.parse_expr()?;
                self.expect_ident("then")?;
                let then_branch = self.parse_expr()?;
                self.expect_ident("else")?;
                let else_branch = self.parse_expr()?;
                return Ok(Expr::If {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                });
            }
        }
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr> {
        let mut left = self.parse_and()?;
        while let Token::Ident(k) = self.peek().clone() {
            if k == "or" {
                self.advance();
                let right = self.parse_and()?;
                left = Expr::Binary {
                    op: BinOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr> {
        let mut left = self.parse_equality()?;
        while let Token::Ident(k) = self.peek().clone() {
            if k == "and" {
                self.advance();
                let right = self.parse_equality()?;
                left = Expr::Binary {
                    op: BinOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr> {
        let mut left = self.parse_comparison()?;
        loop {
            match self.peek() {
                Token::Equals => {
                    self.advance();
                    let right = self.parse_comparison()?;
                    left = Expr::Binary {
                        op: BinOp::Equals,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                Token::NotEquals => {
                    self.advance();
                    let right = self.parse_comparison()?;
                    left = Expr::Binary {
                        op: BinOp::NotEquals,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Gt => BinOp::Gt,
                Token::Gte => BinOp::Gte,
                Token::Lt => BinOp::Lt,
                Token::Lte => BinOp::Lte,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if let Token::Ident(k) = self.peek().clone() {
            if k == "not" {
                self.advance();
                let operand = self.parse_unary()?;
                return Ok(Expr::Not(Box::new(operand)));
            }
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek().clone() {
                Token::Dot => {
                    self.advance();
                    let name = self.expect_ident_value()?;
                    if self.peek() == &Token::LParen {
                        self.advance();
                        let args = self.parse_args()?;
                        self.expect(&Token::RParen)?;
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args,
                            mutate: false,
                        };
                    } else {
                        expr = Expr::PropertyAccess {
                            base: Box::new(expr),
                            name,
                        };
                    }
                }
                Token::SlashSlash => {
                    self.advance();
                    let name = self.expect_ident_value()?;
                    if self.peek() == &Token::LParen {
                        self.advance();
                        let args = self.parse_args()?;
                        self.expect(&Token::RParen)?;
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args,
                            mutate: true,
                        };
                    } else {
                        // mutation of attribute; treat as method with no args
                        expr = Expr::MethodCall {
                            base: Box::new(expr),
                            name,
                            args: Vec::new(),
                            mutate: true,
                        };
                    }
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.peek().clone() {
            Token::Number(n) => {
                self.advance();
                let value = parse_rational(&n)?;
                Ok(Expr::Literal(RuntimeValue::Number(value)))
            }
            Token::Text(s) => {
                self.advance();
                Ok(Expr::Literal(RuntimeValue::Text(s)))
            }
            Token::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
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
                    Err(MelocDiagnostic::invalid_module("expected number after '-'"))
                }
            }
            Token::Ident(name) => {
                self.advance();
                if name == "list" && self.peek() == &Token::LParen {
                    self.advance();
                    let mut items = Vec::new();
                    if self.peek() != &Token::RParen {
                        loop {
                            items.push(self.parse_expr()?);
                            if self.peek() == &Token::Comma {
                                self.advance();
                                if self.peek() == &Token::RParen {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }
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
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unexpected token in formula: {:?}",
                self.peek()
            ))),
        }
    }

    fn parse_args(&mut self) -> Result<Vec<(Option<String>, Expr)>> {
        let mut args = Vec::new();
        if self.peek() == &Token::RParen {
            return Ok(args);
        }
        let mut saw_named = false;
        let mut saw_positional = false;
        loop {
            if self.peek() == &Token::Minus {
                saw_named = true;
                self.advance();
                let name = self.expect_ident_value()?;
                // tag syntax: value omitted
                if matches!(self.peek(), Token::Comma | Token::RParen) {
                    args.push((Some(name), Expr::Literal(RuntimeValue::Assertion(true))));
                } else {
                    let value = self.parse_expr()?;
                    args.push((Some(name), value));
                }
            } else if let Token::Ident(name) = self.peek().clone() {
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
            if self.peek() == &Token::Comma {
                self.advance();
                if self.peek() == &Token::RParen {
                    break;
                }
            } else {
                break;
            }
        }
        if saw_named && saw_positional {
            return Err(MelocDiagnostic::invalid_module(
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
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "expected keyword '{expected}'"
            ))),
        }
    }

    fn expect_ident_value(&mut self) -> Result<String> {
        match self.peek().clone() {
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(MelocDiagnostic::invalid_module("expected identifier")),
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<()> {
        if self.peek() == expected {
            self.advance();
            Ok(())
        } else {
            Err(MelocDiagnostic::invalid_module(format!(
                "expected {:?}, found {:?}",
                expected,
                self.peek()
            )))
        }
    }
}

fn eval(expr: &Expr, ctx: &EvalContext) -> Result<RuntimeValue> {
    match expr {
        Expr::Literal(v) => {
            if let RuntimeValue::Text(s) = v {
                // interpolation
                interpolate_text(s, ctx)
            } else {
                Ok(v.clone())
            }
        }
        Expr::Property(name) => {
            if name == "it" {
                ctx.it
                    .clone()
                    .ok_or_else(|| MelocDiagnostic::invalid_module("'it' is not available here"))
            } else {
                ctx.inputs
                    .get(name)
                    .or_else(|| ctx.statics.get(name))
                    .cloned()
                    .ok_or_else(|| {
                        MelocDiagnostic::invalid_module(format!("unknown property '{name}'"))
                    })
            }
        }
        Expr::PropertyAccess { base, name } => {
            let base_val = eval(base, ctx)?;
            attribute(&base_val, name)
        }
        Expr::MethodCall {
            base,
            name,
            args,
            mutate,
        } => {
            let base_val = eval(base, ctx)?;
            call_method(&base_val, name, args, ctx, *mutate)
        }
        Expr::ListConstructor(items) => {
            let mut values = Vec::new();
            for item in items {
                values.push(eval(item, ctx)?);
            }
            if !is_homogeneous_list(&values) {
                return Err(MelocDiagnostic::type_mismatch(
                    "list constructor cannot create a multi-type list",
                ));
            }
            Ok(RuntimeValue::List(values))
        }
        Expr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            let cond_val = eval(cond, ctx)?;
            let is_true = match cond_val {
                RuntimeValue::Assertion(v) => v,
                RuntimeValue::None => false,
                _ => true,
            };
            if is_true {
                eval(then_branch, ctx)
            } else {
                eval(else_branch, ctx)
            }
        }
        Expr::Binary { op, left, right } => {
            let l = eval(left, ctx)?;
            let r = eval(right, ctx)?;
            apply_binary(*op, l, r)
        }
        Expr::Not(inner) => {
            let v = eval(inner, ctx)?;
            match v {
                RuntimeValue::Assertion(b) => Ok(RuntimeValue::Assertion(!b)),
                _ => Err(MelocDiagnostic::invalid_module("not requires an assertion")),
            }
        }
    }
}

fn interpolate_text(text: &str, ctx: &EvalContext) -> Result<RuntimeValue> {
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut inner = String::new();
            let mut found = false;
            for c2 in chars.by_ref() {
                if c2 == '}' {
                    found = true;
                    break;
                }
                inner.push(c2);
            }
            if !found {
                return Err(MelocDiagnostic::invalid_module(
                    "unterminated interpolation in text",
                ));
            }
            let value = evaluate_formula(inner.trim(), ctx)?;
            result.push_str(&value.to_text());
        } else {
            result.push(c);
        }
    }
    Ok(RuntimeValue::Text(result))
}

fn apply_binary(op: BinOp, l: RuntimeValue, r: RuntimeValue) -> Result<RuntimeValue> {
    match op {
        BinOp::And => {
            let lb = match l {
                RuntimeValue::Assertion(v) => v,
                _ => return Err(MelocDiagnostic::invalid_module("and requires assertions")),
            };
            let rb = match r {
                RuntimeValue::Assertion(v) => v,
                _ => return Err(MelocDiagnostic::invalid_module("and requires assertions")),
            };
            Ok(RuntimeValue::Assertion(lb && rb))
        }
        BinOp::Or => {
            let lb = match l {
                RuntimeValue::Assertion(v) => v,
                _ => return Err(MelocDiagnostic::invalid_module("or requires assertions")),
            };
            let rb = match r {
                RuntimeValue::Assertion(v) => v,
                _ => return Err(MelocDiagnostic::invalid_module("or requires assertions")),
            };
            Ok(RuntimeValue::Assertion(lb || rb))
        }
        BinOp::Equals => Ok(RuntimeValue::Assertion(values_equal(&l, &r))),
        BinOp::NotEquals => Ok(RuntimeValue::Assertion(!values_equal(&l, &r))),
        BinOp::Gt | BinOp::Gte | BinOp::Lt | BinOp::Lte => {
            let ln = match l {
                RuntimeValue::Number(v) => v,
                _ => {
                    return Err(MelocDiagnostic::invalid_module(
                        "comparison requires numbers",
                    ));
                }
            };
            let rn = match r {
                RuntimeValue::Number(v) => v,
                _ => {
                    return Err(MelocDiagnostic::invalid_module(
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

fn values_equal(l: &RuntimeValue, r: &RuntimeValue) -> bool {
    match (l, r) {
        (RuntimeValue::None, RuntimeValue::None) => true,
        (RuntimeValue::Some, RuntimeValue::Some) => true,
        (RuntimeValue::Assertion(a), RuntimeValue::Assertion(b)) => a == b,
        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => a == b,
        (RuntimeValue::Text(a), RuntimeValue::Text(b)) => a == b,
        (RuntimeValue::List(a), RuntimeValue::List(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| values_equal(x, y))
        }
        (RuntimeValue::None, _) | (_, RuntimeValue::None) => false,
        // `some` on either side checks presence
        (RuntimeValue::Some, _) => !matches!(r, RuntimeValue::None),
        (_, RuntimeValue::Some) => !matches!(l, RuntimeValue::None),
        _ => false,
    }
}

fn attribute(base: &RuntimeValue, name: &str) -> Result<RuntimeValue> {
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
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown number property '{name}'"
            ))),
        },
        RuntimeValue::Text(s) => match name {
            "count" => Ok(RuntimeValue::Number(BigRational::new(
                num_bigint::BigInt::from(s.chars().count()),
                num_bigint::BigInt::from(1),
            ))),
            "trimmed" => Ok(RuntimeValue::Text(s.trim().to_string())),
            "spaces-collapsed" => Ok(RuntimeValue::Text(collapse_spaces(s))),
            "as-list" => Ok(RuntimeValue::List(
                s.chars()
                    .map(|c| RuntimeValue::Text(c.to_string()))
                    .collect(),
            )),
            "as-text" => Ok(RuntimeValue::Text(s.clone())),
            "lowercase" => Ok(RuntimeValue::Text(s.to_lowercase())),
            "uppercase" => Ok(RuntimeValue::Text(s.to_uppercase())),
            "capitalized" => Ok(RuntimeValue::Text(capitalize(s))),
            "as-number" => {
                let n = parse_rational(s).map_err(|_| {
                    MelocDiagnostic::type_mismatch(format!(
                        "text '{s}' cannot be interpreted as number"
                    ))
                })?;
                Ok(RuntimeValue::Number(n))
            }
            "as-assertion" => match s.as_str() {
                "yes" => Ok(RuntimeValue::Assertion(true)),
                "no" => Ok(RuntimeValue::Assertion(false)),
                _ => Err(MelocDiagnostic::type_mismatch(format!(
                    "text '{s}' cannot be interpreted as assertion; expected 'yes' or 'no'"
                ))),
            },
            "as-presence" => match s.as_str() {
                "none" => Ok(RuntimeValue::None),
                "some" => Ok(RuntimeValue::Some),
                _ => Err(MelocDiagnostic::type_mismatch(format!(
                    "text '{s}' cannot be interpreted as presence; expected 'none' or 'some'"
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
            "has-items" => Ok(RuntimeValue::Assertion(!items.is_empty())),
            "reverse" => {
                let mut reversed = items.clone();
                reversed.reverse();
                Ok(RuntimeValue::List(reversed))
            }
            "as-text" => Ok(RuntimeValue::Text(list_to_text(items))),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown list property '{name}'"
            ))),
        },
        RuntimeValue::Assertion(_) => match name {
            "as-text" => Ok(RuntimeValue::Text(base.to_text())),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown assertion property '{name}'"
            ))),
        },
        RuntimeValue::None => match name {
            "as-text" => Ok(RuntimeValue::Text("none".to_string())),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown none property '{name}'"
            ))),
        },
        RuntimeValue::Some => match name {
            "as-text" => Ok(RuntimeValue::Text("some".to_string())),
            _ => Err(MelocDiagnostic::invalid_module(format!(
                "unknown some property '{name}'"
            ))),
        },
    }
}

fn call_method(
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
            let a = eval_arg(args, "by", 0, ctx).or_else(|_| eval_arg(args, "number", 0, ctx))?;
            let a = as_number(&a)?;
            if a == rat(0) {
                return Err(MelocDiagnostic::invalid_module("division by zero"));
            }
            Ok(RuntimeValue::Number(n.clone() / a))
        }
        (RuntimeValue::Number(n), "modulo") => {
            let a = eval_arg(args, "by", 0, ctx).or_else(|_| eval_arg(args, "number", 0, ctx))?;
            let a = as_number(&a)?;
            if a == rat(0) {
                return Err(MelocDiagnostic::invalid_module("modulo by zero"));
            }
            Ok(RuntimeValue::Number(n.clone() % a))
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
            let a = eval_arg(args, "of", 0, ctx).or_else(|_| eval_arg(args, "number", 0, ctx))?;
            let a = as_number(&a)?;
            if !a.is_integer() {
                return Err(MelocDiagnostic::type_mismatch(
                    "power exponent must be a whole number",
                ));
            }
            let exponent = num_traits::ToPrimitive::to_i32(&a)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("power exponent out of range"))?;
            Ok(RuntimeValue::Number(num_traits::Pow::pow(
                n.clone(),
                exponent,
            )))
        }
        (RuntimeValue::Number(n), "round-to") => {
            let a = eval_arg(args, "decimal-places", 0, ctx)
                .or_else(|_| eval_arg(args, "number", 0, ctx))?;
            let a = as_number(&a)?;
            if !a.is_integer() {
                return Err(MelocDiagnostic::type_mismatch(
                    "decimal-places must be a whole number",
                ));
            }
            let places = num_traits::ToPrimitive::to_i32(&a)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("decimal-places out of range"))?;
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
            let replacement = eval_arg(args, "replacement", 1, ctx)?;
            let replacement = as_text(&replacement)?;
            Ok(RuntimeValue::Text(s.replacen(&occurrence, &replacement, 1)))
        }
        (RuntimeValue::Text(s), "replace") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let occurrence = as_text(&occurrence)?;
            let replacement = eval_arg(args, "replacement", 1, ctx)?;
            let replacement = as_text(&replacement)?;
            Ok(RuntimeValue::Text(s.replace(&occurrence, &replacement)))
        }
        (RuntimeValue::Text(s), "lowercase") => Ok(RuntimeValue::Text(s.to_lowercase())),
        (RuntimeValue::Text(s), "uppercase") => Ok(RuntimeValue::Text(s.to_uppercase())),
        (RuntimeValue::Text(s), "capitalized") => Ok(RuntimeValue::Text(capitalize(s))),
        (RuntimeValue::Text(s), "spaces-collapsed") => Ok(RuntimeValue::Text(collapse_spaces(s))),
        (RuntimeValue::Text(s), "split") => {
            let by = eval_arg(args, "by", 0, ctx).or_else(|_| eval_arg(args, "text", 0, ctx))?;
            let by = as_text(&by)?;
            Ok(RuntimeValue::List(
                s.split(&by)
                    .map(|part| RuntimeValue::Text(part.to_string()))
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
            let item =
                eval_arg(args, "item", 0, ctx).or_else(|_| eval_arg(args, "value", 0, ctx))?;
            if let Some(inner_type) = inferred_item_type(items) {
                if !crate::validation::value_matches_type(&item, &inner_type) {
                    return Err(MelocDiagnostic::type_mismatch(format!(
                        "cannot add item: expected {inner_type}, found {}",
                        crate::validation::runtime_type_name(&item)
                    )));
                }
            }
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
            if let Some(inner_type) = inferred_item_type(items) {
                if !crate::validation::value_matches_type(&value, &inner_type) {
                    return Err(MelocDiagnostic::invalid_module(format!(
                        "cannot set item: expected {inner_type}, found {}",
                        crate::validation::runtime_type_name(&value)
                    )));
                }
            }
            let mut new_items = items.clone();
            new_items[index - 1] = value;
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "replace") => {
            let occurrence = eval_arg(args, "occurrence", 0, ctx)?;
            let replacement = eval_arg(args, "replacement", 1, ctx)?;
            if let Some(inner_type) = inferred_item_type(items) {
                for value in [&occurrence, &replacement] {
                    if !crate::validation::value_matches_type(value, &inner_type) {
                        return Err(MelocDiagnostic::invalid_module(format!(
                            "cannot replace item: expected {inner_type}, found {}",
                            crate::validation::runtime_type_name(value)
                        )));
                    }
                }
            }
            let mut new_items = items.clone();
            if let Some(pos) = new_items
                .iter()
                .position(|item| values_equal(item, &occurrence))
            {
                new_items[pos] = replacement;
            }
            Ok(RuntimeValue::List(new_items))
        }
        (RuntimeValue::List(items), "filter") => {
            if args.is_empty() {
                return Err(MelocDiagnostic::invalid_module(
                    "filter requires an it-expression",
                ));
            }
            let cond_expr = &args[0].1;
            let mut result = Vec::new();
            for item in items {
                let mut new_ctx = ctx.clone();
                new_ctx.it = Some(item.clone());
                let cond = eval(cond_expr, &new_ctx)?;
                let is_true = match cond {
                    RuntimeValue::Assertion(v) => v,
                    _ => false,
                };
                if is_true {
                    result.push(item.clone());
                }
            }
            Ok(RuntimeValue::List(result))
        }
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
                let cond = eval(cond_expr, &new_ctx)?;
                let is_true = match cond {
                    RuntimeValue::Assertion(v) => v,
                    _ => false,
                };
                if !is_true {
                    all = false;
                    break;
                }
            }
            Ok(RuntimeValue::Assertion(all))
        }
        (RuntimeValue::List(items), "join-as-text") => {
            let separator = eval_arg(args, "separator", 0, ctx)?;
            let separator = as_text(&separator)?;
            if !items
                .iter()
                .all(|item| matches!(item, RuntimeValue::Text(_)))
            {
                return Err(MelocDiagnostic::type_mismatch(
                    "join-as-text requires a list(text)",
                ));
            }
            let parts: Vec<&str> = items
                .iter()
                .map(|item| match item {
                    RuntimeValue::Text(s) => s.as_str(),
                    _ => unreachable!(),
                })
                .collect();
            Ok(RuntimeValue::Text(parts.join(&separator)))
        }
        (RuntimeValue::List(a), "join") => {
            let b = eval_arg(args, "list", 0, ctx).or_else(|_| eval_arg(args, "value", 0, ctx))?;
            match b {
                RuntimeValue::List(items) => {
                    let mut result = a.clone();
                    result.extend(items);
                    Ok(RuntimeValue::List(result))
                }
                _ => Err(MelocDiagnostic::invalid_module("join requires a list")),
            }
        }
        (RuntimeValue::List(_items), "fill") => {
            let value = eval_arg(args, "value", 0, ctx)?;
            let count = eval_arg(args, "count", 1, ctx)?;
            let count = as_number(&count)?;
            if !count.is_integer() || count < rat(0) {
                return Err(MelocDiagnostic::type_mismatch(
                    "fill count must be a non-negative whole number",
                ));
            }
            let count = num_traits::ToPrimitive::to_usize(&count)
                .ok_or_else(|| MelocDiagnostic::type_mismatch("fill count out of range"))?;
            Ok(RuntimeValue::List(vec![value; count]))
        }
        (base, attr) if args.is_empty() => attribute(base, attr),
        _ => Err(MelocDiagnostic::invalid_module(format!(
            "unknown method '{name}' on value"
        ))),
    }
}

fn eval_arg(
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
    .ok_or_else(|| MelocDiagnostic::invalid_module(format!("missing argument '{named}'")))?;
    eval(&arg.1, ctx)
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

pub fn rat(n: i64) -> BigRational {
    BigRational::new(num_bigint::BigInt::from(n), num_bigint::BigInt::from(1))
}

pub fn parse_rational(s: &str) -> Result<BigRational> {
    let original = s.trim();
    let invalid = || MelocDiagnostic::invalid_module(format!("invalid number '{original}'"));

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

    let sign = if int_part.starts_with('-') {
        -1i32
    } else {
        1i32
    };
    let int_digits = int_part.trim_start_matches(['+', '-']);
    if !int_digits.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return Err(invalid());
    }
    if repeating && frac_part.is_empty() {
        return Err(invalid());
    }

    let whole = if int_digits.is_empty() {
        num_bigint::BigInt::from(0)
    } else {
        num_bigint::BigInt::from_str(int_digits).map_err(|_| invalid())?
    };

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
            if region_len < k || region_len % k != 0 {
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

fn collapse_spaces(s: &str) -> String {
    let mut result = String::new();
    let mut previous_was_space = false;
    for ch in s.chars() {
        if ch == ' ' {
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

fn value_type_expr(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::None => "none".to_string(),
        RuntimeValue::Some => "some".to_string(),
        RuntimeValue::Assertion(_) => "assertion".to_string(),
        RuntimeValue::Number(_) => "number".to_string(),
        RuntimeValue::Text(_) => "text".to_string(),
        RuntimeValue::List(items) => {
            let inner = inferred_item_type(items).unwrap_or_else(|| "?".to_string());
            format!("list({inner})")
        }
    }
}

fn inferred_item_type(items: &[RuntimeValue]) -> Option<String> {
    let non_none = items.iter().find(|v| !matches!(v, RuntimeValue::None))?;
    let base = value_type_expr(non_none);
    let has_none = items.iter().any(|v| matches!(v, RuntimeValue::None));
    if has_none && !base.ends_with('?') {
        Some(format!("{base}?"))
    } else {
        Some(base)
    }
}

fn is_homogeneous_list(values: &[RuntimeValue]) -> bool {
    let Some(base_type) = inferred_item_type(values) else {
        return true;
    };
    let concrete_base = base_type.trim_end_matches('?');
    values.iter().all(|v| {
        if matches!(v, RuntimeValue::None) {
            return base_type.ends_with('?') || concrete_base != base_type;
        }
        value_type_expr(v) == concrete_base
    })
}

fn list_to_text(items: &[RuntimeValue]) -> String {
    items.iter().map(item_to_text_for_join).collect()
}

fn item_to_text_for_join(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::Text(s) => s.clone(),
        RuntimeValue::List(items) => list_to_text(items),
        other => other.to_text(),
    }
}

fn as_number(v: &RuntimeValue) -> Result<BigRational> {
    match v {
        RuntimeValue::Number(n) => Ok(n.clone()),
        _ => Err(MelocDiagnostic::invalid_module("expected a number")),
    }
}

fn as_text(v: &RuntimeValue) -> Result<String> {
    match v {
        RuntimeValue::Text(s) => Ok(s.clone()),
        _ => Ok(v.to_text()),
    }
}
