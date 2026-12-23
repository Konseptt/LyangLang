fn main() {
    let n = read();
    let mut total = 0i64;
    for py in 0..n {
        for px in 0..n {
            let (cx, cy) = (3.0 * px as f64 / n as f64 - 2.0, 2.0 * py as f64 / n as f64 - 1.0);
            let (mut x, mut y, mut step) = (0.0f64, 0.0f64, 0i64);
            while step < 200 && x * x + y * y <= 4.0 {
                let t = x * x - y * y + cx;
                y = 2.0 * x * y + cy;
                x = t;
                step += 1;
            }
            total += step;
        }
    }
    println!("> {}", total);
}
fn read() -> i64 { let mut s = String::new(); std::io::stdin().read_line(&mut s).unwrap(); s.trim().parse().unwrap() }
