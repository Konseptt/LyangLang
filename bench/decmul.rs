fn main() {
    let n = read() as usize;
    let (a, b, mut c) = (vec![0.5f64; n * n], vec![0.25f64; n * n], vec![0f64; n * n]);
    for i in 0..n {
        for k in 0..n {
            let x = a[i * n + k];
            for j in 0..n { c[i * n + j] += x * b[k * n + j]; }
        }
    }
    println!("> {}", c[n * n - 1]);
}
fn read() -> i64 { let mut s = String::new(); std::io::stdin().read_line(&mut s).unwrap(); s.trim().parse().unwrap() }
