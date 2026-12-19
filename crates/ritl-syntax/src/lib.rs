#![forbid(unsafe_code)]

pub mod ast;
mod lexer;
mod parser;
mod token;

pub use lexer::{lex, lex_with_source};
pub use parser::{parse_source, parse_source_with_id};
pub use token::{Token, TokenKind};
