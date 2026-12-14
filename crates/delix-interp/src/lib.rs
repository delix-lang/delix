//! Tree-walking interpreter for Delix (milestone M3).
//!
//! Parse a program with `delix-parser`, then call [`run`] (or build an
//! [`Interpreter`] with [`Interpreter::capture`] to collect the output).

mod error;
mod interp;
mod ops;
mod value;

pub use error::RuntimeError;
pub use interp::Interpreter;
pub use value::Value;

use delix_ast::Program;

/// Run a program, printing to standard output.
pub fn run(program: &Program) -> Result<(), RuntimeError> {
    Interpreter::new().run(program)
}
