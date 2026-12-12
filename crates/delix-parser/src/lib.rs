//! Parser for the Delix programming language.
//!
//! ```
//! let result = delix_parser::parse("$score <- 100");
//! assert!(result.errors.is_empty());
//! assert_eq!(result.program.stmts.len(), 1);
//! ```

mod parser;

pub use parser::{parse, ParseError, ParseResult};
