fn main() {
    let n = read();
    let mut out = vec![0i64; (n + 1) as usize];
    let mut count = 0i64;
    for i in 2..=n {
        if out[i as usize] == 0 {
            count += 1;
            let mut j = i * i;
            while j <= n { out[j as usize] = 1; j += i; }
        }
    }
    println!("> {}", count);
}
fn read() -> i64 { let mut s = String::new(); std::io::stdin().read_line(&mut s).unwrap(); s.trim().parse().unwrap() }
