use crate::ast::{BinOp, Expr, Program, Statement};
use crate::bytecode::{BytecodeProgram, Entry, Opcode};

/// Compiler for LyangLang - converts a checked program to bytecode
#[derive(Default)]
pub struct Compiler {
    program: BytecodeProgram,
    current_line: usize,
    /// Frame size of the current function, including hidden loop counters.
    slots: usize,
    /// Jumps to patch for each open loop: (`rok`, `arko`).
    loops: Vec<(Vec<usize>, Vec<usize>)>,
}

impl Compiler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compile(mut self, source: &Program) -> BytecodeProgram {
        for (i, func) in source.funcs.iter().enumerate() {
            self.program.functions.push(Entry {
                address: self.here(),
                params: func.params,
                slots: func.slots.len(),
            });
            self.slots = func.slots.len();
            self.block(&func.body);
            self.program.functions[i].slots = self.slots;
            if i == 0 {
                self.emit(Opcode::Halt);
            } else {
                self.emit(Opcode::PushNumber(0));
                self.emit(Opcode::Return);
            }
        }
        self.program
    }

    fn here(&self) -> usize {
        self.program.instructions.len()
    }

    fn emit(&mut self, opcode: Opcode) -> usize {
        self.program.instructions.push(opcode);
        self.program.lines.push(self.current_line);
        self.here() - 1
    }

    /// Compile a loop body; `arko` lands right after it. Returns the `rok` jumps.
    fn loop_body(&mut self, body: &[Statement]) -> Vec<usize> {
        self.loops.push(Default::default());
        self.block(body);
        let (breaks, continues) = self.loops.pop().expect("pushed above");
        self.land(continues);
        breaks
    }

    /// Point earlier jumps at the next instruction.
    fn land(&mut self, jumps: Vec<usize>) {
        for jump in jumps {
            self.program.instructions[jump] = Opcode::Jump(self.here());
        }
    }

    fn block(&mut self, body: &[Statement]) {
        for statement in body {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Let(slot, e, _) => {
                self.expr(e);
                self.emit(Opcode::StoreVariable(*slot));
            }
            Statement::SetIndex(slot, i, v, line) => {
                self.expr(i);
                self.expr(v);
                self.current_line = *line;
                self.emit(Opcode::SetIndex(*slot));
            }
            Statement::Print(e, _) => {
                self.expr(e);
                self.emit(Opcode::Print);
            }
            Statement::Do(e) => {
                self.expr(e);
                self.emit(Opcode::Pop);
            }
            Statement::Return(e, _) => {
                self.expr(e);
                self.emit(Opcode::Return);
            }
            Statement::While(c, body) => {
                let start = self.here();
                self.expr(c);
                let exit = self.emit(Opcode::JumpIfFalse(0));
                let breaks = self.loop_body(body);
                self.emit(Opcode::Jump(start));
                self.program.instructions[exit] = Opcode::JumpIfFalse(self.here());
                self.land(breaks);
            }
            Statement::For(slot, from, to, body, _) => {
                let (next, last) = (self.slots, self.slots + 1);
                self.slots += 2;
                self.expr(from);
                self.emit(Opcode::StoreVariable(next));
                self.expr(to);
                self.emit(Opcode::StoreVariable(last));
                let skip = self.test(next, BinOp::Le, last);
                let start = self.here();
                self.emit(Opcode::LoadVariable(next));
                self.emit(Opcode::StoreVariable(*slot));
                let breaks = self.loop_body(body);
                // Tested before adding 1, so the last value may be the largest number.
                let exit = self.test(next, BinOp::Lt, last);
                self.emit(Opcode::LoadVariable(next));
                self.emit(Opcode::PushNumber(1));
                self.emit(Opcode::Binary(BinOp::Add));
                self.emit(Opcode::StoreVariable(next));
                self.emit(Opcode::Jump(start));
                for jump in [skip, exit] {
                    self.program.instructions[jump] = Opcode::JumpIfFalse(self.here());
                }
                self.land(breaks);
            }
            Statement::Break | Statement::Continue => {
                let jump = self.emit(Opcode::Jump(0));
                let (breaks, continues) = self.loops.last_mut().expect("parser checks loops");
                if matches!(statement, Statement::Break) { breaks } else { continues }.push(jump);
            }
            Statement::If(arms, otherwise) => {
                let mut ends = Vec::new();
                for (c, body) in arms {
                    self.expr(c);
                    let next = self.emit(Opcode::JumpIfFalse(0));
                    self.block(body);
                    ends.push(self.emit(Opcode::Jump(0)));
                    self.program.instructions[next] = Opcode::JumpIfFalse(self.here());
                }
                self.block(otherwise.as_deref().unwrap_or(&[]));
                self.land(ends);
            }
        }
    }

    fn test(&mut self, a: usize, op: BinOp, b: usize) -> usize {
        self.emit(Opcode::LoadVariable(a));
        self.emit(Opcode::LoadVariable(b));
        self.emit(Opcode::Binary(op));
        self.emit(Opcode::JumpIfFalse(0))
    }

    fn expr(&mut self, e: &Expr) {
        let opcode = match e {
            Expr::Num(n) => Opcode::PushNumber(*n),
            Expr::Dec(d) => Opcode::PushDecimal(*d),
            Expr::Str(s) => Opcode::PushString(s.clone()),
            Expr::Var(slot, _) => Opcode::LoadVariable(*slot),
            Expr::Bin(op, a, b, line) => {
                self.expr(a);
                self.expr(b);
                self.current_line = *line;
                Opcode::Binary(*op)
            }
            Expr::Call(callee, args, line) => {
                for arg in args {
                    self.expr(arg);
                }
                self.current_line = *line;
                Opcode::Call(*callee)
            }
            Expr::Index(a, i, line) => {
                self.expr(a);
                self.expr(i);
                self.current_line = *line;
                Opcode::Index
            }
            Expr::And(a, b) | Expr::Or(a, b) => {
                let and = matches!(e, Expr::And(..));
                self.expr(a);
                let when_false = self.emit(Opcode::JumpIfFalse(0));
                if and { self.expr(b) } else { self.expr(&Expr::Num(1)) }
                let end = self.emit(Opcode::Jump(0));
                self.program.instructions[when_false] = Opcode::JumpIfFalse(self.here());
                if and { self.expr(&Expr::Num(0)) } else { self.expr(b) }
                self.land(vec![end]);
                return;
            }
            Expr::NewArray(n, fill, line) => {
                self.expr(n);
                self.unary(fill, *line, Opcode::NewArray)
            }
            Expr::Slice(s, from, count, line) => {
                self.expr(s);
                self.expr(from);
                self.unary(count, *line, Opcode::Slice)
            }
            Expr::Len(e, line) => self.unary(e, *line, Opcode::Len),
            Expr::ToNum(e, line) => self.unary(e, *line, Opcode::ToNum),
            Expr::ToDec(e, line) => self.unary(e, *line, Opcode::ToDec),
            Expr::Sqrt(e, line) => self.unary(e, *line, Opcode::Sqrt),
            Expr::ToStr(e) => {
                self.expr(e);
                Opcode::ToStr
            }
            Expr::Input => Opcode::Input,
        };
        self.emit(opcode);
    }

    fn unary(&mut self, e: &Expr, line: usize, opcode: Opcode) -> Opcode {
        self.expr(e);
        self.current_line = line;
        opcode
    }
}
