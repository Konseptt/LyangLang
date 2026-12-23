use crate::ast::{BinOp, Expr, Func, Program, Statement, Ty};
use crate::error::NepalError;
use crate::token::Token;
use std::collections::HashMap;

type Res<T> = Result<T, NepalError>;

/// Limits that keep recursive passes (and the C compiler) away from stack overflow.
const MAX_NESTING: usize = 100;
const MAX_CHAIN: usize = 1000;

/// New words are contextual: they are only special where a plain identifier
/// could never appear, so older programs may still use them as variable names.
const BUILTINS: [&str; 6] = ["suchi", "lambai", "anka", "dashamlab", "tukra", "bargamul"];

pub struct Parser {
    tokens: Vec<Token>,
    lines: Vec<usize>,
    position: usize,
    depth: usize,
    funcs: Vec<Func>,
    func_index: HashMap<String, usize>,
    current_func: usize,
    slots: HashMap<String, usize>,
    /// How many loops surround the current position.
    loops: usize,
}

fn new_func(name: &str, line: usize) -> Func {
    Func {
        name: name.to_string(),
        line,
        defined: false,
        params: 0,
        slots: Vec::new(),
        body: Vec::new(),
        types: Vec::new(),
        ret: Ty::Num,
    }
}

impl Parser {
    /// `lines[i]` is the source line of `tokens[i]`.
    pub fn new(tokens: Vec<Token>, lines: Vec<usize>) -> Self {
        Parser {
            tokens,
            lines,
            position: 0,
            depth: 0,
            funcs: vec![new_func("", 1)],
            func_index: HashMap::new(),
            current_func: 0,
            slots: HashMap::new(),
            loops: 0,
        }
    }

    pub fn parse(mut self) -> Res<Program> {
        let body = self.parse_block(false)?;
        if self.position < self.tokens.len() {
            return self.err("'sakiyo' without a matching block");
        }
        self.funcs[0].body = body;
        self.funcs[0].defined = true;
        if let Some(f) = self.funcs.iter().find(|f| !f.defined) {
            return Err(NepalError::at("Name", f.line, format!("undefined function '{}'", f.name)));
        }
        Ok(Program { funcs: self.funcs })
    }

    fn line(&self) -> usize {
        self.lines.get(self.position).or(self.lines.last()).copied().unwrap_or(1)
    }

    fn err<T>(&self, message: impl Into<String>) -> Res<T> {
        Err(NepalError::at("Parse", self.line(), message))
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn eat(&mut self, token: &Token) -> bool {
        let hit = self.peek() == Some(token);
        self.position += hit as usize;
        hit
    }

    fn expect(&mut self, token: &Token, message: &str) -> Res<()> {
        if self.eat(token) { Ok(()) } else { self.err(message) }
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Some(Token::Identifier(s)) if s == word)
    }

    fn expect_word(&mut self, word: &str, message: &str) -> Res<()> {
        if !self.at_word(word) {
            return self.err(message);
        }
        self.position += 1;
        Ok(())
    }

    fn parse_loop_body(&mut self, message: &str) -> Res<Vec<Statement>> {
        self.loops += 1;
        let body = self.parse_block(false)?;
        self.loops -= 1;
        self.expect(&Token::Sakiyo, message)?;
        Ok(body)
    }

    fn next_is(&self, token: &Token) -> bool {
        self.tokens.get(self.position + 1) == Some(token)
    }

    fn name(&mut self, message: &str) -> Res<String> {
        match self.peek() {
            Some(Token::Identifier(s)) => {
                let s = s.clone();
                self.position += 1;
                Ok(s)
            }
            _ => self.err(message),
        }
    }

    fn slot(&mut self, name: String) -> usize {
        if let Some(&i) = self.slots.get(&name) {
            return i;
        }
        let slots = &mut self.funcs[self.current_func].slots;
        slots.push(name.clone());
        self.slots.insert(name, slots.len() - 1);
        slots.len() - 1
    }

    fn func(&mut self, name: &str) -> usize {
        if let Some(&i) = self.func_index.get(name) {
            return i;
        }
        self.funcs.push(new_func(name, self.line()));
        self.func_index.insert(name.to_string(), self.funcs.len() - 1);
        self.funcs.len() - 1
    }

    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        if self.depth == MAX_NESTING {
            return self.err("code is nested too deeply");
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }

    /// Parse statements up to `sakiyo`, end of input or, inside an if arm
    /// (`in_if`), the next arm. The terminator is left for the caller.
    fn parse_block(&mut self, in_if: bool) -> Res<Vec<Statement>> {
        let mut statements = Vec::new();
        while let Some(token) = self.peek() {
            if *token == Token::Sakiyo {
                break;
            }
            let arm = *token == Token::Aile || self.at_word("natra");
            if arm && in_if {
                break;
            }
            if arm {
                // `sakiyo` before `aile feri` is also accepted: outside an if
                // arm it can only continue the if statement just before it.
                match statements.last_mut() {
                    Some(Statement::If(arms, otherwise @ None)) => self.parse_arms(arms, otherwise)?,
                    _ => return self.err("'aile feri' or 'natra' without a matching 'yedi'"),
                }
                continue;
            }
            let statement = self.nested(Self::parse_statement)?;
            statements.extend(statement);
        }
        Ok(statements)
    }

    /// `None` for a function definition, which leaves no statement behind.
    fn parse_statement(&mut self) -> Res<Option<Statement>> {
        let line = self.line();
        let token = self.tokens[self.position].clone();
        let statement = match token {
            Token::OiMug => {
                self.position += 1;
                self.parse_declaration(line)?
            }
            Token::BolMug => {
                self.position += 1;
                Statement::Print(self.parse_expr()?, line)
            }
            Token::Mug => {
                self.position += 1;
                let value = self.parse_named_arithmetic()?;
                self.expect(&Token::Lai, "Expected comma or 'lai'")?;
                let target = self.name("Expected target identifier after 'lai'")?;
                Statement::Let(self.slot(target), value, line)
            }
            Token::Yedi => {
                self.position += 1;
                let mut arms = vec![self.parse_arm()?];
                let mut otherwise = None;
                if !self.eat(&Token::Sakiyo) {
                    self.parse_arms(&mut arms, &mut otherwise)?;
                }
                Statement::If(arms, otherwise)
            }
            Token::Identifier(word) => match word.as_str() {
                "jaba" => {
                    self.position += 1;
                    self.expect_word("samma", "Expected 'samma' after 'jaba'")?;
                    let condition = self.parse_condition()?;
                    let body = self.parse_loop_body("Expected 'sakiyo' to close 'jaba samma'")?;
                    Statement::While(condition, body)
                }
                "doharyau" => {
                    self.position += 1;
                    let name = self.name("Expected variable name after 'doharyau'")?;
                    let from = self.parse_expr()?;
                    self.expect_word("dekhi", "Expected 'dekhi' after the first value")?;
                    let to = self.parse_expr()?;
                    self.expect_word("samma", "Expected 'samma' after the last value")?;
                    self.expect(&Token::Bhane, "Expected 'bhane' after 'samma'")?;
                    let slot = self.slot(name);
                    let body = self.parse_loop_body("Expected 'sakiyo' to close 'doharyau'")?;
                    Statement::For(slot, from, to, body, line)
                }
                "rok" | "arko" => {
                    if self.loops == 0 {
                        return self.err(format!("'{}' is only allowed inside a loop", word));
                    }
                    self.position += 1;
                    if word == "rok" { Statement::Break } else { Statement::Continue }
                }
                "firta" => {
                    if self.current_func == 0 {
                        return self.err("'firta' is only allowed inside a 'kaam'");
                    }
                    self.position += 1;
                    Statement::Return(self.parse_expr()?, line)
                }
                "kaam" => {
                    self.parse_function()?;
                    return Ok(None);
                }
                _ if self.next_is(&Token::LParen) => Statement::Do(self.parse_expr()?),
                _ => return self.err(format!("Unexpected '{}'", word)),
            },
            _ => return self.err("Unexpected token"),
        };
        Ok(Some(statement))
    }

    fn parse_arm(&mut self) -> Res<(Expr, Vec<Statement>)> {
        let condition = self.parse_condition()?;
        Ok((condition, self.parse_block(true)?))
    }

    /// Parse the remaining `aile feri` / `natra` arms and the closing `sakiyo`.
    fn parse_arms(
        &mut self,
        arms: &mut Vec<(Expr, Vec<Statement>)>,
        otherwise: &mut Option<Vec<Statement>>,
    ) -> Res<()> {
        while self.eat(&Token::Aile) {
            self.expect(&Token::Feri, "Expected 'feri' after 'aile'")?;
            self.eat(&Token::Yedi);
            arms.push(self.parse_arm()?);
        }
        if self.at_word("natra") {
            self.position += 1;
            *otherwise = Some(self.parse_block(true)?);
        }
        self.expect(&Token::Sakiyo, "Expected 'sakiyo' to close 'yedi'")
    }

    fn parse_function(&mut self) -> Res<()> {
        if self.depth != 1 {
            return self.err("'kaam' must be at the top level");
        }
        self.position += 1;
        let line = self.line();
        let name = self.name("Expected function name after 'kaam'")?;
        let index = self.func(&name);
        if self.funcs[index].defined || BUILTINS.contains(&name.as_str()) {
            return self.err(format!("function '{}' already exists", name));
        }
        let outer = std::mem::take(&mut self.slots);
        self.current_func = index;
        self.funcs[index].defined = true;
        self.funcs[index].line = line;

        self.expect(&Token::LParen, "Expected '(' after function name")?;
        while !self.eat(&Token::RParen) {
            let count = self.funcs[index].slots.len();
            if count > 0 {
                self.expect(&Token::Comma, "Expected ',' or ')'")?;
            }
            let param = self.name("Expected parameter name")?;
            if self.slot(param) != count {
                return self.err("duplicate parameter name");
            }
        }
        self.funcs[index].params = self.funcs[index].slots.len();
        let body = self.parse_block(false)?;
        self.expect(&Token::Sakiyo, "Expected 'sakiyo' to close 'kaam'")?;
        self.funcs[index].body = body;
        self.current_func = 0;
        self.slots = outer;
        Ok(())
    }

    fn parse_declaration(&mut self, line: usize) -> Res<Statement> {
        if self.eat(&Token::Bhan) {
            let name = self.name("Expected identifier after bhan")?;
            return Ok(Statement::Let(self.slot(name), Expr::Input, line));
        }
        let name = self.name("Expected identifier")?;
        if self.eat(&Token::LBracket) {
            let index = self.parse_expr()?;
            self.expect(&Token::RBracket, "Expected ']'")?;
            self.expect(&Token::Equals, "Expected '='")?;
            let value = self.parse_expr()?;
            return Ok(Statement::SetIndex(self.slot(name), index, value, line));
        }
        self.expect(&Token::Equals, "Expected '='")?;
        let value = match self.peek() {
            Some(Token::Jod | Token::Ghata | Token::Guna | Token::Bhag) => self.parse_named_arithmetic()?,
            _ => self.parse_expr()?,
        };
        Ok(Statement::Let(self.slot(name), value, line))
    }

    /// `jod a, b, c` and friends, folded left to right.
    fn parse_named_arithmetic(&mut self) -> Res<Expr> {
        let op = match self.peek() {
            Some(Token::Jod) => BinOp::Add,
            Some(Token::Ghata) => BinOp::Sub,
            Some(Token::Guna) => BinOp::Mul,
            Some(Token::Bhag) => BinOp::Div,
            _ => return self.err("Expected 'jod', 'ghata', 'guna', or 'bhag' after 'mug'"),
        };
        self.position += 1;
        let mut left = self.parse_expr()?;
        let mut count = 0;
        while self.eat(&Token::Comma) {
            count += 1;
            if count > MAX_CHAIN {
                return self.err("expression is too long");
            }
            let line = self.line();
            left = Expr::Bin(op, Box::new(left), Box::new(self.parse_expr()?), line);
        }
        Ok(left)
    }

    /// Comparisons joined by `ra` (and) and `wa` (or); `ra` binds tighter.
    fn parse_condition(&mut self) -> Res<Expr> {
        let mut any = self.parse_all_of()?;
        for _ in 0..MAX_CHAIN {
            if !self.at_word("wa") {
                self.expect(&Token::Bhane, "Expected 'bhane' after condition")?;
                return Ok(any);
            }
            self.position += 1;
            any = Expr::Or(Box::new(any), Box::new(self.parse_all_of()?));
        }
        self.err("condition is too long")
    }

    fn parse_all_of(&mut self) -> Res<Expr> {
        let mut all = self.parse_comparison()?;
        for _ in 0..MAX_CHAIN {
            if !self.at_word("ra") {
                return Ok(all);
            }
            self.position += 1;
            all = Expr::And(Box::new(all), Box::new(self.parse_comparison()?));
        }
        self.err("condition is too long")
    }

    fn parse_comparison(&mut self) -> Res<Expr> {
        let left = self.parse_expr()?;
        let line = self.line();
        let op = match self.peek() {
            Some(Token::Babaal | Token::IsEquals) => BinOp::Eq,
            Some(Token::Laamo | Token::NotEquals) => BinOp::Ne,
            Some(Token::Less) => BinOp::Lt,
            Some(Token::Greater) => BinOp::Gt,
            Some(Token::LessEq) => BinOp::Le,
            Some(Token::GreaterEq) => BinOp::Ge,
            Some(Token::Identifier(s)) if s == "sano" => BinOp::Lt,
            Some(Token::Identifier(s)) if s == "thulo" => BinOp::Gt,
            _ => return self.err("Expected babaal, laamo, sano or thulo"),
        };
        self.position += 1;
        let right = self.parse_expr()?;
        Ok(Expr::Bin(op, Box::new(left), Box::new(right), line))
    }

    fn parse_expr(&mut self) -> Res<Expr> {
        self.parse_chain(false)
    }

    /// Left-associative chain; `tight` selects `* / %` over `+ -`.
    fn parse_chain(&mut self, tight: bool) -> Res<Expr> {
        let operand = |p: &mut Self| if tight { p.parse_unary() } else { p.parse_chain(true) };
        let mut left = operand(self)?;
        for _ in 0..MAX_CHAIN {
            let op = match (tight, self.peek()) {
                (false, Some(Token::Plus)) => BinOp::Plus,
                (false, Some(Token::Minus)) => BinOp::Sub,
                (true, Some(Token::Star)) => BinOp::Mul,
                (true, Some(Token::Slash)) => BinOp::Div,
                (true, Some(Token::Percent)) => BinOp::Rem,
                _ => return Ok(left),
            };
            let line = self.line();
            self.position += 1;
            left = Expr::Bin(op, Box::new(left), Box::new(operand(self)?), line);
        }
        self.err("expression is too long")
    }

    fn parse_unary(&mut self) -> Res<Expr> {
        let line = self.line();
        if self.eat(&Token::Minus) {
            return Ok(match self.nested(Self::parse_unary)? {
                Expr::Num(n) => Expr::Num(-n),
                Expr::Dec(d) => Expr::Dec(-d),
                e => Expr::Bin(BinOp::Sub, Box::new(Expr::Num(0)), Box::new(e), line),
            });
        }
        let mut value = self.nested(Self::parse_primary)?;
        if self.eat(&Token::LBracket) {
            let index = self.nested(Self::parse_expr)?;
            self.expect(&Token::RBracket, "Expected ']'")?;
            value = Expr::Index(Box::new(value), Box::new(index), line);
        }
        Ok(value)
    }

    fn parse_primary(&mut self) -> Res<Expr> {
        let line = self.line();
        let Some(token) = self.peek().cloned() else {
            return self.err("unexpected end of input");
        };
        self.position += 1;
        match token {
            Token::Number(n) => Ok(Expr::Num(n)),
            Token::Decimal(d) => Ok(Expr::Dec(d)),
            Token::String(s) => Ok(Expr::Str(s.into())),
            Token::LParen => {
                let inner = self.parse_expr()?;
                self.expect(&Token::RParen, "Expected ')'")?;
                Ok(inner)
            }
            Token::Identifier(name) if self.peek() == Some(&Token::LParen) => {
                self.position += 1;
                let mut args = Vec::new();
                while !self.eat(&Token::RParen) {
                    if !args.is_empty() {
                        self.expect(&Token::Comma, "Expected ',' or ')'")?;
                    }
                    args.push(self.parse_expr()?);
                }
                if BUILTINS.contains(&name.as_str()) {
                    let count = args.len();
                    let mut args = args.into_iter().map(Box::new);
                    let mut arg = || args.next().unwrap_or(Box::new(Expr::Num(0)));
                    return Ok(match (name.as_str(), count) {
                        ("suchi", 1 | 2) => Expr::NewArray(arg(), arg(), line),
                        ("tukra", 3) => Expr::Slice(arg(), arg(), arg(), line),
                        ("lambai", 1) => Expr::Len(arg(), line),
                        ("anka", 1) => Expr::ToNum(arg(), line),
                        ("dashamlab", 1) => Expr::ToDec(arg(), line),
                        ("bargamul", 1) => Expr::Sqrt(arg(), line),
                        _ => return self.err(format!("wrong number of values for '{}'", name)),
                    });
                }
                Ok(Expr::Call(self.func(&name), args, line))
            }
            Token::Identifier(name) => Ok(Expr::Var(self.slot(name), line)),
            _ => {
                self.position -= 1;
                self.err("Expected value")
            }
        }
    }
}
