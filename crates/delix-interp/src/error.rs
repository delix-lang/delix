use delix_ast::Span;
use delix_lexer::render_diagnostic;

/// A problem found while running a program.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeError {
    pub message: String,
    pub span: Span,
}

impl RuntimeError {
    /// Message with the source line and a caret under the problem.
    pub fn render(&self, file: &str, src: &str) -> String {
        render_diagnostic(&self.message, self.span, file, src)
    }
}

pub type R<T> = Result<T, RuntimeError>;

pub fn err<T>(message: impl Into<String>, span: Span) -> R<T> {
    Err(RuntimeError {
        message: message.into(),
        span,
    })
}
