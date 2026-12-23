# LyangLang

A simple, safe programming language with Romanized Nepali words. It compiles to fast native programs.

**[Try it in your browser](https://konseptt.github.io/LyangLang/)**, nothing to install.

Source files use `.nbh`. The compiler is `lyangpiler`, written in Rust.

Three backends: tree-walking interpreter (default), bytecode VM (`--vm`) and native executables (`build`). The test suite runs the same programs on all three and requires identical output.

[![crates.io](https://img.shields.io/crates/v/lyanglyang)](https://crates.io/crates/lyanglyang)
![License](https://img.shields.io/badge/license-MIT-green)
![Build](https://img.shields.io/github/actions/workflow/status/Konseptt/LyangLang/build.yml?branch=main&label=build)

## Install

**Quickest (no Rust needed):**

```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/Konseptt/LyangLang/main/install.sh | bash

# Windows (PowerShell)
irm https://raw.githubusercontent.com/Konseptt/LyangLang/main/install.ps1 | iex
```

**From crates.io (needs Rust):**

```bash
cargo install lyanglyang --locked
```

**Build from source:**

```bash
git clone https://github.com/Konseptt/LyangLang.git
cd LyangLang
cargo build --release
./target/release/lyang example
```

**Direct download:** grab the binary for your OS from [Releases](https://github.com/Konseptt/LyangLang/releases/latest).

| System | Download |
|--------|----------|
| Windows 64-bit | [lyangpiler-windows-x86_64.zip](https://github.com/Konseptt/LyangLang/releases/latest/download/lyangpiler-windows-x86_64.zip) |
| Linux 64-bit Intel/AMD | [lyangpiler-linux-x86_64.tar.gz](https://github.com/Konseptt/LyangLang/releases/latest/download/lyangpiler-linux-x86_64.tar.gz) |
| Linux 64-bit ARM | [lyangpiler-linux-aarch64.tar.gz](https://github.com/Konseptt/LyangLang/releases/latest/download/lyangpiler-linux-aarch64.tar.gz) |
| macOS Apple Silicon | [lyangpiler-macos-aarch64.tar.gz](https://github.com/Konseptt/LyangLang/releases/latest/download/lyangpiler-macos-aarch64.tar.gz) |
| macOS Intel | [lyangpiler-macos-x86_64.tar.gz](https://github.com/Konseptt/LyangLang/releases/latest/download/lyangpiler-macos-x86_64.tar.gz) |

## Run a program

```bash
lyang hello                       # compile hello.nbh and run it, in one step
```

`lyang` runs at native speed when clang or gcc is installed, and uses the interpreter when not.

`lyangpiler` gives more control:

```bash
lyangpiler run file.nbh           # tree-walking interpreter (default)
lyangpiler run file.nbh --vm      # bytecode VM backend
```

Legacy shorthand: `lyangpiler file.nbh --vm` works the same.

```bash
lyangpiler build file.nbh         # native executable (needs clang or gcc)
lyangpiler check file.nbh         # validate syntax and types, don't execute
lyangpiler new myproject          # scaffold a new project
```

After install, Mac/Linux users may need `source ~/.lyangpiler/enable.sh` or a fresh terminal for `lyangpiler` to appear on PATH.

## Language reference

Keywords are Romanized Nepali. Every word in a two-word keyword (like `bol mug`, `oi mug`) must be typed as-is.

### Print

```bash
bol mug "Namaste, world!"              // print literal string
bol mug "Namaste " + naam + "!"         // string concatenation with +
bol mug "Number: " + age                // variable in string (autoconverted)
```

### Variables

```bash
oi mug age = 25                         // declare number variable
oi mug naam = "Ram"                     // declare string variable
```

### Input

```bash
oi mug bhan naam                        // prompt "> ", read input into naam
```

`bhan` reads a string from the user. `anka(text)` converts it to a number:

```bash
oi mug bhan umer
oi mug arko = anka(umer) + 1
```

### Arithmetic

Numbers are 64-bit integers. Overflow stops the program with an error instead of wrapping silently.

```bash
mug jod a, b lai sum                    // sum = a + b
mug ghata a, b lai diff                 // diff = a - b
mug guna a, b lai prod                  // prod = a * b
mug bhag a, b lai quot                  // quot = a / b (division by zero stops with an error)
oi mug x = (a + b) * 2 - a % 3          // ordinary expressions work too
```

### Conditionals

```bash
// if-then-end
yedi age babaal "18" bhane
    bol mug "Adult"
sakiyo

// if-else if-end
yedi rang babaal "rato" bhane
    bol mug "Red"
aile feri rang babaal "nilo" bhane
    bol mug "Blue"
sakiyo
```

- `yedi` / `yadi`: if (both work, same token)
- `babaal`: equals comparison
- `laamo`: not-equals comparison
- `bhane`: then
- `sano` / `thulo`: less than / greater than. `<`, `>`, `<=`, `>=`, `==` and `!=` work too
- `ra` / `wa`: and / or, for example `yedi x > 1 ra x < 9 bhane`
- `aile feri`: else-if
- `natra`: else
- `sakiyo`: end of block

String comparisons ignore case for English letters (`"RATO" babaal "rato"` is true).

### Loops

```bash
doharyau i 1 dekhi 5 samma bhane        // i = 1, 2, 3, 4, 5
    bol mug i
sakiyo

oi mug i = 0
jaba samma i sano 5 bhane
    bol mug i
    oi mug i = i + 1
sakiyo
```

`rok` leaves a loop. `arko` skips to the next round.

### Functions

```bash
kaam fib(n)
    yedi n sano 2 bhane
        firta n
    sakiyo
    firta fib(n - 1) + fib(n - 2)
sakiyo
bol mug fib(20)
```

Functions see only their parameters and their own variables.

### Arrays

```bash
oi mug a = suchi(3)                     // three zeros
oi mug a[0] = 7
bol mug a[0] + lambai(a)                // lambai = length; prints 10
```

`suchi(3, "")` starts with empty texts, `suchi(3, 0.0)` with decimals. Arrays are shared, not copied, when passed or assigned.

### Decimals and text

```bash
bol mug 7 / 2                           // 3, whole numbers stay whole
bol mug 7 / 2.0                         // 3.5
bol mug bargamul(16)                    // 4, square root
bol mug dashamlab("2.5") + 1            // 3.5, text to decimal
bol mug anka(2.9)                       // 2, drops the fraction
bol mug lambai("Nepal")                 // 5, length
bol mug tukra("Nepal", 0, 3)            // Nep: start at 0, take 3
```

A variable that ever holds a decimal is a decimal everywhere. Decimal division by zero gives `inf`.

### Safety

- Types are inferred and checked before running. A variable keeps one type.
- Using a variable that might not have a value yet is an error before running.
- Whole-number overflow, whole-number division by zero and array bounds are always checked.
- Native programs do not free strings and arrays until they exit, so a long loop that keeps building strings uses more and more memory.

### Comments

```bash
// This is a comment, everything after // is ignored
```

### Keyword quick reference

| Syntax | Meaning | Nepali word |
|--------|---------|-------------|
| `bol mug` | print | bol = speak, mug = emphasis |
| `oi mug` | declare variable | oi = exclamation, mug = emphasis |
| `oi mug bhan` | read input | bhan = speak/say |
| `mug jod` | add | jod = join/add |
| `mug ghata` | subtract | ghata = decrease |
| `mug guna` | multiply | guna = multiply |
| `mug bhag` | divide | bhag = share/divide |
| `lai` | into (target of operation) | lai = to (dative) |
| `yedi` / `yadi` | if | yedi/yadi = if |
| `babaal` | equals condition | (slang, repurposed) |
| `laamo` | not-equals condition | laamo = long (repurposed) |
| `bhane` | then | bhane = then |
| `aile feri` | else-if | aile = now, feri = again |
| `natra` | else | natra = otherwise |
| `sano` / `thulo` | less / greater than | sano = small, thulo = big |
| `ra` / `wa` | and / or | ra = and, wa = or |
| `doharyau i 1 dekhi 5 samma` | count loop | doharyau = repeat, dekhi = from, samma = up to |
| `jaba samma` | while | jaba samma = as long as |
| `rok` / `arko` | break / continue | rok = stop, arko = next |
| `kaam` | function | kaam = work |
| `firta` | return | firta = back |
| `suchi(n)` | new array | suchi = list |
| `lambai(a)` | array length | lambai = length |
| `anka(x)` | to whole number | anka = digit |
| `dashamlab(x)` | to decimal | dashamlab = decimal |
| `tukra(s, i, n)` | part of a text | tukra = piece |
| `bargamul(x)` | square root | bargamul = square root |
| `sakiyo` | end block | sakiyo = finished/done |

## Examples

### Hello World

```bash
bol mug "Namaste, world!"
```

### Greet the user

```bash
bol mug "Timro naam k ho?"
oi mug bhan naam
bol mug "Namaste, " + naam + "!"
```

### Calculator

```bash
oi mug a = 12
oi mug b = 4

mug jod a, b lai sum
bol mug "Jod (add): " + sum
mug ghata a, b lai diff
bol mug "Ghata (subtract): " + diff
mug guna a, b lai prod
bol mug "Guna (multiply): " + prod
mug bhag a, b lai quot
bol mug "Bhag (divide): " + quot
```

### Color picker (conditionals)

```bash
bol mug "Timro man pasand rang?"
oi mug bhan rang

yedi rang babaal "rato" bhane
    bol mug "Rato rang, energy high!"
aile feri rang babaal "nilo" bhane
    bol mug "Nilo rang, chill vibes."
aile feri rang babaal "hariyo" bhane
    bol mug "Hariyo rang, nature mode."
sakiyo
```

### Full demos in repo

```bash
lyangpiler run example.nbh              # variables, arithmetic, I/O, conditions
lyangpiler run myapp/main.nbh           # shop calculator, slang, multi-branch
```

## Benchmarks

Same algorithms against `rustc -O3` 1.94.1 on an Apple M2 Pro. Best of 10, milliseconds, lower is better:

| program | LyangLang | Rust, overflow checks on | Rust, default release |
|---|---|---|---|
| fib(42) | 973 | 972 | 753 |
| primes(20000000) | 132 | 141 | 134 |
| matmul(700) | 245 | 387 | 169 |
| decmul(1000) | 151 | 153 | 153 |
| mandel(1000) | 165 | 167 | 190 |
| collatz(3000000) | 459 | 534 | 414 |

LyangLang always checks overflow, so the middle column compares equal safety. The Rust programs in [bench/](bench) are line-by-line translations; hand-tuned Rust can be faster. Results vary by machine and C compiler: on GitHub's x86-64 Linux machines with gcc, LyangLang won some and lost some (collatz and mandel were slower than Rust with overflow checks). Reproduce with `python3 bench/run.py target/release/lyangpiler`.

[Rattle](https://github.com/anthropics/rattle) is not in the table: it only targets x86-64 Linux and building its compiler needs 32 GiB of memory and hours of time, so we have not measured it.

How it gets there: `build` writes C and lets clang or gcc optimize it. For simple `doharyau` loops it checks the array range once before the loop, runs an unchecked copy, and falls back to the fully checked loop if any number overflowed.

## Error handling

Errors go to stderr with the line number, and the exit code is 1:

- `LexError`: malformed tokens or unterminated strings
- `ParseError`: grammar violations (missing `bhane`, `sakiyo`, etc.)
- `RuntimeError`: overflow, division by zero
- `NameError`: undefined variable
- `TypeError`: wrong type in arithmetic or comparison

## Project structure

```
src/
  lexer.rs          source → tokens
  parser.rs         tokens → AST
  ast.rs            Statement / expression types
  token.rs          Token enum
  interpreter.rs    tree-walking backend (default)
  checker.rs        type inference and checks
  value.rs          runtime values shared by interpreter and VM
  native.rs         AST → C → executable
  runtime.c         support code for native executables
  compiler.rs       AST → bytecode
  bytecode.rs       Opcode definitions
  vm.rs             bytecode VM backend
  error.rs          error types + formatting
  main.rs           CLI (clap)
docs/               browser playground (GitHub Pages)
playground/         WebAssembly build of the language for docs/
bench/              benchmark programs
example.nbh         feature tour
myapp/main.nbh      longer interactive demo
```

## Development

```bash
cargo build                               # build
cargo test                                # run tests (lexer, parser, vm, interpreter)
cargo test -- --nocapture                 # verbose output
cargo clippy                              # lints
cargo run -- run example.nbh --vm         # quick try
```

## Contributing

1. Fork the repo
2. Create a branch: `git checkout -b feature-name`
3. Make changes, add tests alongside
4. `cargo build && cargo test` must stay green
5. Push and open a pull request

## Troubleshooting

**Command not found after install?**
- Mac/Linux: `source ~/.lyangpiler/enable.sh` or open a new terminal
- Windows: confirm `%USERPROFILE%\.lyangpiler\bin` is on your PATH

**Build failures?**
- `rustup update stable` then `cargo clean && cargo build`

**Runtime errors?**
- Check for missing `sakiyo` to close blocks
- String comparisons: use `yedi var babaal "value"` not `yadi var == "value"`
- Arithmetic needs numbers: convert input with `anka(...)`

## License

MIT
