use std::rc::Rc;

/// Static type of a variable or expression. Inferred, never written in source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ty {
    Num,
    /// 64-bit floating point.
    Dec,
    Str,
    // Arrays, by element type
    Nums,
    Decs,
    Strs,
}

impl Ty {
    pub fn array_of(self) -> Ty {
        match self {
            Ty::Dec => Ty::Decs,
            Ty::Str => Ty::Strs,
            _ => Ty::Nums,
        }
    }

    /// Element type, or `None` when this is not an array.
    pub fn element(self) -> Option<Ty> {
        match self {
            Ty::Nums => Some(Ty::Num),
            Ty::Decs => Some(Ty::Dec),
            Ty::Strs => Some(Ty::Str),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    /// Source `+`; the checker rewrites it to `Add` or `Concat`.
    Plus,
    Add,
    Concat,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

/// Variables are slot numbers local to their function; the trailing `usize` is a source line.
#[derive(Debug)]
pub enum Expr {
    Num(i64),
    Dec(f64),
    Str(Rc<str>),
    Var(usize, usize),
    Bin(BinOp, Box<Expr>, Box<Expr>, usize),
    Call(usize, Vec<Expr>, usize),
    Index(Box<Expr>, Box<Expr>, usize),
    /// Short-circuit logic, only inside conditions.
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// Size and initial value.
    NewArray(Box<Expr>, Box<Expr>, usize),
    Len(Box<Expr>, usize),
    /// Text, first character, count.
    Slice(Box<Expr>, Box<Expr>, Box<Expr>, usize),
    /// Conversions; the checker also inserts `ToStr` and `ToDec`.
    ToNum(Box<Expr>, usize),
    ToDec(Box<Expr>, usize),
    ToStr(Box<Expr>),
    Sqrt(Box<Expr>, usize),
    Input,
}

#[derive(Debug)]
pub enum Statement {
    Let(usize, Expr, usize),
    SetIndex(usize, Expr, Expr, usize),
    Print(Expr, usize),
    /// `yedi` / `aile feri` arms in order, then the optional `natra` block.
    If(Vec<(Expr, Vec<Statement>)>, Option<Vec<Statement>>),
    While(Expr, Vec<Statement>),
    /// Variable, first value, last value (included).
    For(usize, Expr, Expr, Vec<Statement>, usize),
    Break,
    Continue,
    Return(Expr, usize),
    Do(Expr),
}

#[derive(Debug)]
pub struct Func {
    pub name: String,
    pub line: usize,
    pub defined: bool,
    pub params: usize,
    pub slots: Vec<String>,
    pub body: Vec<Statement>,
    /// Filled in by the checker.
    pub types: Vec<Ty>,
    pub ret: Ty,
}

/// `funcs[0]` is the top-level program.
#[derive(Debug)]
pub struct Program {
    pub funcs: Vec<Func>,
}
