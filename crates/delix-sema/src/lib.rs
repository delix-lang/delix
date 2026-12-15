//! Semantic analysis for Delix (milestone M4).
//!
//! Runs before a program is executed and reports, without running anything:
//!
//! * unknown variables, tasks and commands,
//! * wrong arguments in calls to known tasks,
//! * type mismatches (the gradual type system: only values whose type is
//!   known are checked, everything else is treated as `any`),
//! * `!stop`, `!skip` and `!give` used in the wrong place,
//! * warnings such as unused variables or a task that may not give a value.
//!
//! Language features that the interpreter does not support yet (things,
//! `!match`, the graphical interface ...) are skipped, not checked.

mod analyzer;
mod types;

pub use analyzer::analyze;

use delix_ast::Span;
use delix_lexer::render_diagnostic_as;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem found before the program runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Message with the source line and a caret under the problem.
    pub fn render(&self, file: &str, src: &str) -> String {
        let label = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        render_diagnostic_as(label, &self.message, self.span, file, src)
    }
}
