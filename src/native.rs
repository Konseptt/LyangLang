//! Native backend: checked program -> C -> executable, using the system C
//! compiler (clang or gcc) as optimizer.
use crate::ast::{BinOp, Expr, Func, Program, Statement, Ty};
use crate::error::NepalError;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// A `temporary` executable deletes itself and its folder once it is running.
pub fn build(program: &Program, output: &Path, temporary: bool) -> Result<(), NepalError> {
    let cc = std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into());
    let mut child = Command::new(&cc)
        // No fused multiply-add: decimals must match the other backends.
        .args(["-O3", "-w", "-ffp-contract=off", "-x", "c", "-", "-lm", "-o"])
        .arg(output)
        .args(temporary.then_some("-DTEMPORARY"))
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| std::io::Error::new(e.kind(), format!("cannot run C compiler '{}' ({}). Install clang or gcc, or use 'lyangpiler run'", cc, e)))?;
    let sent = child.stdin.take().expect("stdin is piped").write_all(to_c(program).as_bytes());
    if !child.wait()?.success() {
        return Err(NepalError::RuntimeError("C compiler failed"));
    }
    Ok(sent?)
}

fn c_type(ty: Ty) -> &'static str {
    match ty {
        Ty::Num => "Num",
        Ty::Dec => "Dec",
        Ty::Str => "Str",
        Ty::Nums => "Nums",
        Ty::Decs => "Decs",
        Ty::Strs => "Strs",
    }
}

pub fn to_c(program: &Program) -> String {
    let mut c = String::from(include_str!("runtime.c"));
    let functions = || program.funcs.iter().enumerate().skip(1);
    for (i, f) in functions() {
        c += &format!("{};\n", signature(i, f));
    }
    for (i, f) in functions() {
        c += &format!("{} {{\n", signature(i, f));
        body(&mut c, program, f);
        // A function without any `firta` gives 0; others never get here.
        c += if f.ret == Ty::Num { "return 0;\n}\n" } else { "abort();\n}\n" };
    }
    c += "int main(int argc, char **argv) {\nsetup(argv[0]);\n";
    body(&mut c, program, &program.funcs[0]);
    c += "return 0;\n}\n";
    c
}

fn signature(i: usize, f: &Func) -> String {
    let params: Vec<String> = (0..f.params).map(|p| format!("{} v{}", c_type(f.types[p]), p)).collect();
    let params = if params.is_empty() { "void".into() } else { params.join(", ") };
    format!("static {} f{}({})", c_type(f.ret), i, params)
}

fn body(c: &mut String, program: &Program, f: &Func) {
    for slot in f.params..f.slots.len() {
        let _ = writeln!(c, "{} v{} = {{0}};", c_type(f.types[slot]), slot);
    }
    Gen { c, program, f, next: 0, mode: Mode::Checked, loops: Vec::new() }.block(&f.body);
}

/// What generated number arithmetic does about overflow and array bounds.
#[derive(Clone)]
enum Mode {
    /// Stop with an error at once.
    Checked,
    /// Record overflow in the named C flag and carry on; bounds are proven.
    Sticky(String),
    /// Overflow is proven impossible.
    Proven,
}

/// What an innermost loop body does, to decide whether it can run unchecked.
#[derive(Default)]
struct Scan<'a> {
    assigned: BTreeSet<usize>,
    indexes: Vec<(usize, &'a Expr)>,
    arithmetic: bool,
    stores: bool,
}

struct Gen<'a> {
    c: &'a mut String,
    program: &'a Program,
    f: &'a Func,
    next: usize,
    mode: Mode,
    /// Label number of each open loop.
    loops: Vec<usize>,
}

impl Gen<'_> {
    fn fresh(&mut self) -> usize {
        self.next += 1;
        self.next
    }

    /// Store `value` in a new temporary. One temporary per operation keeps the
    /// evaluation order left to right, which C itself does not promise.
    fn temp(&mut self, ty: Ty, value: String) -> String {
        let t = self.fresh();
        let _ = writeln!(self.c, "{} t{} = {};", c_type(ty), t, value);
        format!("t{}", t)
    }

    fn ty(&self, e: &Expr) -> Ty {
        match e {
            Expr::Str(_) | Expr::Input | Expr::ToStr(_) | Expr::Bin(BinOp::Concat, ..) => Ty::Str,
            Expr::NewArray(_, fill, _) => self.ty(fill).array_of(),
            Expr::Slice(..) => Ty::Str,
            Expr::Dec(_) | Expr::ToDec(..) | Expr::Sqrt(..) => Ty::Dec,
            Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem, a, ..) => self.ty(a),
            Expr::Index(a, ..) => self.ty(a).element().expect("checker guarantees an array"),
            Expr::Var(slot, _) => self.f.types[*slot],
            Expr::Call(callee, ..) => self.program.funcs[*callee].ret,
            _ => Ty::Num,
        }
    }

    fn block(&mut self, body: &[Statement]) {
        for statement in body {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Statement) {
        self.c.push_str("{\n");
        match statement {
            Statement::Let(slot, e, _) => {
                let value = self.expr(e);
                let _ = writeln!(self.c, "v{} = {};", slot, value);
            }
            Statement::SetIndex(slot, i, v, line) => {
                let i = self.index(i);
                let v = self.expr(v);
                if matches!(self.mode, Mode::Checked) {
                    let _ = writeln!(self.c, "BOUNDS(v{slot}, {i}, {line});");
                }
                let _ = writeln!(self.c, "v{slot}.p[{i}] = {v};");
            }
            Statement::Print(e, _) => {
                let print = match self.ty(e) {
                    Ty::Str => "print_str",
                    Ty::Dec => "print_dec",
                    _ => "print_num",
                };
                let value = self.expr(e);
                let _ = writeln!(self.c, "{}({});", print, value);
            }
            Statement::Do(e) => {
                self.expr(e);
            }
            Statement::Return(e, _) => {
                let value = self.expr(e);
                let _ = writeln!(self.c, "return {};", value);
            }
            Statement::While(c, body) => {
                let label = self.fresh();
                self.c.push_str("for (;;) {\n");
                let c = self.expr(c);
                let _ = writeln!(self.c, "if (!{}) break;", c);
                self.loop_body(body, label);
                let _ = writeln!(self.c, "}}\nbreak{}:;", label);
            }
            Statement::For(slot, from, to, body, _) => self.count_loop(*slot, from, to, body),
            Statement::Break => {
                let _ = writeln!(self.c, "goto break{};", self.loops.last().expect("parser checks loops"));
            }
            Statement::Continue => {
                let _ = writeln!(self.c, "goto next{};", self.loops.last().expect("parser checks loops"));
            }
            Statement::If(arms, otherwise) => {
                // Flat gotos: long `aile feri` chains would exceed C nesting limits.
                let end = self.fresh();
                for (c, body) in arms {
                    let c = self.expr(c);
                    let _ = writeln!(self.c, "if ({}) {{", c);
                    self.block(body);
                    let _ = writeln!(self.c, "goto end{};\n}}", end);
                }
                self.block(otherwise.as_deref().unwrap_or(&[]));
                let _ = writeln!(self.c, "end{}:;", end);
            }
        }
        self.c.push_str("}\n");
    }

    fn loop_body(&mut self, body: &[Statement], label: usize) {
        self.loops.push(label);
        self.block(body);
        self.loops.pop();
        let _ = writeln!(self.c, "next{}:;", label);
    }

    /// `doharyau`. Where possible an unchecked copy of the loop runs first:
    /// every index is a straight line in the loop variable, so checking it at
    /// both ends covers the whole range. Overflow only sets a flag. If the flag
    /// is set, variables are restored and the checked copy reruns the loop and
    /// reports the exact error.
    fn count_loop(&mut self, slot: usize, from: &Expr, to: &Expr, body: &[Statement]) {
        let label = self.fresh();
        let from = self.expr(from);
        let to = self.expr(to);
        let _ = writeln!(self.c, "Num lo{label} = {from}, hi{label} = {to};\nif (lo{label} <= hi{label}) {{");
        if let Some(scan) = self.scan_loop(slot, body) {
            let flag = format!("bad{label}");
            let _ = writeln!(self.c, "if (hi{label} < INT64_MAX) {{\nint {flag} = 0;");
            self.mode = Mode::Sticky(flag.clone());
            for end in ["lo", "hi"] {
                let _ = writeln!(self.c, "v{slot} = {end}{label};");
                for (array, index) in &scan.indexes {
                    let index = self.expr(index);
                    let _ = writeln!(self.c, "{flag} |= (uint64_t){index} >= (uint64_t)v{array}.len;");
                }
            }
            let _ = writeln!(self.c, "if (!{flag}) {{");
            for v in &scan.assigned {
                let _ = writeln!(self.c, "{} old{label}_{v} = v{v};", c_type(self.f.types[*v]));
            }
            let _ = writeln!(self.c, "for (Num k = lo{label}; k <= hi{label}; k++) {{\nv{slot} = k;");
            self.block(body);
            let _ = writeln!(self.c, "}}\nif (!{flag}) goto break{label};");
            for v in &scan.assigned {
                let _ = writeln!(self.c, "v{v} = old{label}_{v};");
            }
            self.c.push_str("}\n}\n");
            self.mode = Mode::Checked;
        }
        // Tested before adding 1, so the last value may be the largest number.
        let _ = writeln!(self.c, "for (Num k = lo{label};; k++) {{\nv{slot} = k;");
        self.loop_body(body, label);
        let _ = writeln!(self.c, "if (k == hi{label}) break;\n}}\n}}\nbreak{label}:;");
    }

    /// `None` unless the loop can safely run unchecked, and would gain from it.
    fn scan_loop<'e>(&self, slot: usize, body: &'e [Statement]) -> Option<Scan<'e>> {
        let mut scan = Scan::default();
        let simple = self.scan_block(body, &mut scan)
            // The checked copy can only rerun work that left no trace.
            && !(scan.stores && scan.arithmetic)
            && (scan.arithmetic || !scan.indexes.is_empty())
            && !scan.assigned.contains(&slot)
            && scan.indexes.iter().all(|(array, index)| {
                !scan.assigned.contains(array) && degree(index, slot, &scan.assigned).is_some()
            });
        simple.then_some(scan)
    }

    fn scan_block<'e>(&self, body: &'e [Statement], scan: &mut Scan<'e>) -> bool {
        body.iter().all(|statement| match statement {
            Statement::Let(slot, e, _) => {
                scan.assigned.insert(*slot);
                self.scan_expr(e, scan)
            }
            Statement::SetIndex(slot, i, v, _) => {
                scan.stores = true;
                scan.indexes.push((*slot, i));
                self.scan_expr(v, scan)
            }
            Statement::If(arms, otherwise) => {
                arms.iter().all(|(c, b)| self.scan_expr(c, scan) && self.scan_block(b, scan))
                    && self.scan_block(otherwise.as_deref().unwrap_or(&[]), scan)
            }
            _ => false,
        })
    }

    /// Accepts only expressions that cannot fail other than by overflow or index.
    fn scan_expr<'e>(&self, e: &'e Expr, scan: &mut Scan<'e>) -> bool {
        match e {
            Expr::Num(_) | Expr::Dec(_) | Expr::Var(..) => true,
            Expr::Bin(op, a, b, _) => {
                let number = self.ty(a) == Ty::Num;
                let safe = match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul => {
                        scan.arithmetic |= number;
                        true
                    }
                    BinOp::Div | BinOp::Rem => !number || matches!(**b, Expr::Num(n) if n != 0 && n != -1),
                    _ => self.ty(a) != Ty::Str,
                };
                safe && self.scan_expr(a, scan) && self.scan_expr(b, scan)
            }
            Expr::And(a, b) | Expr::Or(a, b) => self.scan_expr(a, scan) && self.scan_expr(b, scan),
            Expr::Index(a, i, _) => match **a {
                Expr::Var(slot, _) => {
                    scan.indexes.push((slot, i));
                    true
                }
                _ => false,
            },
            Expr::Len(a, _) => matches!(**a, Expr::Var(..)) && self.ty(a) != Ty::Str,
            Expr::ToDec(e, _) | Expr::Sqrt(e, _) => self.ty(e) != Ty::Str && self.scan_expr(e, scan),
            _ => false,
        }
    }

    /// An array index; in an unchecked loop its range is already proven.
    fn index(&mut self, i: &Expr) -> String {
        let proven = match self.mode {
            Mode::Checked => Mode::Checked,
            _ => Mode::Proven,
        };
        let mode = std::mem::replace(&mut self.mode, proven);
        let i = self.expr(i);
        self.mode = mode;
        i
    }

    /// Emit the code for `e` and return a side-effect-free C operand.
    fn expr(&mut self, e: &Expr) -> String {
        match e {
            Expr::Num(n) => format!("INT64_C({})", n),
            Expr::Dec(d) => format!("({:e})", d),
            Expr::Str(s) => {
                let mut text = String::new();
                for b in s.bytes() {
                    let _ = write!(text, "\\{:03o}", b);
                }
                format!("((Str){{{}, \"{}\"}})", s.len(), text)
            }
            Expr::Var(slot, _) => format!("v{}", slot),
            Expr::Bin(op, a, b, line) => {
                let ty = self.ty(a);
                let text = ty == Ty::Str;
                let a = self.expr(a);
                let b = self.expr(b);
                let compare = match op {
                    BinOp::Concat => return self.temp(Ty::Str, format!("concat({a}, {b})")),
                    BinOp::Eq if text => return self.temp(Ty::Num, format!("same({a}, {b})")),
                    BinOp::Ne if text => return self.temp(Ty::Num, format!("!same({a}, {b})")),
                    BinOp::Eq => "==",
                    BinOp::Ne => "!=",
                    BinOp::Lt => "<",
                    BinOp::Gt => ">",
                    BinOp::Le => "<=",
                    BinOp::Ge => ">=",
                    _ => {
                        let (name, symbol) = match op {
                            BinOp::Add => ("add", "+"),
                            BinOp::Sub => ("sub", "-"),
                            BinOp::Mul => ("mul", "*"),
                            BinOp::Div => ("div", "/"),
                            _ => ("rem", "%"),
                        };
                        if ty == Ty::Dec && *op == BinOp::Rem {
                            return self.temp(ty, format!("fmod({a}, {b})"));
                        }
                        let divides = matches!(op, BinOp::Div | BinOp::Rem);
                        match &self.mode {
                            Mode::Sticky(flag) if ty == Ty::Num && !divides => {
                                let flag = flag.clone();
                                let t = self.fresh();
                                let _ = writeln!(self.c, "Num t{t}; {flag} |= __builtin_{name}_overflow({a}, {b}, &t{t});");
                                return format!("t{t}");
                            }
                            Mode::Checked if ty == Ty::Num => {}
                            _ => return self.temp(ty, format!("{a} {symbol} {b}")),
                        }
                        let t = self.fresh();
                        let _ = match op {
                            BinOp::Add => writeln!(self.c, "Num t{t}; ADD(t{t}, {a}, {b}, {line});"),
                            BinOp::Sub => writeln!(self.c, "Num t{t}; SUB(t{t}, {a}, {b}, {line});"),
                            BinOp::Mul => writeln!(self.c, "Num t{t}; MUL(t{t}, {a}, {b}, {line});"),
                            BinOp::Div => writeln!(self.c, "Num t{t}; DIVIDE(t{t}, {a}, /, {b}, {line});"),
                            BinOp::Rem => writeln!(self.c, "Num t{t}; DIVIDE(t{t}, {a}, %, {b}, {line});"),
                            _ => unreachable!("resolved by the checker"),
                        };
                        return format!("t{t}");
                    }
                };
                self.temp(Ty::Num, format!("{a} {compare} {b}"))
            }
            Expr::Call(callee, args, _) => {
                let args: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                let ret = self.program.funcs[*callee].ret;
                self.temp(ret, format!("f{}({})", callee, args.join(", ")))
            }
            Expr::And(a, b) | Expr::Or(a, b) => {
                let t = self.fresh();
                let a = self.expr(a);
                let not = if matches!(e, Expr::And(..)) { "" } else { "!" };
                let _ = writeln!(self.c, "Num t{t} = {a};\nif ({not}{a}) {{");
                let b = self.expr(b);
                let _ = writeln!(self.c, "t{t} = {b};\n}}");
                format!("t{t}")
            }
            Expr::Index(a, i, line) => {
                let ty = self.ty(e);
                let a = self.expr(a);
                let i = self.index(i);
                if matches!(self.mode, Mode::Checked) {
                    let _ = writeln!(self.c, "BOUNDS({a}, {i}, {line});");
                }
                self.temp(ty, format!("{a}.p[{i}]"))
            }
            Expr::NewArray(n, fill, line) => {
                let ty = self.ty(e);
                let n = self.expr(n);
                let fill = self.expr(fill);
                self.temp(ty, format!("new_{}({n}, {fill}, {line})", c_type(ty)))
            }
            Expr::Len(a, _) => {
                let text = self.ty(a) == Ty::Str;
                let a = self.expr(a);
                if text { self.temp(Ty::Num, format!("str_len({a})")) } else { format!("{a}.len") }
            }
            Expr::Slice(s, from, count, line) => {
                let s = self.expr(s);
                let from = self.expr(from);
                let count = self.expr(count);
                self.temp(Ty::Str, format!("slice({s}, {from}, {count}, {line})"))
            }
            Expr::ToNum(e, line) => {
                let ty = self.ty(e);
                let e = self.expr(e);
                match ty {
                    Ty::Str => self.temp(Ty::Num, format!("parse_num({e}, {line})")),
                    Ty::Dec => self.temp(Ty::Num, format!("dec_to_num({e}, {line})")),
                    _ => e,
                }
            }
            Expr::ToDec(e, line) => {
                let ty = self.ty(e);
                let e = self.expr(e);
                match ty {
                    Ty::Str => self.temp(Ty::Dec, format!("parse_dec({e}, {line})")),
                    _ => self.temp(Ty::Dec, format!("(Dec){e}")),
                }
            }
            Expr::Sqrt(e, _) => {
                let e = self.expr(e);
                self.temp(Ty::Dec, format!("sqrt({e})"))
            }
            Expr::ToStr(e) => {
                let to_str = if self.ty(e) == Ty::Dec { "dec_to_str" } else { "to_str" };
                let e = self.expr(e);
                self.temp(Ty::Str, format!("{to_str}({e})"))
            }
            Expr::Input => self.temp(Ty::Str, "input()".into()),
        }
    }
}

/// Degree of `e` in the loop variable: 0 if constant during the loop, 1 if a
/// straight line, `None` if neither can be shown.
fn degree(e: &Expr, slot: usize, assigned: &BTreeSet<usize>) -> Option<u8> {
    match e {
        Expr::Num(_) => Some(0),
        Expr::Var(v, _) if *v == slot => Some(1),
        Expr::Var(v, _) if !assigned.contains(v) => Some(0),
        Expr::Bin(op, a, b, _) => {
            let (a, b) = (degree(a, slot, assigned)?, degree(b, slot, assigned)?);
            match op {
                BinOp::Add | BinOp::Sub => Some(a.max(b)),
                BinOp::Mul if a + b < 2 => Some(a + b),
                _ => None,
            }
        }
        _ => None,
    }
}
