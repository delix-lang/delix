//! Lexer for the Delix programming language.
//!
//! ```
//! let result = delix_lexer::lex("$score <- 100");
//! assert!(result.errors.is_empty());
//! ```

mod lexer;
mod token;

pub use lexer::{lex, lex_fragment, render_diagnostic, render_diagnostic_as, LexError, LexResult};
pub use token::{Keyword, Span, StrPart, Token, TokenKind, Unit};
