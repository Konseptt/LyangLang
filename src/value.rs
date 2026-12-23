//! Runtime values and the operations on them, shared by the interpreter and
//! the VM so the two cannot disagree.
use crate::ast::BinOp;
use crate::error::NepalError;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

/// Calls deeper than this stop with an error instead of exhausting the stack.
pub const MAX_CALLS: usize = 10_000;
/// Largest array; also in runtime.c.
const MAX_ITEMS: i64 = 1 << 40;

type Res<T> = Result<T, NepalError>;

#[derive(Debug, Clone)]
pub enum Value {
    Num(i64),
    Dec(f64),
    Str(Rc<str>),
    Arr(Rc<RefCell<Vec<Value>>>),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Value::Num(n) => write!(f, "{}", n),
            Value::Dec(d) => write!(f, "{}", d),
            Value::Str(s) => f.write_str(s),
            Value::Arr(_) => unreachable!("checker rejects printing arrays"),
        }
    }
}

pub fn runtime<T>(line: usize, message: &str) -> Res<T> {
    Err(NepalError::at("Runtime", line, message))
}

impl Value {
    // The checker has already proved the types these accessors rely on.
    pub fn num(&self) -> i64 {
        match self {
            Value::Num(n) => *n,
            _ => unreachable!("checker guarantees a number"),
        }
    }

    fn dec(&self) -> f64 {
        match self {
            Value::Dec(d) => *d,
            _ => unreachable!("checker guarantees a decimal"),
        }
    }

    fn str(&self) -> &str {
        match self {
            Value::Str(s) => s,
            _ => unreachable!("checker guarantees a string"),
        }
    }

    fn arr(&self) -> &RefCell<Vec<Value>> {
        match self {
            Value::Arr(a) => a,
            _ => unreachable!("checker guarantees an array"),
        }
    }

    pub fn into_str(self) -> Value {
        Value::Str(self.to_string().into())
    }

    /// Items in an array or characters in a text.
    pub fn len(&self) -> Value {
        Value::Num(match self {
            Value::Str(s) => s.chars().count(),
            _ => self.arr().borrow().len(),
        } as i64)
    }

    pub fn index(&self, index: &Value, line: usize) -> Res<Value> {
        let index = usize::try_from(index.num()).unwrap_or(usize::MAX);
        match self.arr().borrow().get(index) {
            Some(item) => Ok(item.clone()),
            None => runtime(line, "index out of bounds"),
        }
    }

    pub fn set_index(&self, index: &Value, value: Value, line: usize) -> Res<()> {
        let index = usize::try_from(index.num()).unwrap_or(usize::MAX);
        match self.arr().borrow_mut().get_mut(index) {
            Some(item) => *item = value,
            None => return runtime(line, "index out of bounds"),
        }
        Ok(())
    }

    pub fn slice(&self, from: &Value, count: &Value, line: usize) -> Res<Value> {
        let (from, count) = (from.num(), count.num());
        let total = self.len().num();
        if from < 0 || count < 0 || from > total || count > total - from {
            return runtime(line, "index out of bounds");
        }
        let part: String = self.str().chars().skip(from as usize).take(count as usize).collect();
        Ok(Value::Str(part.into()))
    }

    pub fn new_array(size: &Value, fill: Value, line: usize) -> Res<Value> {
        let mut items = Vec::new();
        match size.num() {
            n @ 0..=MAX_ITEMS if items.try_reserve_exact(n as usize).is_ok() => items.resize(n as usize, fill),
            _ => return runtime(line, "invalid suchi size"),
        }
        Ok(Value::Arr(Rc::new(RefCell::new(items))))
    }

    pub fn to_num(&self, line: usize) -> Res<Value> {
        match self {
            Value::Str(s) => match s.trim_ascii().parse() {
                Ok(n) => Ok(Value::Num(n)),
                Err(_) => runtime(line, "text is not a number"),
            },
            // 2^63 is exact as a decimal; i64::MAX is not.
            Value::Dec(d) if *d >= -(2f64.powi(63)) && *d < 2f64.powi(63) => Ok(Value::Num(*d as i64)),
            Value::Dec(_) => runtime(line, "decimal is too large for a number"),
            _ => Ok(self.clone()),
        }
    }

    pub fn to_dec(&self, line: usize) -> Res<Value> {
        Ok(Value::Dec(match self {
            Value::Num(n) => *n as f64,
            Value::Str(s) => {
                let s = s.trim_ascii();
                // Plain digits only, so words like "nan" are not numbers.
                let plain = s.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
                match s.parse() {
                    Ok(d) if plain => d,
                    _ => return runtime(line, "text is not a number"),
                }
            }
            _ => self.dec(),
        }))
    }

    pub fn sqrt(&self) -> Value {
        Value::Dec(self.dec().sqrt())
    }

    /// Prompt and read one line; end of input reads as an empty string.
    pub fn input(out: &mut dyn Write) -> Res<Value> {
        out.write_all(b"> ")?;
        out.flush()?;
        Ok(Value::Str(read_line()?.trim_ascii().into()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_line() -> std::io::Result<String> {
    let mut text = String::new();
    std::io::stdin().read_line(&mut text)?;
    Ok(text)
}

// The browser playground supplies the input here before running.
#[cfg(target_arch = "wasm32")]
thread_local!(pub static INPUT: RefCell<std::collections::VecDeque<String>> = RefCell::default());

#[cfg(target_arch = "wasm32")]
fn read_line() -> std::io::Result<String> {
    Ok(INPUT.with(|lines| lines.borrow_mut().pop_front()).unwrap_or_default())
}

fn compare<T: PartialOrd>(op: BinOp, a: T, b: T) -> Value {
    Value::Num(match op {
        BinOp::Eq => a == b,
        BinOp::Ne => a != b,
        BinOp::Lt => a < b,
        BinOp::Gt => a > b,
        BinOp::Le => a <= b,
        BinOp::Ge => a >= b,
        _ => unreachable!("resolved by the checker"),
    } as i64)
}

pub fn binary(op: BinOp, a: &Value, b: &Value, line: usize) -> Res<Value> {
    let (a, b) = match (a, b) {
        (Value::Str(a), Value::Str(b)) if op == BinOp::Concat => {
            return Ok(Value::Str([&**a, &**b].concat().into()));
        }
        (Value::Str(a), Value::Str(b)) => return Ok(compare(op, a.eq_ignore_ascii_case(b), true)),
        (Value::Dec(a), Value::Dec(b)) => {
            return Ok(match op {
                BinOp::Add => Value::Dec(a + b),
                BinOp::Sub => Value::Dec(a - b),
                BinOp::Mul => Value::Dec(a * b),
                BinOp::Div => Value::Dec(a / b),
                BinOp::Rem => Value::Dec(a % b),
                _ => compare(op, a, b),
            });
        }
        _ => (a.num(), b.num()),
    };
    let result = match op {
        BinOp::Add => a.checked_add(b),
        BinOp::Sub => a.checked_sub(b),
        BinOp::Mul => a.checked_mul(b),
        BinOp::Div | BinOp::Rem if b == 0 => return runtime(line, "Division by zero"),
        BinOp::Div => a.checked_div(b),
        BinOp::Rem => a.checked_rem(b),
        _ => return Ok(compare(op, a, b)),
    };
    match result {
        Some(n) => Ok(Value::Num(n)),
        None => runtime(line, "arithmetic overflow"),
    }
}
