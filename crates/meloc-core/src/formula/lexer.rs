//! Lexer for Meloc formulas.

use crate::error::{ErrorCode, MelocDiagnostic, Result};
use std::fmt;

/// A piece of a text literal.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TextPart {
    Literal(String),
    /// The source of an interpolated formula: `{formula}`.
    Formula(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Number(String),
    Text(Vec<TextPart>),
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

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = match self {
            Token::Number(text) | Token::Ident(text) => text,
            Token::Text(_) => return f.write_str("a text"),
            Token::Eof => return f.write_str("the end of the formula"),
            Token::LParen => "(",
            Token::RParen => ")",
            Token::Comma => ",",
            Token::Dot => ".",
            Token::SlashSlash => "//",
            Token::Equals => "=",
            Token::NotEquals => "!=",
            Token::Gt => ">",
            Token::Gte => ">=",
            Token::Lt => "<",
            Token::Lte => "<=",
            Token::Question => "?",
            Token::Minus => "-",
            Token::Colon => ":",
        };
        write!(f, "'{symbol}'")
    }
}

pub(crate) fn tokenize(source: &str) -> Result<Vec<Token>> {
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
            tokens.push(Token::Text(read_text(&chars, &mut pos)?));
            continue;
        }
        if c.is_ascii_digit() {
            let start = pos;
            while pos < chars.len() && chars[pos].is_ascii_digit() {
                pos += 1;
            }
            if chars[start] == '0' && pos - start > 1 {
                let number: String = chars[start..pos].iter().collect();
                return Err(MelocDiagnostic::new(
                    ErrorCode::SyntaxUnexpectedToken,
                    format!("number '{number}' must be written without zeros at the beginning"),
                ));
            }
            let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
            let repeats = |at: usize| chars.get(at) == Some(&'(') && digit(at + 1);
            // a decimal point needs digits or a repeating part after it;
            // otherwise '.' is a property access
            if chars.get(pos) == Some(&'.') && (digit(pos + 1) || repeats(pos + 1)) {
                pos += 1;
                while digit(pos) {
                    pos += 1;
                }
                // repeating decimals: 0.(3), 0.1(6)
                if repeats(pos) {
                    pos += 1;
                    while digit(pos) {
                        pos += 1;
                    }
                    if chars.get(pos) == Some(&')') {
                        pos += 1;
                    }
                } else if chars[pos..].starts_with(&['.', '.', '.']) {
                    let number: String = chars[start..pos].iter().collect();
                    return Err(MelocDiagnostic::new(
                        ErrorCode::SyntaxUnexpectedToken,
                        format!(
                            "'...' does not say which decimals of {number} repeat: write them between parentheses, such as '0.1(6)'"
                        ),
                    ));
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
                return Err(MelocDiagnostic::new(
                    ErrorCode::SyntaxUnexpectedToken,
                    format!("character '{c}' does not belong to formulas"),
                ));
            }
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

/// Reads a text literal, from its opening quote to its closing one.
fn read_text(chars: &[char], pos: &mut usize) -> Result<Vec<TextPart>> {
    let invalid = |code: ErrorCode, message: &str| Err(MelocDiagnostic::new(code, message));
    let mut parts = Vec::new();
    let mut content = String::new();
    let mut in_formula = false;
    *pos += 1;
    while let Some(&c) = chars.get(*pos) {
        *pos += 1;
        match (c, chars.get(*pos)) {
            ('\\', Some(&escaped @ ('"' | '\\' | 'n' | '{' | '}'))) => {
                *pos += 1;
                match escaped {
                    'n' => content.push('\n'),
                    // braces stay escaped for the texts inside the formula
                    '{' | '}' if in_formula => content.extend(['\\', escaped]),
                    _ => content.push(escaped),
                }
            }
            ('\\', escaped) => {
                let sequence: String = ['\\'].into_iter().chain(escaped.copied()).collect();
                return invalid(
                    ErrorCode::SyntaxUnknownEscape,
                    &format!(
                        "unknown escape sequence '{sequence}' in text; \
                     the available ones are \\n, \\\", \\\\, \\{{ and \\}}"
                    ),
                );
            }
            ('"', _) if in_formula => {
                return invalid(
                    ErrorCode::SyntaxInvalidInterpolation,
                    "unterminated interpolation in text: close it with '}', \
                     write quotes inside it as '\\\"', or write a literal brace as '\\{'",
                );
            }
            ('"', _) => {
                if !content.is_empty() || parts.is_empty() {
                    parts.push(TextPart::Literal(content));
                }
                return Ok(parts);
            }
            ('{', _) if in_formula => {
                return invalid(
                    ErrorCode::SyntaxInvalidInterpolation,
                    "interpolations cannot be nested; write a literal brace as '\\{'",
                );
            }
            ('{', _) => {
                if !content.is_empty() {
                    parts.push(TextPart::Literal(std::mem::take(&mut content)));
                }
                in_formula = true;
            }
            ('}', _) if in_formula => {
                if content.trim().is_empty() {
                    return invalid(
                        ErrorCode::SyntaxInvalidInterpolation,
                        "empty interpolation in text; write literal braces as '\\{\\}'",
                    );
                }
                parts.push(TextPart::Formula(std::mem::take(&mut content)));
                in_formula = false;
            }
            ('}', _) => {
                return invalid(
                    ErrorCode::SyntaxInvalidInterpolation,
                    "unexpected '}' in text; write a literal brace as '\\}'",
                );
            }
            _ => content.push(c),
        }
    }
    invalid(
        ErrorCode::SyntaxUnterminatedText,
        "unterminated text literal in formula",
    )
}
