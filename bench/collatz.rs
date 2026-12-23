fn main() {
    let n = read();
    let (mut steps, mut i) = (0i64, 1i64);
    while i < n {
        let mut x = i;
        while x != 1 {
            if x % 2 == 0 { x = x / 2 } else { x = 3 * x + 1 }
            steps += 1;
        }
        i += 1;
    }
    println!("> {}", steps);
}
fn read() -> i64 { let mut s = String::new(); std::io::stdin().read_line(&mut s).unwrap(); s.trim().parse().unwrap() }
