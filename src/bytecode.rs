/// Bytecode module for LyangLang virtual machine (Lyangpiler)
/// Defines bytecode instructions that the VM will execute
use crate::ast::BinOp;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum Opcode {
    PushNumber(i64),
    PushDecimal(f64),
    PushString(Rc<str>),
    Pop,

    // Slots are relative to the current call frame
    StoreVariable(usize),
    LoadVariable(usize),

    Binary(BinOp),
    ToStr,
    ToNum,
    ToDec,
    Sqrt,

    NewArray,
    Len,
    Index,
    Slice,
    SetIndex(usize),

    Print,
    Input,

    JumpIfFalse(usize),
    Jump(usize),
    Call(usize),
    Return,
    Halt,
}

/// Where a function starts and how large its frame is.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub address: usize,
    pub params: usize,
    pub slots: usize,
}

/// Bytecode program - a sequence of instructions
#[derive(Debug, Default)]
pub struct BytecodeProgram {
    pub instructions: Vec<Opcode>,
    /// Source line of each instruction.
    pub lines: Vec<usize>,
    pub functions: Vec<Entry>,
}
