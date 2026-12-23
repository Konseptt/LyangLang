mod token;
mod error;
mod ast;
mod lexer;
mod parser;
mod interpreter;
mod bytecode;
mod vm;
mod compiler;
mod checker;
mod native;
mod value;

use clap::{Parser, Subcommand};
use crate::error::NepalError;
use crate::lexer::Lexer;
use crate::parser::Parser as LyangParser;
use crate::compiler::Compiler;
use crate::vm::VM;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Input file to process
    #[arg(value_name = "FILE")]
    input: Option<PathBuf>,

    /// Use VM mode for execution
    #[arg(short, long)]
    vm: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a LyangLang program
    Run {
        /// Input file to run
        file: PathBuf,
        
        /// Use VM mode
        #[arg(short, long)]
        vm: bool,
    },
    
    /// Compile a program to a native executable (needs clang or gcc)
    Build {
        /// Input file to compile
        file: PathBuf,

        /// Output path (default: the input name without its extension)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Create a new LyangLang project
    New {
        /// Project name
        name: String,
    },

    /// Check a program for errors without running it
    Check {
        /// Input file to check
        file: PathBuf,
    },
}

fn main() {
    // The recursive passes get a large stack; unused pages cost nothing.
    let worker = std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(real_main)
        .expect("cannot start main thread");
    match worker.join() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("{}", e);
            std::process::exit(1);
        }
        Err(_) => std::process::exit(101),
    }
}

fn real_main() -> Result<(), NepalError> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Run { file, vm }) => {
            // Honor either the top-level `--vm` or the subcommand `--vm`, so the
            // top-level flag is no longer silently dropped for `run`.
            run_program(&file, vm || cli.vm)
        },
        Some(Commands::New { name }) => {
            create_project(&name)
        },
        Some(Commands::Build { file, output }) => {
            let output = output.unwrap_or_else(|| file.with_extension(std::env::consts::EXE_EXTENSION));
            if output == file {
                return Err(NepalError::RuntimeError("Output would overwrite the source file; use -o"));
            }
            native::build(&load(&file)?, &output)?;
            println!("Built {}", output.display());
            Ok(())
        },
        Some(Commands::Check { file }) => {
            check_program(&file)
        },
        None => {
            // Legacy mode - handle direct file input
            if let Some(file) = cli.input {
                run_program(&file, cli.vm)
            } else {
                // No file given: print usage instead of silently running a file
                // from the current working directory.
                eprintln!("Usage: lyangpiler [OPTIONS] <FILE>");
                eprintln!("       lyangpiler run <FILE> [--vm]");
                eprintln!("       lyangpiler check <FILE>");
                eprintln!("       lyangpiler new <NAME>");
                Err(NepalError::RuntimeError("No input file specified"))
            }
        },
    }
}

/// Read, parse and type-check a program.
fn load(file: &Path) -> Result<ast::Program, NepalError> {
    let input = std::fs::read_to_string(file)
        .map_err(|_| NepalError::RuntimeError("Failed to read file"))?;
    front_end(&input)
}

fn front_end(input: &str) -> Result<ast::Program, NepalError> {
    let mut lexer = Lexer::new(input);
    let tokens = lexer.tokenize()?;
    let mut program = LyangParser::new(tokens, lexer.lines).parse()?;
    checker::check(&mut program)?;
    Ok(program)
}

fn execute(program: &ast::Program, use_vm: bool, out: &mut dyn Write) -> Result<(), NepalError> {
    let result = if use_vm {
        VM::new(Compiler::new().compile(program), out).run()
    } else {
        interpreter::Interpreter::new(program, out).run()
    };
    // Show everything printed before a runtime error.
    out.flush()?;
    result
}

fn run_program(file: &Path, use_vm: bool) -> Result<(), NepalError> {
    let program = load(file)?;
    if use_vm {
        println!("Running with Lyangpiler VM");
    }
    execute(&program, use_vm, &mut std::io::BufWriter::new(std::io::stdout()))?;
    if use_vm {
        println!("Program execution completed.");
    }
    Ok(())
}

fn create_project(name: &str) -> Result<(), NepalError> {
    let project_dir = PathBuf::from(name);
    if project_dir.exists() {
        return Err(NepalError::RuntimeError("Project directory already exists"));
    }

    std::fs::create_dir(&project_dir)?;
    
    // Create main.nbh
    let main_file = project_dir.join("main.nbh");
    std::fs::write(main_file, "bol mug \"Namaste, world!\"")?;
    
    // Create README.md
    let readme = project_dir.join("README.md");
    std::fs::write(readme, format!("# {}\n\nA LyangLang project.\n\n## Running\n\n```bash\nlyangpiler main.nbh --vm\n```\n", name))?;

    println!("Created new LyangLang project: {}", name);
    println!("  cd {}", name);
    println!("  lyangpiler main.nbh --vm");
    
    Ok(())
}

fn check_program(file: &Path) -> Result<(), NepalError> {
    load(file)?;
    println!("Program syntax is valid!");
    Ok(())
}

#[cfg(test)]
mod tests;
