use crate::bytecode::{BytecodeProgram, Opcode};
use crate::error::NepalError;
use crate::value::{binary, runtime, Value, MAX_CALLS};
use std::io::Write;

/// Virtual Machine for executing LyangLang bytecode
pub struct VM<'a> {
    program: BytecodeProgram,
    ip: usize,
    /// Each frame is its variables followed by its operands.
    stack: Vec<Value>,
    /// Start of the current frame in `stack`.
    base: usize,
    /// Return address and caller's base.
    frames: Vec<(usize, usize)>,
    out: &'a mut dyn Write,
}

impl<'a> VM<'a> {
    pub fn new(program: BytecodeProgram, out: &'a mut dyn Write) -> Self {
        let stack = vec![Value::Num(0); program.functions[0].slots];
        Self { program, ip: 0, stack, base: 0, frames: Vec::new(), out }
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().expect("compiler balances the stack")
    }

    /// Runs the bytecode program
    pub fn run(&mut self) -> Result<(), NepalError> {
        loop {
            let at = self.ip;
            self.ip += 1;
            match &self.program.instructions[at] {
                Opcode::PushNumber(n) => self.stack.push(Value::Num(*n)),
                Opcode::PushDecimal(d) => self.stack.push(Value::Dec(*d)),
                Opcode::PushString(s) => self.stack.push(Value::Str(s.clone())),
                Opcode::Pop => {
                    self.pop();
                }
                Opcode::StoreVariable(slot) => {
                    let slot = self.base + slot;
                    self.stack[slot] = self.pop();
                }
                Opcode::LoadVariable(slot) => {
                    let value = self.stack[self.base + slot].clone();
                    self.stack.push(value);
                }
                Opcode::Binary(op) => {
                    let op = *op;
                    let b = self.pop();
                    let a = self.pop();
                    self.stack.push(binary(op, &a, &b, self.program.lines[at])?);
                }
                Opcode::ToStr => {
                    let value = self.pop().into_str();
                    self.stack.push(value);
                }
                Opcode::ToNum => {
                    let value = self.pop().to_num(self.program.lines[at])?;
                    self.stack.push(value);
                }
                Opcode::ToDec => {
                    let value = self.pop().to_dec(self.program.lines[at])?;
                    self.stack.push(value);
                }
                Opcode::Sqrt => {
                    let value = self.pop().sqrt();
                    self.stack.push(value);
                }
                Opcode::Slice => {
                    let count = self.pop();
                    let from = self.pop();
                    let value = self.pop().slice(&from, &count, self.program.lines[at])?;
                    self.stack.push(value);
                }
                Opcode::NewArray => {
                    let fill = self.pop();
                    let value = Value::new_array(&self.pop(), fill, self.program.lines[at])?;
                    self.stack.push(value);
                }
                Opcode::Len => {
                    let value = self.pop().len();
                    self.stack.push(value);
                }
                Opcode::Index => {
                    let index = self.pop();
                    let value = self.pop().index(&index, self.program.lines[at])?;
                    self.stack.push(value);
                }
                Opcode::SetIndex(slot) => {
                    let slot = self.base + slot;
                    let value = self.pop();
                    let index = self.pop();
                    self.stack[slot].set_index(&index, value, self.program.lines[at])?;
                }
                Opcode::Print => {
                    let value = self.pop();
                    writeln!(self.out, "{}", value)?;
                }
                Opcode::Input => {
                    let value = Value::input(self.out)?;
                    self.stack.push(value);
                }
                Opcode::JumpIfFalse(address) => {
                    let address = *address;
                    if self.pop().num() == 0 {
                        self.ip = address;
                    }
                }
                Opcode::Jump(address) => self.ip = *address,
                Opcode::Call(callee) => {
                    if self.frames.len() == MAX_CALLS {
                        return runtime(self.program.lines[at], "too many nested calls");
                    }
                    let entry = &self.program.functions[*callee];
                    self.frames.push((self.ip, self.base));
                    self.base = self.stack.len() - entry.params;
                    self.stack.resize(self.base + entry.slots, Value::Num(0));
                    self.ip = entry.address;
                }
                Opcode::Return => {
                    let value = self.pop();
                    self.stack.truncate(self.base);
                    self.stack.push(value);
                    (self.ip, self.base) = self.frames.pop().expect("checker keeps 'firta' inside functions");
                }
                Opcode::Halt => return Ok(()),
            }
        }
    }
}
