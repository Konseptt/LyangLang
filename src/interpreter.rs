use crate::ast::{Expr, Program, Statement};
use crate::error::NepalError;
use crate::value::{binary, runtime, Value, MAX_CALLS};
use std::io::Write;

type Res<T> = Result<T, NepalError>;

/// How a block ended.
enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

/// Tree-walking backend. Expects a program accepted by `checker::check`.
pub struct Interpreter<'a> {
    program: &'a Program,
    out: &'a mut dyn Write,
    calls: usize,
}

impl<'a> Interpreter<'a> {
    pub fn new(program: &'a Program, out: &'a mut dyn Write) -> Self {
        Interpreter { program, out, calls: 0 }
    }

    pub fn run(&mut self) -> Res<()> {
        let main = &self.program.funcs[0];
        let mut variables = vec![Value::Num(0); main.slots.len()];
        self.block(&main.body, &mut variables)?;
        Ok(())
    }

    fn block(&mut self, body: &'a [Statement], variables: &mut Vec<Value>) -> Res<Flow> {
        for statement in body {
            match statement {
                Statement::Let(slot, e, _) => variables[*slot] = self.expr(e, variables)?,
                Statement::SetIndex(slot, i, v, line) => {
                    let index = self.expr(i, variables)?;
                    let value = self.expr(v, variables)?;
                    variables[*slot].set_index(&index, value, *line)?;
                }
                Statement::Print(e, _) => {
                    let value = self.expr(e, variables)?;
                    writeln!(self.out, "{}", value)?;
                }
                Statement::Do(e) => {
                    self.expr(e, variables)?;
                }
                Statement::Return(e, _) => return self.expr(e, variables).map(Flow::Return),
                Statement::Break => return Ok(Flow::Break),
                Statement::Continue => return Ok(Flow::Continue),
                Statement::While(c, body) => {
                    while self.expr(c, variables)?.num() != 0 {
                        match self.block(body, variables)? {
                            Flow::Break => break,
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                            Flow::Next | Flow::Continue => {}
                        }
                    }
                }
                Statement::For(slot, from, to, body, _) => {
                    let from = self.expr(from, variables)?.num();
                    let to = self.expr(to, variables)?.num();
                    for i in from..=to {
                        variables[*slot] = Value::Num(i);
                        match self.block(body, variables)? {
                            Flow::Break => break,
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                            Flow::Next | Flow::Continue => {}
                        }
                    }
                }
                Statement::If(arms, otherwise) => {
                    let mut chosen = otherwise.as_deref();
                    for (c, body) in arms {
                        if self.expr(c, variables)?.num() != 0 {
                            chosen = Some(body);
                            break;
                        }
                    }
                    match self.block(chosen.unwrap_or(&[]), variables)? {
                        Flow::Next => {}
                        flow => return Ok(flow),
                    }
                }
            }
        }
        Ok(Flow::Next)
    }

    fn expr(&mut self, e: &'a Expr, variables: &mut Vec<Value>) -> Res<Value> {
        Ok(match e {
            Expr::Num(n) => Value::Num(*n),
            Expr::Dec(d) => Value::Dec(*d),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Var(slot, _) => variables[*slot].clone(),
            Expr::Bin(op, a, b, line) => {
                let a = self.expr(a, variables)?;
                let b = self.expr(b, variables)?;
                binary(*op, &a, &b, *line)?
            }
            Expr::Call(callee, args, line) => {
                let func = &self.program.funcs[*callee];
                let mut frame = Vec::with_capacity(func.slots.len());
                for arg in args {
                    frame.push(self.expr(arg, variables)?);
                }
                if self.calls == MAX_CALLS {
                    return runtime(*line, "too many nested calls");
                }
                frame.resize(func.slots.len(), Value::Num(0));
                self.calls += 1;
                let value = self.block(&func.body, &mut frame)?;
                self.calls -= 1;
                match value {
                    Flow::Return(value) => value,
                    _ => Value::Num(0),
                }
            }
            Expr::Index(a, i, line) => {
                let a = self.expr(a, variables)?;
                let i = self.expr(i, variables)?;
                a.index(&i, *line)?
            }
            Expr::And(a, b) => match self.expr(a, variables)?.num() {
                0 => Value::Num(0),
                _ => self.expr(b, variables)?,
            },
            Expr::Or(a, b) => match self.expr(a, variables)?.num() {
                0 => self.expr(b, variables)?,
                _ => Value::Num(1),
            },
            Expr::NewArray(n, fill, line) => {
                let n = self.expr(n, variables)?;
                let fill = self.expr(fill, variables)?;
                Value::new_array(&n, fill, *line)?
            }
            Expr::Slice(s, from, count, line) => {
                let s = self.expr(s, variables)?;
                let from = self.expr(from, variables)?;
                let count = self.expr(count, variables)?;
                s.slice(&from, &count, *line)?
            }
            Expr::Len(a, _) => self.expr(a, variables)?.len(),
            Expr::ToNum(e, line) => self.expr(e, variables)?.to_num(*line)?,
            Expr::ToDec(e, line) => self.expr(e, variables)?.to_dec(*line)?,
            Expr::Sqrt(e, _) => self.expr(e, variables)?.sqrt(),
            Expr::ToStr(e) => self.expr(e, variables)?.into_str(),
            Expr::Input => Value::input(self.out)?,
        })
    }
}
