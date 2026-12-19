use ritl_diagnostics::{Diagnostic, SourceId, Span};

use crate::token::{Token, TokenKind};

/// Tokenizes a source string using the default source identifier.
///
/// # Errors
///
/// Returns a diagnostic if the source contains an invalid token or malformed
/// literal/comment.
pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    lex_with_source(SourceId(0), source)
}

/// Tokenizes a source string while preserving the supplied source identifier.
///
/// # Errors
///
/// Returns a diagnostic if the source contains an invalid token or malformed
/// literal/comment.
pub fn lex_with_source(source_id: SourceId, source: &str) -> Result<Vec<Token>, Diagnostic> {
    Lexer::new(source_id, source).lex_all()
}

struct Lexer<'a> {
    source_id: SourceId,
    source: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn new(source_id: SourceId, source: &'a str) -> Self {
        Self {
            source_id,
            source,
            bytes: source.as_bytes(),
            pos: 0,
        }
    }

    fn lex_all(mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        loop {
            self.skip_trivia()?;
            if self.pos >= self.bytes.len() {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span: self.span(self.pos, self.pos),
                });
                return Ok(tokens);
            }
            tokens.push(self.next_token()?);
        }
    }

    fn skip_trivia(&mut self) -> Result<(), Diagnostic> {
        loop {
            while self.peek_byte().is_some_and(|b| b.is_ascii_whitespace()) {
                self.pos += 1;
            }

            if self.starts_with(b"//") {
                self.pos += 2;
                while let Some(byte) = self.peek_byte() {
                    self.pos += 1;
                    if byte == b'\n' {
                        break;
                    }
                }
                continue;
            }

            if self.starts_with(b"/*") {
                let start = self.pos;
                self.pos += 2;
                while self.pos < self.bytes.len() && !self.starts_with(b"*/") {
                    self.pos += 1;
                }
                if self.pos >= self.bytes.len() {
                    return Err(Diagnostic::new(
                        "P0002",
                        "unterminated block comment",
                        self.span(start, self.bytes.len()),
                    ));
                }
                self.pos += 2;
                continue;
            }

            return Ok(());
        }
    }

    fn next_token(&mut self) -> Result<Token, Diagnostic> {
        let start = self.pos;
        let byte = self.bytes[self.pos];

        if is_ident_start(byte) {
            self.pos += 1;
            while self.peek_byte().is_some_and(is_ident_continue) {
                self.pos += 1;
            }
            return Ok(Token {
                kind: TokenKind::Ident(self.source[start..self.pos].to_owned()),
                span: self.span(start, self.pos),
            });
        }

        if byte.is_ascii_digit() {
            return self.lex_number();
        }

        if byte == b'"' {
            return self.lex_string();
        }

        if self.starts_with(b"->") {
            self.pos += 2;
            return Ok(Token {
                kind: TokenKind::Arrow,
                span: self.span(start, self.pos),
            });
        }

        self.pos += 1;
        let kind = match byte {
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'<' => TokenKind::LAngle,
            b'>' => TokenKind::RAngle,
            b',' => TokenKind::Comma,
            b';' => TokenKind::Semicolon,
            b':' => TokenKind::Colon,
            b'=' => TokenKind::Eq,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            _ => {
                return Err(Diagnostic::new(
                    "P0001",
                    format!("unexpected character `{}`", byte as char),
                    self.span(start, self.pos),
                ));
            }
        };

        Ok(Token {
            kind,
            span: self.span(start, self.pos),
        })
    }

    fn lex_number(&mut self) -> Result<Token, Diagnostic> {
        let start = self.pos;
        while self.peek_byte().is_some_and(|b| b.is_ascii_digit()) {
            self.pos += 1;
        }

        let mut is_float = false;
        if self.peek_byte() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let fraction_start = self.pos;
            while self.peek_byte().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == fraction_start {
                return Err(Diagnostic::new(
                    "P0003",
                    "expected digits after decimal point",
                    self.span(start, self.pos),
                ));
            }
        }

        if matches!(self.peek_byte(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek_byte(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exponent_start = self.pos;
            while self.peek_byte().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exponent_start {
                return Err(Diagnostic::new(
                    "P0004",
                    "expected exponent digits",
                    self.span(start, self.pos),
                ));
            }
        }

        let text = self.source[start..self.pos].to_owned();
        Ok(Token {
            kind: if is_float {
                TokenKind::Float(text)
            } else {
                TokenKind::Int(text)
            },
            span: self.span(start, self.pos),
        })
    }

    fn lex_string(&mut self) -> Result<Token, Diagnostic> {
        let start = self.pos;
        self.pos += 1;
        let mut out = String::new();

        while let Some(byte) = self.peek_byte() {
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(Token {
                        kind: TokenKind::String(out),
                        span: self.span(start, self.pos),
                    });
                }
                b'\n' | b'\r' => {
                    return Err(Diagnostic::new(
                        "P0005",
                        "newline in string literal",
                        self.span(start, self.pos + 1),
                    ));
                }
                b'\\' => {
                    self.pos += 1;
                    let Some(escaped) = self.peek_byte() else {
                        break;
                    };
                    self.pos += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        _ => {
                            return Err(Diagnostic::new(
                                "P0006",
                                format!("unsupported string escape `\\{}`", escaped as char),
                                self.span(self.pos - 2, self.pos),
                            ));
                        }
                    }
                }
                _ if byte.is_ascii() => {
                    out.push(byte as char);
                    self.pos += 1;
                }
                _ => {
                    let rest = &self.source[self.pos..];
                    let ch = rest.chars().next().expect("valid UTF-8 source");
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }

        Err(Diagnostic::new(
            "P0007",
            "unterminated string literal",
            self.span(start, self.bytes.len()),
        ))
    }

    fn starts_with(&self, needle: &[u8]) -> bool {
        self.bytes[self.pos..].starts_with(needle)
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn span(&self, start: usize, end: usize) -> Span {
        Span::in_source(self.source_id, start, end)
    }
}

fn is_ident_start(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphabetic()
}

fn is_ident_continue(byte: u8) -> bool {
    is_ident_start(byte) || byte.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_arrow_float_and_comments() {
        let tokens = lex("// c\na -> b; /* x */ tolerance 0.0").expect("lex");
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Arrow));
        assert!(tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Float(v) if v == "0.0")));
    }

    #[test]
    fn rejects_unterminated_block_comment() {
        let error = lex("/* nope").expect_err("must fail");
        assert_eq!(error.code, "P0002");
    }
}
