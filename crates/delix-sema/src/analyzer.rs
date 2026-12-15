//! The analyzer walks the syntax tree once, mirroring the scoping rules of
//! the interpreter (see `docs/SPEC.md`).

use crate::types::{binary_result, compatible, join, Kind, Ty};
use crate::{Diagnostic, Severity};
use delix_ast::*;
use std::collections::HashMap;

/// Names that the standard library will provide in later milestones. They are
/// not reported as unknown, so programs written for them can still be checked.
const FUTURE_BUILTINS: &[&str] = &[
    "filter", "map", "reduce", "sort", "reverse", "sum", "min", "max", "first", "last", "any",
    "all", "find", "join", "keys", "values", "has", "slice", "add", "remove", "insert", "clear",
    "upper", "lower", "trim", "split", "replace", "format",
];

const TYPE_NAMES: &[&str] = &[
    "any", "count", "decimal", "word", "flag", "none", "list", "group", "range", "task",
];

const CONVERT_NAMES: &[&str] = &["word", "count", "decimal", "flag", "list"];

/// Run the analysis on a parsed program.
pub fn analyze(program: &Program) -> Vec<Diagnostic> {
    let mut a = Analyzer {
        diags: Vec::new(),
        frames: Vec::new(),
        loop_depth: 0,
        task: None,
    };
    a.scoped(|a| a.stmts(&program.stmts));
    a.diags.sort_by_key(|d| d.span.start);
    a.diags
}

struct Symbol {
    ty: Ty,
    /// The text of the written type, for messages.
    decl_text: Option<String>,
    annotated: bool,
    fixed: bool,
    used: bool,
    track_unused: bool,
    span: Span,
}

#[derive(Clone)]
struct ParamSig {
    name: String,
    ty: Ty,
    ty_text: String,
    required: bool,
    variadic: bool,
}

#[derive(Clone)]
struct TaskSig {
    name: String,
    params: Vec<ParamSig>,
    ret: Ty,
}

enum Deferred<'a> {
    Task(&'a TaskDecl),
    Lambda {
        params: &'a [String],
        body: &'a Expr,
    },
}

struct Frame<'a> {
    vars: HashMap<String, Symbol>,
    tasks: HashMap<String, TaskSig>,
    deferred: Vec<Deferred<'a>>,
}

struct TaskCtx {
    name: String,
    ret: Option<(Ty, String)>,
}

struct Analyzer<'a> {
    diags: Vec<Diagnostic>,
    frames: Vec<Frame<'a>>,
    loop_depth: usize,
    task: Option<TaskCtx>,
}

fn assign_binop(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        _ => BinOp::Div,
    }
}

/// Does this statement list always end in `!give` (or something we cannot judge)?
fn stmts_always_give(stmts: &[Stmt]) -> bool {
    stmts.iter().any(stmt_always_gives)
}

fn stmt_always_gives(s: &Stmt) -> bool {
    match &s.kind {
        StmtKind::Give(_) | StmtKind::Fail(_) => true,
        StmtKind::If {
            branches,
            else_block: Some(e),
        } => {
            branches.iter().all(|(_, b)| stmts_always_give(&b.stmts)) && stmts_always_give(&e.stmts)
        }
        StmtKind::While { cond, .. } => matches!(cond.kind, ExprKind::Bool(true)),
        StmtKind::Expr(e) => matches!(e.kind, ExprKind::Match { .. }),
        _ => false,
    }
}

impl<'a> Analyzer<'a> {
    // ---- reporting -------------------------------------------------------

    fn error(&mut self, message: impl Into<String>, span: Span) {
        self.diags.push(Diagnostic {
            severity: Severity::Error,
            message: message.into(),
            span,
        });
    }

    fn warn(&mut self, message: impl Into<String>, span: Span) {
        self.diags.push(Diagnostic {
            severity: Severity::Warning,
            message: message.into(),
            span,
        });
    }

    // ---- scopes ----------------------------------------------------------

    fn scoped(&mut self, f: impl FnOnce(&mut Self)) {
        self.frames.push(Frame {
            vars: HashMap::new(),
            tasks: HashMap::new(),
            deferred: Vec::new(),
        });
        f(self);
        self.finish_frame();
    }

    fn finish_frame(&mut self) {
        // Bodies of tasks and lambdas run later, when the whole scope exists,
        // so they may use variables that are created further down.
        let deferred = match self.frames.last_mut() {
            Some(f) => std::mem::take(&mut f.deferred),
            None => Vec::new(),
        };
        for d in deferred {
            match d {
                Deferred::Task(t) => self.task_body(t),
                Deferred::Lambda { params, body } => self.lambda_body(params, body),
            }
        }
        if let Some(frame) = self.frames.pop() {
            let mut unused: Vec<(&String, &Symbol)> = frame
                .vars
                .iter()
                .filter(|(n, s)| s.track_unused && !s.used && !n.starts_with('_'))
                .collect();
            unused.sort_by_key(|(_, s)| s.span.start);
            let warnings: Vec<(String, Span)> = unused
                .iter()
                .map(|(n, s)| (format!("variable `${n}` is never used"), s.span))
                .collect();
            for (m, sp) in warnings {
                self.warn(m, sp);
            }
        }
    }

    fn lookup_var(&mut self, name: &str) -> Option<&mut Symbol> {
        for f in self.frames.iter_mut().rev() {
            if let Some(s) = f.vars.get_mut(name) {
                return Some(s);
            }
        }
        None
    }

    fn lookup_task(&self, name: &str) -> Option<TaskSig> {
        self.frames
            .iter()
            .rev()
            .find_map(|f| f.tasks.get(name).cloned())
    }

    /// Create a variable in the current scope. False if the name exists there.
    fn declare(&mut self, name: &str, sym: Symbol) -> bool {
        let Some(frame) = self.frames.last_mut() else {
            return false;
        };
        if frame.vars.contains_key(name) {
            return false;
        }
        frame.vars.insert(name.to_string(), sym);
        true
    }

    fn plain_symbol(&self, span: Span) -> Symbol {
        Symbol {
            ty: Ty::Any,
            decl_text: None,
            annotated: false,
            fixed: false,
            used: false,
            track_unused: true,
            span,
        }
    }

    // ---- statements ------------------------------------------------------

    fn stmts(&mut self, stmts: &'a [Stmt]) {
        self.hoist_tasks(stmts);
        for s in stmts {
            if matches!(s.kind, StmtKind::Task(_)) {
                continue;
            }
            self.stmt(s);
        }
    }

    fn block(&mut self, b: &'a Block) {
        self.scoped(|a| a.stmts(&b.stmts));
    }

    fn loop_block(&mut self, b: &'a Block) {
        self.loop_depth += 1;
        self.block(b);
        self.loop_depth -= 1;
    }

    fn make_sig(&self, t: &TaskDecl) -> TaskSig {
        let params = t
            .params
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|p| ParamSig {
                name: p.name.clone(),
                ty: p.ty.as_ref().map_or(Ty::Any, Ty::from_type_ref),
                ty_text: p.ty.as_ref().map_or(String::new(), |t| t.to_text()),
                required: p.default.is_none() && !p.variadic,
                variadic: p.variadic,
            })
            .collect();
        TaskSig {
            name: t.name.clone(),
            params,
            ret: t.ret.as_ref().map_or(Ty::Any, Ty::from_type_ref),
        }
    }

    /// Tasks can be used before the line that declares them.
    fn hoist_tasks(&mut self, stmts: &'a [Stmt]) {
        for s in stmts {
            let StmtKind::Task(t) = &s.kind else { continue };
            if t.body.is_none() {
                self.error(format!("task `{}` has no body", t.name), s.span);
                continue;
            }
            let sig = self.make_sig(t);
            let exists = self
                .frames
                .last()
                .is_some_and(|f| f.tasks.contains_key(&t.name));
            if exists {
                self.error(
                    format!("task `{}` is already declared in this scope", t.name),
                    s.span,
                );
            } else if let Some(f) = self.frames.last_mut() {
                f.tasks.insert(t.name.clone(), sig);
            }
            if let Some(f) = self.frames.last_mut() {
                f.deferred.push(Deferred::Task(t));
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        let span = s.span;
        match &s.kind {
            StmtKind::VarDecl {
                mode,
                name,
                ty,
                value,
            } => {
                let vt = self.expr(value);
                let declared = ty.as_ref().map(Ty::from_type_ref);
                if let (Some(d), Some(tr)) = (declared, ty) {
                    if !compatible(d, vt) {
                        self.error(
                            format!("`${name}`: expected {}, found {}", tr.to_text(), vt.name()),
                            value.span,
                        );
                    }
                }
                let sym_ty = match (declared, mode) {
                    (Some(d), _) => d,
                    (None, VarMode::Fixed) => vt,
                    _ => Ty::Any,
                };
                let sym = Symbol {
                    ty: sym_ty,
                    decl_text: ty.as_ref().map(|t| t.to_text()),
                    annotated: declared.is_some(),
                    fixed: *mode == VarMode::Fixed,
                    used: false,
                    track_unused: *mode != VarMode::Live,
                    span,
                };
                if !self.declare(name, sym) {
                    self.error(format!("`${name}` is already declared in this scope"), span);
                }
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value, span),
            StmtKind::If {
                branches,
                else_block,
            } => {
                for (cond, block) in branches {
                    let ct = self.expr(cond);
                    self.require_flag(ct, "a condition", cond.span);
                    self.block(block);
                }
                if let Some(b) = else_block {
                    self.block(b);
                }
            }
            StmtKind::Repeat { count, body } => {
                let ct = self.expr(count);
                if let Ty::One(k) = ct {
                    if k != Kind::Int {
                        self.error(
                            format!("`!repeat` needs a count, found {}", k.name()),
                            count.span,
                        );
                    }
                }
                self.loop_block(body);
            }
            StmtKind::While { cond, body } => {
                let ct = self.expr(cond);
                self.require_flag(ct, "the condition of `!while`", cond.span);
                self.loop_block(body);
            }
            StmtKind::Each {
                index,
                item,
                iter,
                body,
            } => {
                let it = self.expr(iter);
                if let Ty::One(k) = it {
                    if !matches!(k, Kind::List | Kind::Group | Kind::Range | Kind::Str) {
                        self.error(
                            format!("`!each` cannot walk over a {}", k.name()),
                            iter.span,
                        );
                    }
                }
                self.loop_depth += 1;
                self.scoped(|a| {
                    for (name, ty) in index
                        .iter()
                        .map(|n| (n, Ty::One(Kind::Int)))
                        .chain(std::iter::once((item, Ty::Any)))
                    {
                        let mut sym = a.plain_symbol(span);
                        sym.ty = ty;
                        sym.track_unused = false;
                        a.declare(name, sym);
                    }
                    a.stmts(&body.stmts);
                });
                self.loop_depth -= 1;
            }
            StmtKind::Stop => {
                if self.loop_depth == 0 {
                    self.error("`!stop` can only be used inside a loop", span);
                }
            }
            StmtKind::Skip => {
                if self.loop_depth == 0 {
                    self.error("`!skip` can only be used inside a loop", span);
                }
            }
            StmtKind::Give(value) => {
                let vt = match value {
                    Some(e) => self.expr(e),
                    None => Ty::One(Kind::None),
                };
                match &self.task {
                    None => self.error("`!give` can only be used inside a `!task`", span),
                    Some(ctx) => {
                        if let Some((ret, text)) = &ctx.ret {
                            if !compatible(*ret, vt) {
                                let msg = format!(
                                    "task `{}` should give a value: expected {}, found {}",
                                    ctx.name,
                                    text,
                                    vt.name()
                                );
                                let at = value.as_ref().map_or(span, |e| e.span);
                                self.error(msg, at);
                            }
                        }
                    }
                }
            }
            StmtKind::Expr(e) => {
                self.expr(e);
            }
            // Declared when the enclosing scope starts (see `hoist_tasks`).
            StmtKind::Task(_) => {}
            // Not supported by the interpreter yet: nothing to check.
            StmtKind::Use(_)
            | StmtKind::App { .. }
            | StmtKind::Window { .. }
            | StmtKind::Element(_)
            | StmtKind::Part(_)
            | StmtKind::Style(_)
            | StmtKind::Theme(_)
            | StmtKind::Open(_)
            | StmtKind::Close(_)
            | StmtKind::Thing(_)
            | StmtKind::Rule(_)
            | StmtKind::Record(_)
            | StmtKind::Choice(_)
            | StmtKind::Try { .. }
            | StmtKind::Fail(_)
            | StmtKind::Spawn(_)
            | StmtKind::Timer { .. } => {}
        }
    }

    fn require_flag(&mut self, t: Ty, what: &str, span: Span) {
        if let Ty::One(k) = t {
            if k != Kind::Bool {
                self.error(
                    format!("{what} must be a flag (true or false), found {}", k.name()),
                    span,
                );
            }
        }
    }

    fn assign(&mut self, target: &'a Expr, op: AssignOp, value: &'a Expr, span: Span) {
        match &target.kind {
            ExprKind::Var(name) => {
                let vt = self.expr(value);
                if op == AssignOp::Set {
                    if self.lookup_var(name).is_some() {
                        self.check_assign_existing(name, vt, span);
                    } else {
                        let sym = self.plain_symbol(target.span);
                        self.declare(name, sym);
                    }
                } else {
                    let Some(sym) = self.lookup_var(name) else {
                        self.error(format!("unknown variable `${name}`"), target.span);
                        return;
                    };
                    sym.used = true;
                    let cur = sym.ty;
                    let result = match binary_result(assign_binop(op), cur, vt) {
                        Ok(t) => t,
                        Err(m) => {
                            self.error(m, span);
                            Ty::Any
                        }
                    };
                    self.check_assign_existing(name, result, span);
                }
            }
            ExprKind::Index { target: t, index } => {
                self.expr(value);
                let tt = self.expr(t);
                let it = self.expr(index);
                if let Ty::One(k) = tt {
                    if k != Kind::List {
                        self.error(format!("cannot change the items of a {}", k.name()), t.span);
                    } else if let Ty::One(ik) = it {
                        if ik != Kind::Int {
                            self.error(
                                format!("an index must be a count, found {}", ik.name()),
                                index.span,
                            );
                        }
                    }
                }
            }
            _ => {
                // Members and style properties are not supported yet.
                self.expr(value);
            }
        }
    }

    fn check_assign_existing(&mut self, name: &str, vt: Ty, span: Span) {
        let Some(sym) = self.lookup_var(name) else {
            return;
        };
        if sym.fixed {
            self.error(format!("`${name}` is fixed and cannot be changed"), span);
        } else if sym.annotated && !compatible(sym.ty, vt) {
            let text = sym.decl_text.clone().unwrap_or_else(|| sym.ty.name());
            self.error(
                format!("`${name}`: expected {text}, found {}", vt.name()),
                span,
            );
        }
    }

    // ---- task and lambda bodies -------------------------------------------

    fn task_body(&mut self, t: &'a TaskDecl) {
        let Some(body) = &t.body else { return };
        let saved_loop = self.loop_depth;
        let saved_task = self.task.take();
        self.loop_depth = 0;
        let ret = t.ret.as_ref().map(|r| (Ty::from_type_ref(r), r.to_text()));
        self.task = Some(TaskCtx {
            name: t.name.clone(),
            ret: ret.clone(),
        });
        self.scoped(|a| {
            for p in t.params.as_deref().unwrap_or(&[]) {
                let declared = p.ty.as_ref().map(Ty::from_type_ref);
                if let Some(d) = &p.default {
                    let dt = a.expr(d);
                    if let (Some(decl), Some(tr)) = (declared, &p.ty) {
                        if !p.variadic && !compatible(decl, dt) {
                            a.error(
                                format!(
                                    "argument `{}` of `{}`: expected {}, found {}",
                                    p.name,
                                    t.name,
                                    tr.to_text(),
                                    dt.name()
                                ),
                                d.span,
                            );
                        }
                    }
                }
                let mut sym = a.plain_symbol(p.span);
                sym.track_unused = false;
                sym.used = true;
                if p.variadic {
                    sym.ty = Ty::One(Kind::List);
                } else if let (Some(d), Some(tr)) = (declared, &p.ty) {
                    sym.ty = d;
                    sym.annotated = true;
                    sym.decl_text = Some(tr.to_text());
                }
                a.declare(&p.name, sym);
            }
            a.stmts(&body.stmts);
        });
        if let Some((ty, text)) = ret {
            let must_give =
                matches!(ty, Ty::One(k) if k != Kind::None) || matches!(ty, Ty::Maybe(_));
            let optional = matches!(ty, Ty::Maybe(_));
            if must_give && !optional && !stmts_always_give(&body.stmts) {
                self.warn(
                    format!(
                        "task `{}` should give a {text} but may finish without giving a value",
                        t.name
                    ),
                    body.span,
                );
            }
        }
        self.loop_depth = saved_loop;
        self.task = saved_task;
    }

    fn lambda_body(&mut self, params: &'a [String], body: &'a Expr) {
        let saved_loop = self.loop_depth;
        let saved_task = self.task.take();
        self.loop_depth = 0;
        self.scoped(|a| {
            for p in params {
                let mut sym = a.plain_symbol(body.span);
                sym.track_unused = false;
                sym.used = true;
                a.declare(p, sym);
            }
            a.expr(body);
        });
        self.loop_depth = saved_loop;
        self.task = saved_task;
    }

    // ---- expressions -------------------------------------------------------

    fn expr(&mut self, e: &'a Expr) -> Ty {
        let span = e.span;
        match &e.kind {
            ExprKind::Int(_) => Ty::One(Kind::Int),
            ExprKind::Decimal(_) => Ty::One(Kind::Decimal),
            ExprKind::Bool(_) => Ty::One(Kind::Bool),
            ExprKind::None => Ty::One(Kind::None),
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Expr(x) = p {
                        self.expr(x);
                    }
                }
                Ty::One(Kind::Str)
            }
            ExprKind::Var(name) => match self.lookup_var(name) {
                Some(sym) => {
                    sym.used = true;
                    sym.ty
                }
                None => {
                    self.error(
                        format!(
                            "unknown variable `${name}` (create it first with `${name} <- value`)"
                        ),
                        span,
                    );
                    Ty::Any
                }
            },
            ExprKind::Ident(name) => {
                if self.lookup_task(name).is_some() {
                    Ty::One(Kind::Task)
                } else {
                    if !FUTURE_BUILTINS.contains(&name.as_str()) {
                        self.error(format!("unknown name `{name}`"), span);
                    }
                    Ty::Any
                }
            }
            ExprKind::Group(items) => {
                for i in items {
                    self.expr(i);
                }
                Ty::One(Kind::Group)
            }
            ExprKind::List(items) => {
                for i in items {
                    self.expr(i);
                }
                Ty::One(Kind::List)
            }
            ExprKind::Map(entries) => {
                for (k, v) in entries {
                    self.expr(k);
                    self.expr(v);
                }
                Ty::Any
            }
            ExprKind::Unary { op, expr } => {
                let t = self.expr(expr);
                match (op, t) {
                    (UnOp::Neg, Ty::One(Kind::Int)) => Ty::One(Kind::Int),
                    (UnOp::Neg, Ty::One(Kind::Decimal)) => Ty::One(Kind::Decimal),
                    (UnOp::Neg, Ty::One(k)) => {
                        self.error(format!("cannot negate a {}", k.name()), span);
                        Ty::Any
                    }
                    (UnOp::Not, Ty::One(Kind::Bool)) => Ty::One(Kind::Bool),
                    (UnOp::Not, Ty::One(k)) => {
                        self.error(format!("`not` needs a flag, found {}", k.name()), span);
                        Ty::One(Kind::Bool)
                    }
                    (UnOp::Not, _) => Ty::One(Kind::Bool),
                    _ => Ty::Any,
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, span),
            ExprKind::Range { start, end, .. } => {
                let a = self.expr(start);
                let b = self.expr(end);
                if let (Ty::One(x), Ty::One(y)) = (a, b) {
                    if x != Kind::Int || y != Kind::Int {
                        self.error(
                            format!(
                                "a range needs two counts, found {} and {}",
                                x.name(),
                                y.name()
                            ),
                            span,
                        );
                    }
                }
                Ty::One(Kind::Range)
            }
            ExprKind::Ternary {
                cond,
                then,
                otherwise,
            } => {
                let ct = self.expr(cond);
                self.require_flag(ct, "the condition of `? :`", cond.span);
                let a = self.expr(then);
                let b = self.expr(otherwise);
                join(a, b)
            }
            ExprKind::Is { expr, ty } => {
                self.expr(expr);
                if !TYPE_NAMES.contains(&ty.name.as_str()) {
                    self.error(format!("unknown type `{}`", ty.name), ty.span);
                }
                Ty::One(Kind::Bool)
            }
            ExprKind::Call { callee, args } => self.call(callee, args, None, span),
            ExprKind::Index { target, index } => {
                let tt = self.expr(target);
                let it = self.expr(index);
                self.index(tt, it, target.span, index.span)
            }
            ExprKind::Lambda { params, body } => {
                if let Some(f) = self.frames.last_mut() {
                    f.deferred.push(Deferred::Lambda { params, body });
                }
                Ty::One(Kind::Task)
            }
            ExprKind::Command { name, args } => self.command(name, args.as_deref(), span),
            ExprKind::Member { target, .. } => {
                // A bare name here may be a module or a type, which come later.
                if !matches!(target.kind, ExprKind::Ident(_)) {
                    self.expr(target);
                }
                Ty::Any
            }
            ExprKind::With { target, fields } => {
                self.expr(target);
                for a in fields {
                    self.expr(&a.value);
                }
                Ty::Any
            }
            ExprKind::New { args, .. } => {
                for a in args {
                    self.expr(&a.value);
                }
                Ty::Any
            }
            ExprKind::Wait(inner) => {
                self.expr(inner);
                Ty::Any
            }
            // Not supported by the interpreter yet.
            ExprKind::StyleMember { .. }
            | ExprKind::Match { .. }
            | ExprKind::Quantity { .. }
            | ExprKind::Color(_)
            | ExprKind::Me
            | ExprKind::Base
            | ExprKind::Error => Ty::Any,
        }
    }

    fn index(&mut self, target: Ty, index: Ty, tspan: Span, ispan: Span) -> Ty {
        let Ty::One(tk) = target else {
            return Ty::Any;
        };
        if !matches!(tk, Kind::List | Kind::Group | Kind::Str | Kind::Range) {
            self.error(format!("cannot index into a {}", tk.name()), tspan);
            return Ty::Any;
        }
        match index {
            Ty::One(Kind::Range) => match tk {
                Kind::Range => Ty::Any,
                other => Ty::One(other),
            },
            Ty::One(Kind::Int) => match tk {
                Kind::Str => Ty::One(Kind::Str),
                Kind::Range => Ty::One(Kind::Int),
                _ => Ty::Any,
            },
            Ty::One(k) => {
                self.error(
                    format!("an index must be a count, found {}", k.name()),
                    ispan,
                );
                Ty::Any
            }
            _ => Ty::Any,
        }
    }

    fn binary(&mut self, op: BinOp, lhs: &'a Expr, rhs: &'a Expr, span: Span) -> Ty {
        match op {
            BinOp::And | BinOp::Or => {
                let what = if op == BinOp::And {
                    "an operand of `and`"
                } else {
                    "an operand of `or`"
                };
                let l = self.expr(lhs);
                self.require_flag(l, what, lhs.span);
                let r = self.expr(rhs);
                self.require_flag(r, what, rhs.span);
                Ty::One(Kind::Bool)
            }
            BinOp::Coalesce => {
                self.expr(lhs);
                self.expr(rhs);
                Ty::Any
            }
            BinOp::Pipe => {
                let l = self.expr(lhs);
                match &rhs.kind {
                    ExprKind::Call { callee, args } => {
                        self.call(callee, args, Some((l, lhs.span)), rhs.span)
                    }
                    ExprKind::Ident(name) => match self.lookup_task(name) {
                        Some(sig) => self.check_call(&sig, &[(l, lhs.span)], &[], rhs.span),
                        None => {
                            if !FUTURE_BUILTINS.contains(&name.as_str()) {
                                self.error(format!("unknown task `{name}`"), rhs.span);
                            }
                            Ty::Any
                        }
                    },
                    _ => {
                        let t = self.expr(rhs);
                        if let Ty::One(k) = t {
                            if k != Kind::Task {
                                self.error(
                                    format!("cannot call a value of type {}", k.name()),
                                    rhs.span,
                                );
                            }
                        }
                        Ty::Any
                    }
                }
            }
            _ => {
                let l = self.expr(lhs);
                let r = self.expr(rhs);
                match binary_result(op, l, r) {
                    Ok(t) => t,
                    Err(m) => {
                        self.error(m, span);
                        Ty::Any
                    }
                }
            }
        }
    }

    // ---- calls -------------------------------------------------------------

    fn call(
        &mut self,
        callee: &'a Expr,
        args: &'a [Arg],
        piped: Option<(Ty, Span)>,
        span: Span,
    ) -> Ty {
        let mut positional: Vec<(Ty, Span)> = piped.into_iter().collect();
        let mut named: Vec<(String, Ty, Span)> = Vec::new();
        for a in args {
            let t = self.expr(&a.value);
            match &a.name {
                Some(n) => named.push((n.clone(), t, a.value.span)),
                None => {
                    if !named.is_empty() {
                        self.error(
                            "positional arguments must come before named arguments",
                            a.value.span,
                        );
                    } else {
                        positional.push((t, a.value.span));
                    }
                }
            }
        }
        match &callee.kind {
            ExprKind::Ident(name) => match self.lookup_task(name) {
                Some(sig) => self.check_call(&sig, &positional, &named, span),
                None => {
                    if !FUTURE_BUILTINS.contains(&name.as_str()) {
                        self.error(format!("unknown task `{name}`"), callee.span);
                    }
                    Ty::Any
                }
            },
            ExprKind::Member { target, .. } => {
                if !matches!(target.kind, ExprKind::Ident(_)) {
                    self.expr(target);
                }
                Ty::Any
            }
            _ => {
                let t = self.expr(callee);
                if let Ty::One(k) = t {
                    if k != Kind::Task {
                        self.error(
                            format!("cannot call a value of type {}", k.name()),
                            callee.span,
                        );
                    }
                }
                Ty::Any
            }
        }
    }

    /// The same checks the interpreter makes when it binds arguments.
    fn check_call(
        &mut self,
        sig: &TaskSig,
        positional: &[(Ty, Span)],
        named: &[(String, Ty, Span)],
        _span: Span,
    ) -> Ty {
        let ret = sig.ret;
        for (n, _, sp) in named {
            if !sig.params.iter().any(|p| p.name == *n) {
                self.error(format!("`{}` has no argument called `{n}`", sig.name), *sp);
                return ret;
            }
        }
        let mut next = 0usize;
        let mut used = vec![false; named.len()];
        for p in &sig.params {
            if p.variadic {
                next = positional.len();
                continue;
            }
            let given = if next < positional.len() {
                next += 1;
                Some(positional[next - 1])
            } else if let Some(i) = named.iter().position(|(n, _, _)| *n == p.name) {
                used[i] = true;
                Some((named[i].1, named[i].2))
            } else {
                None
            };
            match given {
                Some((t, sp)) => {
                    if !compatible(p.ty, t) {
                        self.error(
                            format!(
                                "argument `{}` of `{}`: expected {}, found {}",
                                p.name,
                                sig.name,
                                p.ty_text,
                                t.name()
                            ),
                            sp,
                        );
                        return ret;
                    }
                }
                None if p.required => {
                    let at = positional
                        .last()
                        .map(|x| x.1)
                        .or_else(|| named.last().map(|x| x.2))
                        .unwrap_or(_span);
                    self.error(
                        format!("missing argument `{}` when calling `{}`", p.name, sig.name),
                        at,
                    );
                    return ret;
                }
                None => {}
            }
        }
        if next < positional.len() {
            self.error(
                format!(
                    "`{}` takes {} argument(s) but more were given",
                    sig.name,
                    sig.params.len()
                ),
                positional[next].1,
            );
            return ret;
        }
        for (i, (n, _, sp)) in named.iter().enumerate() {
            if !used[i] {
                self.error(format!("argument `{n}` was given twice"), *sp);
                break;
            }
        }
        ret
    }

    // ---- built-in commands --------------------------------------------------

    fn command(&mut self, name: &str, args: Option<&'a [Arg]>, span: Span) -> Ty {
        let args = args.unwrap_or(&[]);
        if let Some(a) = args.iter().find(|a| a.name.is_some()) {
            self.error(
                format!("`!{name}` does not take named arguments"),
                a.value.span,
            );
            for a in args {
                self.expr(&a.value);
            }
            return Ty::Any;
        }
        match name {
            "print" => {
                for a in args {
                    self.expr(&a.value);
                }
                Ty::One(Kind::None)
            }
            "len" => {
                if args.len() != 1 {
                    self.error("`!len` needs exactly one argument", span);
                    return Ty::One(Kind::Int);
                }
                let t = self.expr(&args[0].value);
                if let Ty::One(k) = t {
                    if !matches!(k, Kind::Str | Kind::List | Kind::Group | Kind::Range) {
                        self.error(
                            format!("`!len` needs a word, list or range, found {}", k.name()),
                            span,
                        );
                    }
                }
                Ty::One(Kind::Int)
            }
            "type" => {
                if args.len() != 1 {
                    self.error("`!type` needs exactly one argument", span);
                } else {
                    self.expr(&args[0].value);
                }
                Ty::One(Kind::Str)
            }
            "to" => {
                if args.len() != 2 {
                    self.error("`!to` needs a type and a value, e.g. `!to(word, $x)`", span);
                    for a in args {
                        self.expr(&a.value);
                    }
                    return Ty::Any;
                }
                self.expr(&args[1].value);
                let ExprKind::Ident(type_name) = &args[0].value.kind else {
                    self.error(
                        "the first argument of `!to` must be a type name such as `word` or `count`",
                        args[0].value.span,
                    );
                    return Ty::Any;
                };
                if !CONVERT_NAMES.contains(&type_name.as_str()) {
                    self.error(
                        format!(
                            "`!to` cannot convert to `{type_name}` (use word, count, decimal, flag or list)"
                        ),
                        args[0].value.span,
                    );
                    return Ty::Any;
                }
                Ty::One(match type_name.as_str() {
                    "word" => Kind::Str,
                    "count" => Kind::Int,
                    "decimal" => Kind::Decimal,
                    "flag" => Kind::Bool,
                    _ => Kind::List,
                })
            }
            "range" => {
                let mut ok = true;
                for a in args {
                    if let Ty::One(k) = self.expr(&a.value) {
                        if k != Kind::Int {
                            self.error(
                                format!("`!range` needs counts, found {}", k.name()),
                                a.value.span,
                            );
                            ok = false;
                        }
                    }
                }
                if ok && !(1..=2).contains(&args.len()) {
                    self.error(
                        "`!range` needs one or two counts, e.g. `!range(5)` or `!range(2, 8)`",
                        span,
                    );
                }
                Ty::One(Kind::Range)
            }
            "input" => {
                if args.len() > 1 {
                    self.error("`!input` takes at most one argument (the prompt)", span);
                }
                for a in args {
                    self.expr(&a.value);
                }
                Ty::One(Kind::Str)
            }
            other => {
                self.error(format!("unknown command `!{other}`"), span);
                for a in args {
                    self.expr(&a.value);
                }
                Ty::Any
            }
        }
    }
}
