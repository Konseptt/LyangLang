fn main() {
    let n = read() as usize;
    let (mut a, mut b, mut c) = (vec![0i64; n * n], vec![0i64; n * n], vec![0i64; n * n]);
    for i in 0..n * n { a[i] = i as i64 % 7; b[i] = i as i64 % 5; }
    for i in 0..n {
        for j in 0..n {
            let mut sum = 0;
            for k in 0..n { sum += a[i * n + k] * b[k * n + j]; }
            c[i * n + j] = sum;
        }
    }
    println!("> {}", c[n * n - 1]);
}
fn read() -> i64 { let mut s = String::new(); std::io::stdin().read_line(&mut s).unwrap(); s.trim().parse().unwrap() }
