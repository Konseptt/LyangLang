#!/usr/bin/env python3
"""Compare LyangLang native builds with rustc -O3, same algorithms.

usage: bench/run.py path/to/lyangpiler [runs]
"""
import pathlib, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).parent
SIZES = {"fib": 42, "primes": 20_000_000, "matmul": 700, "decmul": 1000, "mandel": 1000, "collatz": 3_000_000}
lyangpiler, runs = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10


def timed(cmd, text=""):
    start = time.perf_counter()
    out = subprocess.run(cmd, input=text, capture_output=True, text=True, check=True).stdout
    return time.perf_counter() - start, out


with tempfile.TemporaryDirectory() as tmp:
    print(f"best of {runs}, milliseconds\n")
    print("| program | LyangLang | Rust, checked | Rust, unchecked | build: LyangLang | build: Rust |")
    print("|---|---|---|---|---|---|")
    for name, size in SIZES.items():
        rust = ["rustc", "-Copt-level=3", "-Ccodegen-units=1", str(HERE / f"{name}.rs")]
        builds = [
            [lyangpiler, "build", str(HERE / f"{name}.nbh"), "-o", f"{tmp}/l"],
            rust + ["-Coverflow-checks=on", "-o", f"{tmp}/c"],
            rust + ["-o", f"{tmp}/u"],
        ]
        build = [min(timed(b)[0] for _ in range(3)) for b in builds]
        best, outputs = [9e9] * 3, set()
        for _ in range(runs):  # interleaved, so drift hits all three alike
            for i, exe in enumerate("lcu"):
                seconds, out = timed([f"{tmp}/{exe}"], f"{size}\n")
                best[i] = min(best[i], seconds)
                outputs.add(out)
        assert len(outputs) == 1, f"{name}: results differ {outputs}"
        cells = [*best, build[0], build[1]]
        print(f"| {name}({size}) | " + " | ".join(f"{s * 1000:.0f}" for s in cells) + " |")
