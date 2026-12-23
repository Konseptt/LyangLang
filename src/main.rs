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
#[command(name = env!("CARGO_BIN_NAME"), author, version, about, long_about = None)]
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
            native::build(&load(&file)?, &output, false)?;
            println!("Built {}", output.display());
            Ok(())
        },
        Some(Commands::Check { file }) => {
            check_program(&file)
        },
        None => {
            // Legacy mode - handle direct file input
            if let Some(file) = cli.input {
                let file = with_extension(file);
                if env!("CARGO_BIN_NAME") == "lyang" && !cli.vm {
                    run_fast(&file)
                } else {
                    run_program(&file, cli.vm)
                }
            } else {
                // No file given: print usage instead of silently running a file
                // from the current working directory.
                let name = env!("CARGO_BIN_NAME");
                eprintln!("Usage: {name} [OPTIONS] <FILE>");
                eprintln!("       {name} run <FILE> [--vm]");
                eprintln!("       {name} check <FILE>");
                eprintln!("       {name} new <NAME>");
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

/// `hello` means `hello.nbh` when that file exists.
fn with_extension(file: PathBuf) -> PathBuf {
    let full = file.with_extension("nbh");
    if file.extension().is_none() && full.is_file() { full } else { file }
}

/// Compile to a temporary native executable and run it. Without a working C
/// compiler, use the interpreter.
fn run_fast(file: &Path) -> Result<(), NepalError> {
    let program = load(file)?;
    match start_native(&program) {
        // Killed by a signal: no code to pass on.
        Ok(status) if !status.success() => std::process::exit(status.code().unwrap_or(1)),
        Ok(_) => Ok(()),
        Err(e) => {
            eprintln!("Note: running without native speed. {}", e);
            execute(&program, false, &mut std::io::BufWriter::new(std::io::stdout()))
        }
    }
}

/// An error means the program never started.
fn start_native(program: &ast::Program) -> Result<std::process::ExitStatus, NepalError> {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("lyang-{}-{}", std::process::id(), time.as_nanos()));
    // Fails if the name is taken, so nobody can plant a program there.
    std::fs::create_dir(&dir)?;
    let exe = dir.join("program").with_extension(std::env::consts::EXE_EXTENSION);
    let child = native::build(program, &exe, true).and_then(|_| Ok(std::process::Command::new(&exe).spawn()?));
    let status = child.and_then(|mut child| Ok(child.wait()?));
    // Windows cannot delete a running program, so clean up here as well.
    let _ = std::fs::remove_dir_all(&dir);
    status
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
    std::fs::write(readme, format!("# {}\n\nA LyangLang project.\n\n## Running\n\n```bash\nlyang main\n```\n", name))?;

    println!("Created new LyangLang project: {}", name);
    println!("  cd {}", name);
    println!("  lyang main");
    
    Ok(())
}

fn check_program(file: &Path) -> Result<(), NepalError> {
    load(file)?;
    println!("Program syntax is valid!");
    Ok(())
}

#[cfg(test)]
mod tests;
