//! Parser for Meloc formulas.

use super::evaluator::parse_rational;
use super::lexer::{TextPart, Token, tokenize};
use crate::error::{ErrorCode, MelocDiagnostic, Result};
use crate::value::RuntimeValue;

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
    /// Constructor call for a user-defined structure: `person("world", 45)`.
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

#[derive(Debug, Clone, Copy)]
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

pub(crate) fn parse_formula(source: &str) -> Result<Expr> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr()?;
    if parser.pos + 1 != parser.tokens.len() {
        return Err(parser.unexpected("an operation or the end of the formula"));
    }
    Ok(expr)
}

/// Builds a text; an interpolated `{x}` is `x.as-text`.
fn text_expr(parts: Vec<TextPart>) -> Result<Expr> {
    let literal = |text| Expr::Literal(RuntimeValue::Text(text));
    if let [TextPart::Literal(text)] = parts.as_slice() {
        return Ok(literal(text.clone()));
    }
    let parts = parts
        .into_iter()
        .map(|part| match part {
            TextPart::Literal(text) => Ok(literal(text)),
            TextPart::Formula(source) => Ok(Expr::PropertyAccess {
                base: Box::new(parse_formula(&source)?),
                name: "as-text".to_string(),
            }),
        })
        .collect::<Result<_>>()?;
    Ok(Expr::InterpolatedText(parts))
}

pub(crate) struct Parser {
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
        self.parse_if()
    }

    fn parse_if(&mut self) -> Result<Expr> {
        if let Token::Ident(k) = self.peek().clone()
            && k == "if"
        {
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
        let left = self.parse_comparison()?;
        let op = match self.peek() {
            Token::Equals => BinOp::Equals,
            Token::NotEquals => BinOp::NotEquals,
            _ => return Ok(left),
        };
        self.advance();
        let right = self.parse_comparison()?;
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
        if let Token::Ident(k) = self.peek().clone()
            && k == "not"
        {
            self.advance();
            let operand = self.parse_unary()?;
            if matches!(
                self.peek(),
                Token::Equals | Token::NotEquals | Token::Gt | Token::Gte | Token::Lt | Token::Lte
            ) {
                return Err(MelocDiagnostic::new(
                    ErrorCode::SyntaxAmbiguousOperation,
                    "'not' next to a comparison needs parentheses: \
                     write '(not a) = b' or 'not (a = b)'",
                ));
            }
            return Ok(Expr::Not(Box::new(operand)));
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
                Token::LParen => {
                    // Structure constructor: `person("world", 45)`.
                    if let Expr::Property(name) = expr {
                        self.advance();
                        let args = self.parse_args()?;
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
        match self.peek().clone() {
            Token::Number(n) => {
                self.advance();
                let value = parse_rational(&n)?;
                Ok(Expr::Literal(RuntimeValue::Number(value)))
            }
            Token::Text(parts) => {
                self.advance();
                text_expr(parts)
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
                    Err(self.unexpected("a number after '-'"))
                }
            }
            Token::Ident(name)
                if ["and", "else", "if", "not", "or", "then"].contains(&name.as_str()) =>
            {
                Err(self.unexpected("a value"))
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
            _ => Err(self.unexpected("a value")),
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
