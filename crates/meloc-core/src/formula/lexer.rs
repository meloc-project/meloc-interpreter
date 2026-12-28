//! Lexer for Meloc formulas.

use crate::error::{MelocDiagnostic, Result};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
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
                if chars[pos] == '\\' && pos + 1 < chars.len() && chars[pos + 1] == 'n' {
                    content.push('\n');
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
