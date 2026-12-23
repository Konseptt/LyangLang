//! Infers the type of every variable, rejects programs that could go wrong at
//! run time for type reasons, and makes implicit conversions explicit so all
//! backends share one meaning.
use crate::ast::{BinOp, Expr, Func, Program, Statement, Ty};
use crate::error::NepalError;

type Res<T> = Result<T, NepalError>;

fn type_err<T>(line: usize, message: impl Into<String>) -> Res<T> {
    Err(NepalError::at("Type", line, message))
}

fn describe(ty: Ty) -> &'static str {
    match ty {
        Ty::Num => "number",
        Ty::Dec => "decimal",
        Ty::Str => "string",
        Ty::Nums => "suchi of numbers",
        Ty::Decs => "suchi of decimals",
        Ty::Strs => "suchi of strings",
    }
}

pub fn check(program: &mut Program) -> Res<()> {
    let mut infer = Infer {
        types: program.funcs.iter().map(|f| vec![None; f.slots.len()]).collect(),
        rets: vec![None; program.funcs.len()],
        changed: true,
        guess: 0,
    };
    // A type only goes unknown -> known -> decimal, so each round ends.
    // Round 0 uses facts only. Later rounds serve functions nobody calls, from
    // the strongest hint to the weakest: `p[0]` makes p an array, `lambai(p)`
    // makes it text, and whatever is left is a number.
    for guess in 0..=3 {
        infer.guess = guess;
        if guess == 3 {
            infer.types.iter_mut().flatten().for_each(|t| *t = t.or(Some(Ty::Num)));
        }
        infer.changed = true;
        while infer.changed {
            infer.changed = false;
            for (i, f) in program.funcs.iter().enumerate() {
                infer.block(&f.body, i);
            }
        }
    }
    let signatures: Vec<Signature> = program
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| Signature {
            name: f.name.clone(),
            params: infer.types[i][..f.params].iter().map(|t| t.unwrap_or(Ty::Num)).collect(),
            ret: infer.rets[i].unwrap_or(Ty::Num),
        })
        .collect();
    for (i, f) in program.funcs.iter_mut().enumerate() {
        f.types = infer.types[i].iter().map(|t| t.unwrap_or(Ty::Num)).collect();
        f.ret = signatures[i].ret;
        check_func(f, &signatures)?;
    }
    Ok(())
}

struct Infer {
    types: Vec<Vec<Option<Ty>>>,
    rets: Vec<Option<Ty>>,
    changed: bool,
    guess: u8,
}

/// Combine what is known about a variable with a new use. Numbers widen to
/// decimals; any other conflict is left for the checker to report.
fn join(old: Option<Ty>, new: Option<Ty>) -> Option<Ty> {
    match (old, new) {
        (None, new) => new,
        (Some(Ty::Num), Some(Ty::Dec)) => new,
        (Some(Ty::Nums), Some(Ty::Decs)) => new,
        _ => old,
    }
}

impl Infer {
    fn set(&mut self, func: usize, slot: usize, ty: Option<Ty>) {
        let joined = join(self.types[func][slot], ty);
        self.changed |= joined != self.types[func][slot];
        self.types[func][slot] = joined;
    }

    fn block(&mut self, body: &[Statement], f: usize) {
        for statement in body {
            match statement {
                Statement::Let(slot, e, _) => {
                    let ty = self.expect(e, self.types[f][*slot], f);
                    self.set(f, *slot, ty);
                }
                Statement::SetIndex(slot, i, v, _) => {
                    self.expr(i, f);
                    let element = self.types[f][*slot].and_then(Ty::element);
                    let ty = self.expect(v, element, f);
                    self.set(f, *slot, ty.map(Ty::array_of));
                }
                Statement::Print(e, _) | Statement::Do(e) => {
                    self.expr(e, f);
                }
                Statement::If(arms, otherwise) => {
                    for (c, b) in arms {
                        self.expr(c, f);
                        self.block(b, f);
                    }
                    self.block(otherwise.as_deref().unwrap_or(&[]), f);
                }
                Statement::While(c, b) => {
                    self.expr(c, f);
                    self.block(b, f);
                }
                Statement::For(slot, from, to, b, _) => {
                    self.expect(from, Some(Ty::Num), f);
                    self.expect(to, Some(Ty::Num), f);
                    self.set(f, *slot, Some(Ty::Num));
                    self.block(b, f);
                }
                Statement::Break | Statement::Continue => {}
                Statement::Return(e, _) => {
                    let ty = self.expect(e, self.rets[f], f);
                    let joined = join(self.rets[f], ty);
                    self.changed |= joined != self.rets[f];
                    self.rets[f] = joined;
                }
            }
        }
    }

    /// Type of `e` where `want` is needed. A variable of unknown type takes on
    /// `want`, so functions that are never called still get the right types.
    fn expect(&mut self, e: &Expr, want: Option<Ty>, f: usize) -> Option<Ty> {
        match e {
            Expr::Var(slot, _) if self.types[f][*slot].is_none() => self.set(f, *slot, want),
            // Text from `x + number` means `x` is text. With both sides
            // unknown nothing is forced, so that has to wait for a guess.
            Expr::Bin(BinOp::Plus, a, b, _) if want == Some(Ty::Str) => {
                let known = |ty| matches!(ty, Some(Ty::Num | Ty::Dec));
                let (ta, tb) = (self.expr(a, f), self.expr(b, f));
                if known(tb) || (self.guess > 0 && ta.is_none() && tb.is_none()) {
                    self.expect(a, want, f);
                } else if known(ta) {
                    self.expect(b, want, f);
                }
            }
            _ => {}
        }
        self.expr(e, f)
    }

    /// Like `expect`, but `want` is only a hint that counts from round `from`.
    fn hint(&mut self, e: &Expr, want: Ty, from: u8, f: usize) -> Option<Ty> {
        self.expect(e, (self.guess >= from).then_some(want), f)
    }

    fn expr(&mut self, e: &Expr, f: usize) -> Option<Ty> {
        match e {
            Expr::Str(_) | Expr::Input | Expr::ToStr(_) => Some(Ty::Str),
            Expr::Num(_) => Some(Ty::Num),
            Expr::Dec(_) => Some(Ty::Dec),
            Expr::Var(slot, _) => self.types[f][*slot],
            Expr::Bin(op, a, b, _) => {
                let (a, b) = (self.expr(a, f), self.expr(b, f));
                match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => Some(Ty::Num),
                    BinOp::Plus if a == Some(Ty::Str) || b == Some(Ty::Str) => Some(Ty::Str),
                    BinOp::Plus if a.is_none() || b.is_none() => None,
                    _ if a == Some(Ty::Dec) || b == Some(Ty::Dec) => Some(Ty::Dec),
                    _ => Some(Ty::Num),
                }
            }
            Expr::And(a, b) | Expr::Or(a, b) => {
                self.expr(a, f);
                self.expr(b, f);
                Some(Ty::Num)
            }
            Expr::Call(callee, args, _) => {
                for (i, arg) in args.iter().enumerate() {
                    let ty = self.expect(arg, self.types[*callee].get(i).copied().flatten(), f);
                    if i < self.types[*callee].len() {
                        self.set(*callee, i, ty);
                    }
                }
                self.rets[*callee]
            }
            Expr::Index(a, i, _) => {
                self.expr(i, f);
                self.hint(a, Ty::Nums, 1, f).and_then(Ty::element)
            }
            Expr::Len(a, _) => {
                self.hint(a, Ty::Str, 2, f);
                Some(Ty::Num)
            }
            Expr::NewArray(n, fill, _) => {
                self.expr(n, f);
                self.expr(fill, f).map(Ty::array_of)
            }
            Expr::Slice(s, i, n, _) => {
                self.expect(s, Some(Ty::Str), f);
                self.expr(i, f);
                self.expr(n, f);
                Some(Ty::Str)
            }
            Expr::ToNum(e, _) => {
                self.hint(e, Ty::Str, 2, f);
                Some(Ty::Num)
            }
            Expr::ToDec(e, _) | Expr::Sqrt(e, _) => {
                self.expr(e, f);
                Some(Ty::Dec)
            }
        }
    }
}

struct Signature {
    name: String,
    params: Vec<Ty>,
    ret: Ty,
}

struct Check<'a> {
    signatures: &'a [Signature],
    slots: &'a [String],
    types: &'a [Ty],
    ret: Ty,
    /// Which slots hold a value on every path to the current point.
    ready: Vec<bool>,
    returns: bool,
}

fn check_func(f: &mut Func, signatures: &[Signature]) -> Res<()> {
    let mut check = Check {
        signatures,
        slots: &f.slots,
        types: &f.types,
        ret: f.ret,
        ready: (0..f.slots.len()).map(|i| i < f.params).collect(),
        returns: false,
    };
    let ended = check.block(&mut f.body)?;
    if check.returns && !ended {
        return type_err(f.line, format!("'{}' must 'firta' a value on every path", f.name));
    }
    Ok(())
}

/// Replace `e` with `wrap(e)`.
fn wrap(e: &mut Expr, wrap: impl FnOnce(Box<Expr>) -> Expr) {
    let inner = std::mem::replace(e, Expr::Num(0));
    *e = wrap(Box::new(inner));
}

/// Convert `e` from `have` to `want` where that loses nothing.
fn convert(e: &mut Expr, have: Ty, want: Ty, line: usize) -> bool {
    match (have, want) {
        _ if have == want => true,
        (Ty::Num, Ty::Dec) => {
            wrap(e, |e| Expr::ToDec(e, line));
            true
        }
        // A new array may still pick its element type.
        (Ty::Nums, Ty::Decs) => match e {
            Expr::NewArray(_, fill, _) => convert(fill, Ty::Num, Ty::Dec, line),
            _ => false,
        },
        _ => false,
    }
}

impl Check<'_> {
    /// Returns true when control never reaches the end of the block.
    fn block(&mut self, body: &mut [Statement]) -> Res<bool> {
        let mut ended = false;
        for statement in body {
            ended |= self.statement(statement)?;
        }
        Ok(ended)
    }

    fn statement(&mut self, statement: &mut Statement) -> Res<bool> {
        match statement {
            Statement::Let(slot, e, line) => {
                let ty = self.expr(e)?;
                let want = self.types[*slot];
                if !convert(e, ty, want, *line) {
                    return type_err(
                        *line,
                        format!("'{}' is a {}, cannot store a {} in it", self.slots[*slot], describe(want), describe(ty)),
                    );
                }
                self.ready[*slot] = true;
            }
            Statement::SetIndex(slot, index, value, line) => {
                let ty = self.expr(&mut Expr::Var(*slot, *line))?;
                let Some(element) = ty.element() else {
                    return type_err(*line, format!("'{}' is a {}, not a suchi (array)", self.slots[*slot], describe(ty)));
                };
                self.want(index, Ty::Num, *line)?;
                self.want(value, element, *line)?;
            }
            Statement::Print(e, line) => {
                if self.expr(e)?.element().is_some() {
                    return type_err(*line, "cannot print a whole suchi (array)");
                }
            }
            Statement::Do(e) => {
                self.expr(e)?;
            }
            Statement::Return(e, line) => {
                self.returns = true;
                let ty = self.expr(e)?;
                if !convert(e, ty, self.ret, *line) {
                    return type_err(*line, format!("'firta' gives a {} here but a {} elsewhere", describe(ty), describe(self.ret)));
                }
                return Ok(true);
            }
            Statement::Break | Statement::Continue => return Ok(true),
            Statement::While(c, body) => {
                self.expr(c)?;
                let before = self.ready.clone();
                self.block(body)?;
                self.ready = before;
            }
            Statement::For(slot, from, to, body, line) => {
                self.want(from, Ty::Num, *line)?;
                self.want(to, Ty::Num, *line)?;
                if self.types[*slot] != Ty::Num {
                    return type_err(*line, format!("'{}' is a {}, but 'doharyau' counts with numbers", self.slots[*slot], describe(self.types[*slot])));
                }
                let before = self.ready.clone();
                self.ready[*slot] = true;
                self.block(body)?;
                self.ready = before;
            }
            Statement::If(arms, otherwise) => {
                let mut after: Option<Vec<bool>> = None;
                let mut merge = |ready: Vec<bool>, ended: bool| {
                    if !ended {
                        after = Some(match after.take() {
                            None => ready,
                            Some(old) => old.iter().zip(&ready).map(|(a, b)| *a && *b).collect(),
                        });
                    }
                };
                for (c, body) in arms {
                    self.expr(c)?;
                    let before = self.ready.clone();
                    let ended = self.block(body)?;
                    merge(std::mem::replace(&mut self.ready, before), ended);
                }
                let ended = match otherwise {
                    Some(body) => self.block(body)?,
                    None => false,
                };
                merge(self.ready.clone(), ended);
                match after {
                    Some(ready) => self.ready = ready,
                    None => return Ok(true),
                }
            }
        }
        Ok(false)
    }

    fn want(&mut self, e: &mut Expr, want: Ty, line: usize) -> Res<()> {
        let ty = self.expr(e)?;
        if convert(e, ty, want, line) {
            Ok(())
        } else {
            type_err(line, format!("expected a {} but found a {}", describe(want), describe(ty)))
        }
    }

    fn expr(&mut self, e: &mut Expr) -> Res<Ty> {
        Ok(match e {
            Expr::Num(_) => Ty::Num,
            Expr::Dec(_) => Ty::Dec,
            Expr::Str(_) | Expr::Input | Expr::ToStr(_) => Ty::Str,
            Expr::Var(slot, line) => {
                if !self.ready[*slot] {
                    return Err(NepalError::at("Name", *line, format!("undefined variable '{}'", self.slots[*slot])));
                }
                self.types[*slot]
            }
            Expr::Bin(op, a, b, line) => return self.binary(op, a, b, *line),
            Expr::And(a, b) | Expr::Or(a, b) => {
                self.expr(a)?;
                self.expr(b)?;
                Ty::Num
            }
            Expr::Call(callee, args, line) => {
                let signature = &self.signatures[*callee];
                if args.len() != signature.params.len() {
                    return type_err(*line, format!("'{}' takes {} value(s), got {}", signature.name, signature.params.len(), args.len()));
                }
                for (arg, ty) in args.iter_mut().zip(&signature.params) {
                    self.want(arg, *ty, *line)?;
                }
                signature.ret
            }
            Expr::Index(a, i, line) => {
                let ty = self.expr(a)?;
                self.want(i, Ty::Num, *line)?;
                match ty.element() {
                    Some(element) => element,
                    None => return type_err(*line, format!("expected a suchi (array) but found a {}", describe(ty))),
                }
            }
            Expr::Len(a, line) => {
                let ty = self.expr(a)?;
                if ty != Ty::Str && ty.element().is_none() {
                    return type_err(*line, format!("'lambai' needs a string or suchi (array), not a {}", describe(ty)));
                }
                Ty::Num
            }
            Expr::NewArray(n, fill, line) => {
                self.want(n, Ty::Num, *line)?;
                let ty = self.expr(fill)?;
                if ty.element().is_some() {
                    return type_err(*line, "a suchi (array) cannot hold another suchi");
                }
                ty.array_of()
            }
            Expr::Slice(s, i, n, line) => {
                self.want(s, Ty::Str, *line)?;
                self.want(i, Ty::Num, *line)?;
                self.want(n, Ty::Num, *line)?;
                Ty::Str
            }
            Expr::ToNum(inner, line) => {
                self.scalar(inner, *line)?;
                Ty::Num
            }
            Expr::ToDec(inner, line) => {
                self.scalar(inner, *line)?;
                Ty::Dec
            }
            Expr::Sqrt(e, line) => {
                self.want(e, Ty::Dec, *line)?;
                Ty::Dec
            }
        })
    }

    fn scalar(&mut self, e: &mut Expr, line: usize) -> Res<()> {
        match self.expr(e)?.element() {
            Some(_) => type_err(line, "cannot convert a whole suchi (array)"),
            None => Ok(()),
        }
    }

    fn binary(&mut self, op: &mut BinOp, a: &mut Expr, b: &mut Expr, line: usize) -> Res<Ty> {
        let (ta, tb) = (self.expr(a)?, self.expr(b)?);
        if ta.element().or(tb.element()).is_some() {
            return type_err(line, "a suchi (array) cannot be used here; use one item, like a[0]");
        }
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        if ta == Ty::Str || tb == Ty::Str {
            if *op == BinOp::Plus {
                *op = BinOp::Concat;
            } else if !equality {
                return type_err(line, "expected a number but found a string");
            } else if ta != tb {
                // A number compared with text: compare as numbers when the
                // text is a numeric literal (`x babaal "5"`), else as text.
                if literal_to_number(a, tb) || literal_to_number(b, ta) {
                    return Ok(Ty::Num);
                }
            }
            for (e, ty) in [(a, ta), (b, tb)] {
                if ty != Ty::Str {
                    wrap(e, Expr::ToStr);
                }
            }
            return Ok(if equality { Ty::Num } else { Ty::Str });
        }
        if *op == BinOp::Plus {
            *op = BinOp::Add;
        }
        let ty = if ta == tb { ta } else { Ty::Dec };
        convert(a, ta, ty, line);
        convert(b, tb, ty, line);
        Ok(match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => ty,
            _ => Ty::Num,
        })
    }
}

fn literal_to_number(e: &mut Expr, want: Ty) -> bool {
    let Expr::Str(s) = e else { return false };
    let number = match want {
        Ty::Num => s.trim().parse().ok().map(Expr::Num),
        _ => s.trim().parse().ok().filter(|d: &f64| d.is_finite()).map(Expr::Dec),
    };
    match number {
        Some(number) => *e = number,
        None => return false,
    }
    true
}
