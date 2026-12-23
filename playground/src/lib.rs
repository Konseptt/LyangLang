//! The language compiled to WebAssembly for the browser playground.
#![allow(dead_code)]
#[path = "../../src/ast.rs"]
mod ast;
#[path = "../../src/bytecode.rs"]
mod bytecode;
#[path = "../../src/checker.rs"]
mod checker;
#[path = "../../src/compiler.rs"]
mod compiler;
#[path = "../../src/error.rs"]
mod error;
#[path = "../../src/lexer.rs"]
mod lexer;
#[path = "../../src/parser.rs"]
mod parser;
#[path = "../../src/token.rs"]
mod token;
#[path = "../../src/value.rs"]
mod value;
#[path = "../../src/vm.rs"]
mod vm;

use std::io::{BufWriter, Write};

#[link(wasm_import_module = "env")]
extern "C" {
    /// Provided by the page: show some output bytes.
    fn emit(data: *const u8, len: usize);
}

struct Page;

impl Write for Page {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        unsafe { emit(data.as_ptr(), data.len()) };
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// Run a program. Both texts are UTF-8 written into memory from `alloc`.
///
/// # Safety
/// The pointers and lengths must come from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn run(source: *const u8, source_len: usize, input: *const u8, input_len: usize) {
    let text = |data, len| String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(data, len) }).into_owned();
    let source = text(source, source_len);
    let input = text(input, input_len);
    value::INPUT.with(|lines| *lines.borrow_mut() = input.lines().map(String::from).collect());
    let mut out = BufWriter::new(Page);
    if let Err(e) = execute(&source, &mut out) {
        let _ = writeln!(out, "{e}");
    }
    let _ = out.flush();
}

fn execute(source: &str, out: &mut dyn Write) -> Result<(), error::NepalError> {
    let mut lexer = lexer::Lexer::new(source);
    let tokens = lexer.tokenize()?;
    let mut program = parser::Parser::new(tokens, lexer.lines).parse()?;
    checker::check(&mut program)?;
    vm::VM::new(compiler::Compiler::new().compile(&program), out).run()
}
