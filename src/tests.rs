//! Every program here runs on all three backends, which must agree.
use super::*;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        std::thread::Builder::new().stack_size(512 << 20).spawn_scoped(s, f).unwrap().join().unwrap()
    })
}

/// Output followed by the runtime error, if any.
fn run(source: &str) -> String {
    on_big_stack(|| {
        let program = front_end(source).unwrap_or_else(|e| panic!("{e}\n{source}"));
        let [walked, vm] = [false, true].map(|use_vm| {
            let mut out = Vec::new();
            let result = execute(&program, use_vm, &mut out);
            let mut text = String::from_utf8(out).unwrap();
            if let Err(e) = result {
                text += &format!("{e}\n");
            }
            text
        });
        assert_eq!(walked, vm, "interpreter and VM differ on:\n{source}");

        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let exe = std::env::temp_dir().join(format!("lyang-test-{}-{id}{}", std::process::id(), std::env::consts::EXE_SUFFIX));
        native::build(&program, &exe, false).unwrap();
        let result = Command::new(&exe).output().unwrap();
        std::fs::remove_file(&exe).unwrap();
        let native = String::from_utf8(result.stdout).unwrap() + &String::from_utf8(result.stderr).unwrap();
        assert_eq!(walked, native, "native build differs on:\n{source}");
        walked
    })
}

fn rejected(source: &str) -> String {
    on_big_stack(|| front_end(source).expect_err(source).to_string())
}

#[test]
fn original_syntax_still_works() {
    assert_eq!(
        run("oi mug a = 12\noi mug b = 4\nmug jod a, b lai s\nmug ghata a, b lai d\nmug guna a, b lai p\nmug bhag a, b lai q\n\
             bol mug \"r: \" + s + \" \" + d + \" \" + p + \" \" + q\noi mug t = jod a, b, a\nbol mug t"),
        "r: 16 8 48 3\n28\n"
    );
    assert_eq!(run("oi mug r = \"RATO\"\nyadi r babaal \"rato\" bhane bol mug \"same\" sakiyo"), "same\n");
    assert_eq!(run("oi mug n = 18\nyedi n babaal \"18\" bhane bol mug \"eq\" sakiyo yedi n laamo \"x\" bhane bol mug \"ne\" sakiyo"), "eq\nne\n");
}

#[test]
fn copy_plus_and_braces() {
    assert_eq!(run("oi mug a = 5\noi mug b = a\nbol mug b\noi mug c = a + b\nbol mug c\nbol mug \"{a}\""), "5\n10\n{a}\n");
    assert_eq!(run("bol mug 2 + 3 * (4 - 1) - -7 % 4\nbol mug -7 / 2"), "14\n-3\n");
}

#[test]
fn only_one_arm_of_a_chain_runs() {
    for middle in ["", "sakiyo\n"] {
        let source = format!(
            "oi mug r = \"a\"\nyedi r babaal \"a\" bhane\nbol mug 1\n{middle}aile feri r laamo \"b\" bhane\nbol mug 2\n{middle}natra\nbol mug 3\nsakiyo"
        );
        assert_eq!(run(&source), "1\n");
    }
    // `sakiyo` closes the inner if, so the arm belongs to the outer one.
    assert_eq!(
        run("oi mug x = 1\nyedi x babaal 2 bhane\nyedi x babaal 2 bhane\nbol mug 1\nsakiyo\naile feri x babaal 1 bhane\nbol mug 2\nsakiyo"),
        "2\n"
    );
}

#[test]
fn long_chain_does_not_overflow_the_stack() {
    let arms = "aile feri r babaal \"b\" bhane\nbol mug 1\n".repeat(5000);
    assert_eq!(run(&format!("oi mug r = \"z\"\nyedi r babaal \"a\" bhane\nbol mug 0\n{arms}natra\nbol mug 9\nsakiyo")), "9\n");
}

#[test]
fn loops_functions_arrays() {
    assert_eq!(
        run("kaam fib(n)\nyedi n sano 2 bhane firta n sakiyo\nfirta fib(n - 1) + fib(n - 2)\nsakiyo\nbol mug fib(20)"),
        "6765\n"
    );
    assert_eq!(
        run("kaam fill(a, v)\noi mug i = 0\njaba samma i sano lambai(a) bhane\noi mug a[i] = v * i\noi mug i = i + 1\nsakiyo\nsakiyo\n\
             oi mug a = suchi(5)\nfill(a, 3)\nbol mug a[4] + a[1]"),
        "15\n"
    );
    // Mutual recursion, a string result and use before definition.
    assert_eq!(
        run("bol mug even(7)\nkaam even(n) yedi n babaal 0 bhane firta \"yes\" sakiyo firta odd(n - 1) sakiyo\n\
             kaam odd(n) yedi n babaal 0 bhane firta \"no\" sakiyo firta even(n - 1) sakiyo"),
        "no\n"
    );
}

#[test]
fn arguments_run_left_to_right() {
    assert_eq!(run("kaam p(x) bol mug x firta x sakiyo\nkaam s(a, b, c) firta a sakiyo\nbol mug s(p(1), p(2), p(3)) + p(4)"), "1\n2\n3\n4\n5\n");
}

#[test]
fn new_words_stay_usable_as_names() {
    assert_eq!(run("oi mug kaam = 1\noi mug sano = 2\noi mug natra = 3\nyedi sano sano natra bhane bol mug kaam sakiyo"), "1\n");
}

#[test]
fn runtime_errors() {
    let max = "oi mug m = 9223372036854775807\noi mug low = -m - 1\n";
    for (code, message) in [
        ("bol mug m + 1", "arithmetic overflow"),
        ("bol mug low - 1", "arithmetic overflow"),
        ("bol mug m * 2", "arithmetic overflow"),
        ("bol mug low / -1", "arithmetic overflow"),
        ("bol mug low % -1", "arithmetic overflow"),
        ("bol mug m / (m - m)", "Division by zero"),
        ("bol mug m % 0", "Division by zero"),
        ("oi mug a = suchi(3) bol mug a[3]", "index out of bounds"),
        ("oi mug a = suchi(3) bol mug a[-1]", "index out of bounds"),
        ("oi mug a = suchi(0) oi mug a[0] = 1", "index out of bounds"),
        ("oi mug a = suchi(-1)", "invalid suchi size"),
        ("oi mug a = suchi(m)", "invalid suchi size"),
        ("bol mug anka(\"12x\")", "text is not a number"),
        ("bol mug anka(\"9223372036854775808\")", "text is not a number"),
        ("bol mug anka(\"\")", "text is not a number"),
    ] {
        assert_eq!(run(&format!("bol mug \"start\"\n{max}{code}")), format!("start\nRuntime error at line 4: {message}\n"), "{code}");
    }
    assert_eq!(run(&format!("{max}bol mug low\nbol mug anka(\" -9223372036854775808 \")")), "-9223372036854775808\n-9223372036854775808\n");
}

#[test]
fn uncalled_functions_infer_types_from_use() {
    for body in [
        "yedi 1 babaal 2 bhane firta \"x\" sakiyo\nfirta p",
        "firta anka(p)",
        "oi mug t = \"x\"\noi mug t = p\nfirta t",
        "firta lambai(p)",
        "firta g(p)",
        "yedi 1 babaal 2 bhane firta \"x\" sakiyo\nfirta 1 + (p + 2)",
        "yedi 1 babaal 2 bhane firta \"x\" sakiyo\nfirta p + p",
        "firta p[0] + 1",
        "firta lambai(p) + lambai(p + \"x\")",
        "oi mug t = p + 0.5\nfirta t",
    ] {
        let g = "kaam g(s)\nfirta s\nsakiyo\nbol mug g(\"y\")";
        assert_eq!(run(&format!("kaam f(p)\n{body}\nsakiyo\n{g}")), "y\n", "{body}");
    }
}

#[test]
fn runaway_recursion_is_reported() {
    let program = on_big_stack(|| front_end("kaam f(n) firta f(n + 1) + 1 sakiyo\nbol mug f(0)").unwrap().funcs.len());
    assert_eq!(program, 2);
    on_big_stack(|| {
        let program = front_end("kaam f(n) firta f(n + 1) + 1 sakiyo\nbol mug f(0)").unwrap();
        for use_vm in [false, true] {
            let e = execute(&program, use_vm, &mut Vec::new()).unwrap_err();
            assert_eq!(e.to_string(), "Runtime error at line 1: too many nested calls");
        }
    });
}

#[test]
fn compile_errors() {
    for (source, message) in [
        ("bol mug 1\nbol mug nope", "Name error at line 2: undefined variable 'nope'"),
        ("oi mug a = 1\nyedi a babaal 1 bhane oi mug b = 2 sakiyo\nbol mug b", "Name error at line 3: undefined variable 'b'"),
        ("nope(1)", "Name error at line 1: undefined function 'nope'"),
        ("oi mug a = \"x\"\nmug jod a, a lai c", "Type error at line 2: expected a number but found a string"),
        ("oi mug a = 1\noi mug a = \"x\"", "Type error at line 2: 'a' is a number, cannot store a string in it"),
        ("oi mug a = 1\nyedi a babaal 1 bhane\nbol mug a", "Parse error at line 3: Expected 'sakiyo' to close 'yedi'"),
        ("kaam f(n)\nyedi n sano 1 bhane firta 1 sakiyo\nsakiyo\nf(1)", "Type error at line 1: 'f' must 'firta' a value on every path"),
        ("kaam f(n) firta n sakiyo\nf(1, 2)", "Type error at line 2: 'f' takes 1 value(s), got 2"),
        ("bol mug \"a", "Lexical error at line 1: Unterminated string"),
        ("bol mug 1\n\nbol mug 5 @", "Lexical error at line 3: Invalid character found: '@'"),
        ("sakiyo", "Parse error at line 1: 'sakiyo' without a matching block"),
    ] {
        assert_eq!(rejected(source), message);
    }
    assert!(rejected(&format!("bol mug {}1", "(".repeat(100_000))).contains("nested too deeply"));
    assert!(rejected(&format!("bol mug 1{}", "+1".repeat(100_000))).contains("too long"));
}

#[test]
fn bundled_programs_check() {
    for source in [include_str!("../example.nbh"), include_str!("../myapp/main.nbh")] {
        on_big_stack(|| front_end(source).map(|_| ()).unwrap());
    }
}

#[test]
fn decimals() {
    assert_eq!(
        run("bol mug 0.1 + 0.2\nbol mug 1.5 * 2\nbol mug 7 / 2.0\nbol mug 7.5 % 2\nbol mug -0.0\nbol mug 1.0 / 0\nbol mug bargamul(2)\n\
             bol mug anka(-2.9)\nbol mug dashamlab(\"1e3\")\nbol mug \"x\" + 2.50\nbol mug 100000000000000000000000.0\nbol mug 0.0000001234"),
        "0.30000000000000004\n3\n3.5\n1.5\n-0\ninf\n1.4142135623730951\n-2\n1000\nx2.5\n100000000000000000000000\n0.0000001234\n"
    );
    // A variable that ever holds a decimal is one from the start.
    assert_eq!(run("oi mug s = 0\noi mug a = suchi(2)\ndoharyau i 0 dekhi 1 samma bhane\noi mug a[i] = i + 0.5\noi mug s = s + a[i]\nsakiyo\nbol mug s"), "2\n");
    assert_eq!(run("oi mug d = 2.5\nyedi d babaal \"2.5\" ra d >= 2.5 ra d < 3 bhane bol mug \"ok\" sakiyo"), "ok\n");
    for code in ["anka(9300000000000000000.0)", "anka(0.0 / 0.0)"] {
        assert_eq!(run(&format!("bol mug {code}")), "Runtime error at line 1: decimal is too large for a number\n");
    }
    for text in ["nan", "inf", "", ".", "1e", "1.2.3", "0x10", "--1"] {
        assert_eq!(run(&format!("bol mug dashamlab(\"{text}\")")), "Runtime error at line 1: text is not a number\n", "{text}");
    }
}

#[test]
fn logic_short_circuits() {
    let show = "kaam t(x) bol mug x firta x sakiyo\n";
    assert_eq!(run(&format!("{show}yedi t(1) babaal 2 ra t(3) babaal 3 wa t(4) babaal 4 wa t(5) babaal 5 bhane bol mug \"yes\" sakiyo")), "1\n4\nyes\n");
}

#[test]
fn count_loops_break_continue() {
    assert_eq!(
        run("doharyau i 1 dekhi 10 samma bhane\nyedi i % 2 babaal 0 bhane arko sakiyo\nyedi i > 7 bhane rok sakiyo\nbol mug i\nsakiyo\ndoharyau i 3 dekhi 1 samma bhane bol mug i sakiyo"),
        "1\n3\n5\n7\n"
    );
    assert_eq!(run("oi mug i = 0\njaba samma i < 5 bhane\noi mug i = i + 1\nyedi i babaal 2 bhane arko sakiyo\nyedi i babaal 4 bhane rok sakiyo\nbol mug i\nsakiyo"), "1\n3\n");
    // The last value may be the largest number, and the body may change the variable.
    assert_eq!(run("oi mug m = 9223372036854775807\ndoharyau i m - 1 dekhi m samma bhane\nbol mug i\noi mug i = 0\nsakiyo"), "9223372036854775806\n9223372036854775807\n");
}

#[test]
fn text_tools() {
    assert_eq!(run("oi mug s = \"नेपाल x\"\nbol mug lambai(s)\nbol mug tukra(s, 0, 2) + \"|\" + tukra(s, 6, 1) + \"|\" + tukra(s, 7, 0) + \"|\""), "7\nने|x||\n");
    for args in ["-1, 1", "0, -1", "3, 1", "0, 4", "1, 9223372036854775807"] {
        assert_eq!(run(&format!("bol mug tukra(\"abc\", {args})")), "Runtime error at line 1: index out of bounds\n");
    }
    assert_eq!(run("oi mug n = suchi(3, \"-\")\noi mug n[1] = \"b\"\nbol mug n[0] + n[1] + n[2]"), "-b-\n");
}

/// Loops that run unchecked first must still report the exact error.
#[test]
fn fast_loops_keep_exact_errors() {
    let setup = "oi mug a = suchi(10, 3)\noi mug s = 1\noi mug big = 9223372036854775807\n";
    for (code, expected) in [
        ("doharyau i 0 dekhi 9 samma bhane oi mug s = s + a[i] sakiyo\nbol mug s", "31\n"),
        ("doharyau i 0 dekhi 9 samma bhane oi mug s = s + a[9 - i] * i sakiyo\nbol mug s", "136\n"),
        ("doharyau i 0 dekhi 10 samma bhane\noi mug s = s + a[i]\nsakiyo", "Runtime error at line 5: index out of bounds\n"),
        ("doharyau i 0 dekhi 9 samma bhane\noi mug s = s + a[i - 1]\nsakiyo", "Runtime error at line 5: index out of bounds\n"),
        ("doharyau i 0 dekhi 99 samma bhane\noi mug s =\ns * 3\nsakiyo", "Runtime error at line 6: arithmetic overflow\n"),
        ("doharyau i 0 dekhi 9 samma bhane\noi mug s = a[i + big]\nsakiyo", "Runtime error at line 5: index out of bounds\n"),
        ("doharyau i 0 dekhi 9 samma bhane\noi mug s = a[i * big]\nsakiyo", "Runtime error at line 5: index out of bounds\n"),
        ("doharyau i 0 dekhi 20 samma bhane\nyedi i < 10 bhane oi mug a[i] = i sakiyo\nsakiyo\nbol mug a[9]", "9\n"),
        ("doharyau i 5 dekhi 12 samma bhane\noi mug a[i] = 7\nsakiyo", "Runtime error at line 5: index out of bounds\n"),
        // Overflow appears only after a value was already replaced.
        ("oi mug t = 0\ndoharyau i 0 dekhi 9 samma bhane\noi mug t = t + 1\nyedi i babaal 9 bhane oi mug s = big + t sakiyo\nsakiyo", "Runtime error at line 7: arithmetic overflow\n"),
    ] {
        assert_eq!(run(&format!("{setup}{code}")), expected, "{code}");
    }
}
