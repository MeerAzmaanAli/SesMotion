//! Deterministic, pure-Rust sandboxed JavaScript-subset evaluator.

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use sesmotion_core::StructuredError;

/// Resource limits for a single sandboxed script execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxLimits {
    /// Maximum number of evaluator steps before aborting.
    pub max_instructions: u64,
    /// Maximum approximate heap allocation in bytes.
    pub max_memory_bytes: usize,
    /// Maximum wall-clock execution time in milliseconds.
    pub max_duration_ms: u64,
    /// Deterministic PRNG seed for `rand()` / `Math.random()`.
    pub seed: u64,
}

impl Default for SandboxLimits {
    fn default() -> Self {
        Self {
            max_instructions: 200_000,
            max_memory_bytes: 4 * 1024 * 1024,
            max_duration_ms: 500,
            seed: 0x5E5D_0710_9EED_CAFE,
        }
    }
}

/// Runtime value inside the sandbox.
#[derive(Debug, Clone, PartialEq)]
#[allow(private_interfaces)]
pub enum JsValue {
    /// `null` or `undefined`.
    Null,
    /// Boolean value.
    Bool(bool),
    /// IEEE-754 64-bit float.
    Number(f64),
    /// UTF-8 string.
    String(String),
    /// Ordered array.
    Array(Vec<JsValue>),
    /// String-keyed object.
    Object(BTreeMap<String, JsValue>),
    /// User-defined or native function handle.
    Function(JsFunc),
}

/// Callable function inside the sandbox.
#[derive(Debug, Clone, PartialEq)]
#[allow(private_interfaces)]
pub enum JsFunc {
    /// User-defined function.
    User {
        /// Parameter names.
        params: Vec<String>,
        /// Function body statements.
        body: Vec<Stmt>,
    },
    /// Native built-in function name.
    Native(String),
}

impl JsValue {
    /// Converts a [`JsonValue`] into a [`JsValue`].
    #[must_use]
    pub fn from_json(val: &JsonValue) -> Self {
        match val {
            JsonValue::Null => Self::Null,
            JsonValue::Bool(b) => Self::Bool(*b),
            JsonValue::Number(n) => Self::Number(n.as_f64().unwrap_or(0.0)),
            JsonValue::String(s) => Self::String(s.clone()),
            JsonValue::Array(arr) => Self::Array(arr.iter().map(Self::from_json).collect()),
            JsonValue::Object(map) => {
                let mut out = BTreeMap::new();
                for (k, v) in map {
                    out.insert(k.clone(), Self::from_json(v));
                }
                Self::Object(out)
            }
        }
    }

    /// Converts a [`JsValue`] into a [`JsonValue`].
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        match self {
            Self::Null | Self::Function(_) => JsonValue::Null,
            Self::Bool(b) => JsonValue::Bool(*b),
            Self::Number(n) => {
                serde_json::Number::from_f64(*n).map_or(JsonValue::Null, JsonValue::Number)
            }
            Self::String(s) => JsonValue::String(s.clone()),
            Self::Array(arr) => JsonValue::Array(arr.iter().map(Self::to_json).collect()),
            Self::Object(map) => {
                let mut out = serde_json::Map::new();
                for (k, v) in map {
                    out.insert(k.clone(), v.to_json());
                }
                JsonValue::Object(out)
            }
        }
    }

    fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::String(s) => !s.is_empty(),
            Self::Array(_) | Self::Object(_) | Self::Function(_) => true,
        }
    }

    fn as_number(&self) -> f64 {
        match self {
            Self::Null => 0.0,
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Number(n) => *n,
            Self::String(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
            Self::Array(_) | Self::Object(_) | Self::Function(_) => f64::NAN,
        }
    }

    fn as_display_string(&self) -> String {
        match self {
            Self::Null => "null".to_owned(),
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }
            }
            Self::String(s) => s.clone(),
            Self::Array(a) => format!("[Array({})]", a.len()),
            Self::Object(_) => "[Object]".to_owned(),
            Self::Function(_) => "[Function]".to_owned(),
        }
    }
}

/// Lexer token.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(f64),
    Str(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Dot,
    Question,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusPlus,
    MinusMinus,
    Eq,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    EqEq,
    EqEqEq,
    BangEq,
    BangEqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,
    Bang,
    Arrow,
    Eof,
}

fn tokenize(src: &str) -> Result<Vec<Token>, StructuredError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Line comment
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Block comment
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        // String literal ('...' or "...")
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut s = String::new();
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    match chars[i] {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        other => s.push(other),
                    }
                } else {
                    s.push(chars[i]);
                }
                i += 1;
            }
            if i >= chars.len() {
                return Err(syntax_err("unterminated string literal"));
            }
            i += 1;
            tokens.push(Token::Str(s));
            continue;
        }
        // Number
        if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            let num_str: String = chars[start..i].iter().filter(|&&ch| ch != '_').collect();
            let n = num_str
                .parse::<f64>()
                .map_err(|_| syntax_err(&format!("invalid number '{num_str}'")))?;
            tokens.push(Token::Number(n));
            continue;
        }
        // Identifier / keyword
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            tokens.push(Token::Ident(ident));
            continue;
        }
        // Multi-char operators
        let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
        let three: String = chars[i..chars.len().min(i + 3)].iter().collect();
        if three == "===" {
            tokens.push(Token::EqEqEq);
            i += 3;
            continue;
        }
        if three == "!==" {
            tokens.push(Token::BangEqEq);
            i += 3;
            continue;
        }
        match two.as_str() {
            "=>" => {
                tokens.push(Token::Arrow);
                i += 2;
                continue;
            }
            "++" => {
                tokens.push(Token::PlusPlus);
                i += 2;
                continue;
            }
            "--" => {
                tokens.push(Token::MinusMinus);
                i += 2;
                continue;
            }
            "+=" => {
                tokens.push(Token::PlusEq);
                i += 2;
                continue;
            }
            "-=" => {
                tokens.push(Token::MinusEq);
                i += 2;
                continue;
            }
            "*=" => {
                tokens.push(Token::StarEq);
                i += 2;
                continue;
            }
            "/=" => {
                tokens.push(Token::SlashEq);
                i += 2;
                continue;
            }
            "==" => {
                tokens.push(Token::EqEq);
                i += 2;
                continue;
            }
            "!=" => {
                tokens.push(Token::BangEq);
                i += 2;
                continue;
            }
            "<=" => {
                tokens.push(Token::LtEq);
                i += 2;
                continue;
            }
            ">=" => {
                tokens.push(Token::GtEq);
                i += 2;
                continue;
            }
            "&&" => {
                tokens.push(Token::AndAnd);
                i += 2;
                continue;
            }
            "||" => {
                tokens.push(Token::OrOr);
                i += 2;
                continue;
            }
            _ => {}
        }
        let tok = match c {
            '(' => Token::LParen,
            ')' => Token::RParen,
            '{' => Token::LBrace,
            '}' => Token::RBrace,
            '[' => Token::LBracket,
            ']' => Token::RBracket,
            ',' => Token::Comma,
            ':' => Token::Colon,
            ';' => Token::Semi,
            '.' => Token::Dot,
            '?' => Token::Question,
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Star,
            '/' => Token::Slash,
            '%' => Token::Percent,
            '=' => Token::Eq,
            '<' => Token::Lt,
            '>' => Token::Gt,
            '!' => Token::Bang,
            other => return Err(syntax_err(&format!("unexpected character '{other}'"))),
        };
        tokens.push(tok);
        i += 1;
    }
    tokens.push(Token::Eof);
    Ok(tokens)
}

/// AST statement.
#[derive(Debug, Clone, PartialEq)]
enum Stmt {
    VarDecl {
        name: String,
        init: Option<Expr>,
    },
    FuncDecl {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
    },
    If {
        cond: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Vec<Stmt>,
    },
    ForOf {
        var_name: String,
        iter: Expr,
        body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Expr(Expr),
}

/// AST expression.
#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Literal(JsValue),
    Ident(String),
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Member {
        target: Box<Expr>,
        prop: String,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Assign {
        target: Box<Expr>,
        op: AssignOp,
        value: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Arrow {
        params: Vec<String>,
        body: Vec<Stmt>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssignOp {
    Set,
    AddSet,
    SubSet,
    MulSet,
    DivSet,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat_semi(&mut self) {
        if matches!(self.peek(), Token::Semi) {
            self.advance();
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), StructuredError> {
        if self.peek() == expected {
            self.advance();
            Ok(())
        } else {
            Err(syntax_err(&format!(
                "expected {:?}, found {:?}",
                expected,
                self.peek()
            )))
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Stmt>, StructuredError> {
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Token::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, StructuredError> {
        if matches!(self.peek(), Token::LBrace) {
            self.advance();
            let mut stmts = Vec::new();
            while !matches!(self.peek(), Token::RBrace | Token::Eof) {
                stmts.push(self.parse_stmt()?);
            }
            self.expect(&Token::RBrace)?;
            Ok(stmts)
        } else {
            Ok(vec![self.parse_stmt()?])
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, StructuredError> {
        if let Token::Ident(kw) = self.peek().clone() {
            match kw.as_str() {
                "let" | "const" | "var" => {
                    self.advance();
                    let name = match self.advance() {
                        Token::Ident(n) => n,
                        other => {
                            return Err(syntax_err(&format!("expected identifier, got {other:?}")))
                        }
                    };
                    let init = if matches!(self.peek(), Token::Eq) {
                        self.advance();
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    self.eat_semi();
                    return Ok(Stmt::VarDecl { name, init });
                }
                "function" => {
                    self.advance();
                    let name = match self.advance() {
                        Token::Ident(n) => n,
                        other => {
                            return Err(syntax_err(&format!(
                                "expected function name, got {other:?}"
                            )))
                        }
                    };
                    self.expect(&Token::LParen)?;
                    let mut params = Vec::new();
                    while !matches!(self.peek(), Token::RParen | Token::Eof) {
                        if let Token::Ident(p) = self.advance() {
                            params.push(p);
                        } else {
                            return Err(syntax_err("expected parameter name"));
                        }
                        if matches!(self.peek(), Token::Comma) {
                            self.advance();
                        }
                    }
                    self.expect(&Token::RParen)?;
                    let body = self.parse_block()?;
                    return Ok(Stmt::FuncDecl { name, params, body });
                }
                "if" => {
                    self.advance();
                    self.expect(&Token::LParen)?;
                    let cond = self.parse_expr()?;
                    self.expect(&Token::RParen)?;
                    let then_branch = self.parse_block()?;
                    let else_branch = if matches!(self.peek(), Token::Ident(s) if s == "else") {
                        self.advance();
                        Some(self.parse_block()?)
                    } else {
                        None
                    };
                    return Ok(Stmt::If {
                        cond,
                        then_branch,
                        else_branch,
                    });
                }
                "for" => {
                    self.advance();
                    self.expect(&Token::LParen)?;
                    // Check for-of: `for (const x of arr)`
                    if matches!(self.peek(), Token::Ident(s) if s == "const" || s == "let" || s == "var")
                    {
                        let save = self.pos;
                        self.advance();
                        if let Token::Ident(var_name) = self.peek().clone() {
                            self.advance();
                            if matches!(self.peek(), Token::Ident(s) if s == "of") {
                                self.advance();
                                let iter = self.parse_expr()?;
                                self.expect(&Token::RParen)?;
                                let body = self.parse_block()?;
                                return Ok(Stmt::ForOf {
                                    var_name,
                                    iter,
                                    body,
                                });
                            }
                        }
                        self.pos = save;
                    }
                    let init = if matches!(self.peek(), Token::Semi) {
                        self.advance();
                        None
                    } else {
                        Some(Box::new(self.parse_stmt()?))
                    };
                    let cond = if matches!(self.peek(), Token::Semi) {
                        None
                    } else {
                        Some(self.parse_expr()?)
                    };
                    self.expect(&Token::Semi)?;
                    let step = if matches!(self.peek(), Token::RParen) {
                        None
                    } else {
                        Some(self.parse_expr()?)
                    };
                    self.expect(&Token::RParen)?;
                    let body = self.parse_block()?;
                    return Ok(Stmt::For {
                        init,
                        cond,
                        step,
                        body,
                    });
                }
                "while" => {
                    self.advance();
                    self.expect(&Token::LParen)?;
                    let cond = self.parse_expr()?;
                    self.expect(&Token::RParen)?;
                    let body = self.parse_block()?;
                    return Ok(Stmt::While { cond, body });
                }
                "return" => {
                    self.advance();
                    let val = if matches!(self.peek(), Token::Semi | Token::RBrace | Token::Eof) {
                        None
                    } else {
                        Some(self.parse_expr()?)
                    };
                    self.eat_semi();
                    return Ok(Stmt::Return(val));
                }
                "break" => {
                    self.advance();
                    self.eat_semi();
                    return Ok(Stmt::Break);
                }
                "continue" => {
                    self.advance();
                    self.eat_semi();
                    return Ok(Stmt::Continue);
                }
                _ => {}
            }
        }
        let expr = self.parse_expr()?;
        self.eat_semi();
        Ok(Stmt::Expr(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, StructuredError> {
        self.parse_assign()
    }

    fn parse_assign(&mut self) -> Result<Expr, StructuredError> {
        let left = self.parse_ternary()?;
        let op = match self.peek() {
            Token::Eq => Some(AssignOp::Set),
            Token::PlusEq => Some(AssignOp::AddSet),
            Token::MinusEq => Some(AssignOp::SubSet),
            Token::StarEq => Some(AssignOp::MulSet),
            Token::SlashEq => Some(AssignOp::DivSet),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let value = self.parse_assign()?;
            return Ok(Expr::Assign {
                target: Box::new(left),
                op,
                value: Box::new(value),
            });
        }
        Ok(left)
    }

    fn parse_ternary(&mut self) -> Result<Expr, StructuredError> {
        let cond = self.parse_or()?;
        if matches!(self.peek(), Token::Question) {
            self.advance();
            let then_expr = self.parse_expr()?;
            self.expect(&Token::Colon)?;
            let else_expr = self.parse_expr()?;
            return Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Token::OrOr) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_eq()?;
        while matches!(self.peek(), Token::AndAnd) {
            self.advance();
            let right = self.parse_eq()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_eq(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_cmp()?;
        loop {
            let op = match self.peek() {
                Token::EqEq | Token::EqEqEq => BinOp::Eq,
                Token::BangEq | Token::BangEqEq => BinOp::Neq,
                _ => break,
            };
            self.advance();
            let right = self.parse_cmp()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Token::Lt => BinOp::Lt,
                Token::LtEq => BinOp::Lte,
                Token::Gt => BinOp::Gt,
                Token::GtEq => BinOp::Gte,
                _ => break,
            };
            self.advance();
            let right = self.parse_add()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_mul()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, StructuredError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => BinOp::Mul,
                Token::Slash => BinOp::Div,
                Token::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, StructuredError> {
        match self.peek() {
            Token::Minus => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Token::Bang => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, StructuredError> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                Token::Dot => {
                    self.advance();
                    let prop = match self.advance() {
                        Token::Ident(p) => p,
                        other => {
                            return Err(syntax_err(&format!(
                                "expected property name, got {other:?}"
                            )))
                        }
                    };
                    expr = Expr::Member {
                        target: Box::new(expr),
                        prop,
                    };
                }
                Token::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    expr = Expr::Index {
                        target: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                Token::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    while !matches!(self.peek(), Token::RParen | Token::Eof) {
                        args.push(self.parse_expr()?);
                        if matches!(self.peek(), Token::Comma) {
                            self.advance();
                        }
                    }
                    self.expect(&Token::RParen)?;
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                    };
                }
                Token::PlusPlus => {
                    self.advance();
                    expr = Expr::Assign {
                        target: Box::new(expr),
                        op: AssignOp::AddSet,
                        value: Box::new(Expr::Literal(JsValue::Number(1.0))),
                    };
                }
                Token::MinusMinus => {
                    self.advance();
                    expr = Expr::Assign {
                        target: Box::new(expr),
                        op: AssignOp::SubSet,
                        value: Box::new(Expr::Literal(JsValue::Number(1.0))),
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, StructuredError> {
        match self.advance() {
            Token::Number(n) => Ok(Expr::Literal(JsValue::Number(n))),
            Token::Str(s) => Ok(Expr::Literal(JsValue::String(s))),
            Token::Ident(id) => match id.as_str() {
                "true" => Ok(Expr::Literal(JsValue::Bool(true))),
                "false" => Ok(Expr::Literal(JsValue::Bool(false))),
                "null" | "undefined" => Ok(Expr::Literal(JsValue::Null)),
                _ => {
                    if matches!(self.peek(), Token::Arrow) {
                        self.advance();
                        let body = if matches!(self.peek(), Token::LBrace) {
                            self.parse_block()?
                        } else {
                            vec![Stmt::Return(Some(self.parse_expr()?))]
                        };
                        Ok(Expr::Arrow {
                            params: vec![id],
                            body,
                        })
                    } else {
                        Ok(Expr::Ident(id))
                    }
                }
            },
            Token::LBracket => {
                let mut items = Vec::new();
                while !matches!(self.peek(), Token::RBracket | Token::Eof) {
                    items.push(self.parse_expr()?);
                    if matches!(self.peek(), Token::Comma) {
                        self.advance();
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(Expr::Array(items))
            }
            Token::LBrace => {
                let mut entries = Vec::new();
                while !matches!(self.peek(), Token::RBrace | Token::Eof) {
                    let key = match self.advance() {
                        Token::Ident(k) | Token::Str(k) => k,
                        other => {
                            return Err(syntax_err(&format!("expected object key, got {other:?}")))
                        }
                    };
                    if matches!(self.peek(), Token::Colon) {
                        self.advance();
                        let val = self.parse_expr()?;
                        entries.push((key, val));
                    } else {
                        entries.push((key.clone(), Expr::Ident(key)));
                    }
                    if matches!(self.peek(), Token::Comma) {
                        self.advance();
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(Expr::Object(entries))
            }
            Token::LParen => {
                // Check arrow function `(a, b) => ...`
                let save = self.pos;
                let mut maybe_params = Vec::new();
                let mut is_arrow_params = true;
                while !matches!(self.peek(), Token::RParen | Token::Eof) {
                    if let Token::Ident(p) = self.advance() {
                        maybe_params.push(p);
                        if matches!(self.peek(), Token::Comma) {
                            self.advance();
                        }
                    } else {
                        is_arrow_params = false;
                        break;
                    }
                }
                if is_arrow_params && matches!(self.peek(), Token::RParen) {
                    self.advance();
                    if matches!(self.peek(), Token::Arrow) {
                        self.advance();
                        let body = if matches!(self.peek(), Token::LBrace) {
                            self.parse_block()?
                        } else {
                            vec![Stmt::Return(Some(self.parse_expr()?))]
                        };
                        return Ok(Expr::Arrow {
                            params: maybe_params,
                            body,
                        });
                    }
                }
                self.pos = save;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }
            other => Err(syntax_err(&format!("unexpected token {other:?}"))),
        }
    }
}

enum Flow {
    None,
    Return(JsValue),
    Break,
    Continue,
}

/// Native function callback signature.
pub type NativeFn = Box<dyn Fn(&mut Sandbox, Vec<JsValue>) -> Result<JsValue, StructuredError>>;

/// Sandboxed script execution environment.
pub struct Sandbox {
    limits: SandboxLimits,
    instructions: u64,
    memory_bytes: usize,
    start: Instant,
    rng_state: u64,
    scopes: Vec<HashMap<String, JsValue>>,
    natives: HashMap<String, NativeFn>,
}

const FORBIDDEN_GLOBALS: &[&str] = &[
    "Date",
    "fetch",
    "require",
    "fs",
    "process",
    "eval",
    "Function",
    "XMLHttpRequest",
    "WebSocket",
];

impl Sandbox {
    /// Creates a new [`Sandbox`] with the given [`SandboxLimits`].
    #[must_use]
    pub fn new(limits: SandboxLimits) -> Self {
        let seed = if limits.seed == 0 {
            0x5E5D_0710_9EED_CAFE
        } else {
            limits.seed
        };
        Self {
            limits,
            instructions: 0,
            memory_bytes: 0,
            start: Instant::now(),
            rng_state: seed,
            scopes: vec![HashMap::new()],
            natives: HashMap::new(),
        }
    }

    /// Sets a global variable in the root scope.
    pub fn set_global(&mut self, name: impl Into<String>, value: JsValue) {
        if let Some(root) = self.scopes.first_mut() {
            root.insert(name.into(), value);
        }
    }

    /// Registers a native function callable by name.
    pub fn register_native(&mut self, name: impl Into<String>, func: NativeFn) {
        self.natives.insert(name.into(), func);
    }

    /// Deterministic seeded PRNG returning a float in `[0.0, 1.0)`.
    pub fn next_rand(&mut self) -> f64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }

    /// Executes `source` and returns its top-level `return` value (or `build(params, scene)` if defined).
    ///
    /// # Errors
    /// Returns [`StructuredError`] on syntax, runtime, forbidden-API, or resource-limit errors.
    pub fn eval(&mut self, source: &str) -> Result<JsValue, StructuredError> {
        self.instructions = 0;
        self.memory_bytes = 0;
        self.start = Instant::now();

        let tokens = tokenize(source)?;
        let mut parser = Parser::new(tokens);
        let stmts = parser.parse_program()?;

        match self.exec_block(&stmts)? {
            Flow::Return(v) => Ok(v),
            _ => {
                if let Some(JsValue::Function(func)) = self.lookup("build") {
                    let params = self.lookup("params").unwrap_or(JsValue::Null);
                    let scene = self.lookup("scene").unwrap_or(JsValue::Null);
                    self.call_func(func, vec![params, scene])
                } else {
                    Ok(JsValue::Null)
                }
            }
        }
    }

    fn tick(&mut self) -> Result<(), StructuredError> {
        self.instructions += 1;
        if self.instructions > self.limits.max_instructions {
            return Err(StructuredError::new(
                "E_SCRIPT_LIMIT_INSTRUCTIONS",
                "script.instructions",
                format!(
                    "script exceeded instruction limit ({})",
                    self.limits.max_instructions
                ),
                "Simplify loops or reduce iteration counts.",
            ));
        }
        if self.instructions.is_multiple_of(1024)
            && self.start.elapsed().as_millis() as u64 > self.limits.max_duration_ms
        {
            return Err(StructuredError::new(
                "E_SCRIPT_LIMIT_TIME",
                "script.time",
                format!(
                    "script exceeded time limit ({}ms)",
                    self.limits.max_duration_ms
                ),
                "Reduce script work so it finishes within the time budget.",
            ));
        }
        Ok(())
    }

    fn alloc(&mut self, bytes: usize) -> Result<(), StructuredError> {
        self.memory_bytes = self.memory_bytes.saturating_add(bytes);
        if self.memory_bytes > self.limits.max_memory_bytes {
            return Err(StructuredError::new(
                "E_SCRIPT_LIMIT_MEMORY",
                "script.memory",
                format!(
                    "script exceeded memory limit ({} bytes)",
                    self.limits.max_memory_bytes
                ),
                "Reduce the number or size of allocated arrays/objects.",
            ));
        }
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<JsValue> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn assign_var(&mut self, name: &str, val: JsValue) {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_owned(), val);
                return;
            }
        }
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name.to_owned(), val);
        }
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, StructuredError> {
        for stmt in stmts {
            match self.exec_stmt(stmt)? {
                Flow::None => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::None)
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> Result<Flow, StructuredError> {
        self.tick()?;
        match stmt {
            Stmt::VarDecl { name, init } => {
                let val = match init {
                    Some(e) => self.eval_expr(e)?,
                    None => JsValue::Null,
                };
                if let Some(top) = self.scopes.last_mut() {
                    top.insert(name.clone(), val);
                }
                Ok(Flow::None)
            }
            Stmt::FuncDecl { name, params, body } => {
                let val = JsValue::Function(JsFunc::User {
                    params: params.clone(),
                    body: body.clone(),
                });
                if let Some(top) = self.scopes.last_mut() {
                    top.insert(name.clone(), val);
                }
                Ok(Flow::None)
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                if self.eval_expr(cond)?.is_truthy() {
                    self.exec_block(then_branch)
                } else if let Some(eb) = else_branch {
                    self.exec_block(eb)
                } else {
                    Ok(Flow::None)
                }
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                self.scopes.push(HashMap::new());
                if let Some(init_stmt) = init {
                    self.exec_stmt(init_stmt)?;
                }
                let mut out = Flow::None;
                loop {
                    self.tick()?;
                    if let Some(c) = cond {
                        if !self.eval_expr(c)?.is_truthy() {
                            break;
                        }
                    }
                    match self.exec_block(body)? {
                        Flow::None | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(v) => {
                            out = Flow::Return(v);
                            break;
                        }
                    }
                    if let Some(s) = step {
                        self.eval_expr(s)?;
                    }
                }
                self.scopes.pop();
                Ok(out)
            }
            Stmt::ForOf {
                var_name,
                iter,
                body,
            } => {
                let items = match self.eval_expr(iter)? {
                    JsValue::Array(a) => a,
                    _ => return Err(runtime_err("for-of target must be an array")),
                };
                self.scopes.push(HashMap::new());
                let mut out = Flow::None;
                for item in items {
                    self.tick()?;
                    if let Some(top) = self.scopes.last_mut() {
                        top.insert(var_name.clone(), item);
                    }
                    match self.exec_block(body)? {
                        Flow::None | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(v) => {
                            out = Flow::Return(v);
                            break;
                        }
                    }
                }
                self.scopes.pop();
                Ok(out)
            }
            Stmt::While { cond, body } => {
                loop {
                    self.tick()?;
                    if !self.eval_expr(cond)?.is_truthy() {
                        break;
                    }
                    match self.exec_block(body)? {
                        Flow::None | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                    }
                }
                Ok(Flow::None)
            }
            Stmt::Return(expr) => {
                let val = match expr {
                    Some(e) => self.eval_expr(e)?,
                    None => JsValue::Null,
                };
                Ok(Flow::Return(val))
            }
            Stmt::Break => Ok(Flow::Break),
            Stmt::Continue => Ok(Flow::Continue),
            Stmt::Expr(e) => {
                self.eval_expr(e)?;
                Ok(Flow::None)
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<JsValue, StructuredError> {
        self.tick()?;
        match expr {
            Expr::Literal(v) => Ok(v.clone()),
            Expr::Ident(name) => {
                if FORBIDDEN_GLOBALS.contains(&name.as_str()) {
                    return Err(StructuredError::new(
                        "E_SCRIPT_FORBIDDEN",
                        format!("script.{name}"),
                        format!("access to '{name}' is forbidden in the SesMotion sandbox"),
                        "Remove clock, filesystem, network, or dynamic-eval references.",
                    ));
                }
                Ok(self.lookup(name).unwrap_or(JsValue::Null))
            }
            Expr::Array(items) => {
                self.alloc(items.len() * 32 + 32)?;
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.eval_expr(item)?);
                }
                Ok(JsValue::Array(out))
            }
            Expr::Object(entries) => {
                self.alloc(entries.len() * 48 + 32)?;
                let mut map = BTreeMap::new();
                for (k, v) in entries {
                    map.insert(k.clone(), self.eval_expr(v)?);
                }
                Ok(JsValue::Object(map))
            }
            Expr::Member { target, prop } => {
                let obj = self.eval_expr(target)?;
                match obj {
                    JsValue::Object(map) => Ok(map.get(prop).cloned().unwrap_or(JsValue::Null)),
                    JsValue::Array(arr) => match prop.as_str() {
                        "length" => Ok(JsValue::Number(arr.len() as f64)),
                        "push" | "map" | "filter" => {
                            Ok(JsValue::Function(JsFunc::Native(format!("__array_{prop}"))))
                        }
                        _ => Ok(JsValue::Null),
                    },
                    JsValue::String(s) => match prop.as_str() {
                        "length" => Ok(JsValue::Number(s.len() as f64)),
                        _ => Ok(JsValue::Null),
                    },
                    _ => Ok(JsValue::Null),
                }
            }
            Expr::Index { target, index } => {
                let obj = self.eval_expr(target)?;
                let idx = self.eval_expr(index)?;
                match obj {
                    JsValue::Array(arr) => {
                        let i = idx.as_number() as usize;
                        Ok(arr.get(i).cloned().unwrap_or(JsValue::Null))
                    }
                    JsValue::Object(map) => {
                        let key = idx.as_display_string();
                        Ok(map.get(&key).cloned().unwrap_or(JsValue::Null))
                    }
                    _ => Ok(JsValue::Null),
                }
            }
            Expr::Call { callee, args } => {
                // Handle array method calls like `arr.push(x)`
                if let Expr::Member { target, prop } = callee.as_ref() {
                    if let Expr::Ident(var_name) = target.as_ref() {
                        if prop == "push" {
                            let mut evaluated = Vec::with_capacity(args.len());
                            for a in args {
                                evaluated.push(self.eval_expr(a)?);
                            }
                            if let Some(JsValue::Array(mut arr)) = self.lookup(var_name) {
                                self.alloc(evaluated.len() * 32)?;
                                arr.extend(evaluated);
                                let new_len = arr.len() as f64;
                                self.assign_var(var_name, JsValue::Array(arr));
                                return Ok(JsValue::Number(new_len));
                            }
                        }
                    }
                }
                let func_val = self.eval_expr(callee)?;
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(a)?);
                }
                match func_val {
                    JsValue::Function(func) => self.call_func(func, evaluated),
                    _ => Err(runtime_err("attempted to call a non-function value")),
                }
            }
            Expr::Unary { op, expr } => {
                let v = self.eval_expr(expr)?;
                match op {
                    UnaryOp::Neg => Ok(JsValue::Number(-v.as_number())),
                    UnaryOp::Not => Ok(JsValue::Bool(!v.is_truthy())),
                }
            }
            Expr::Binary { op, left, right } => {
                if *op == BinOp::And {
                    let l = self.eval_expr(left)?;
                    if !l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                }
                if *op == BinOp::Or {
                    let l = self.eval_expr(left)?;
                    if l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                }
                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                Ok(eval_binary(*op, l, r))
            }
            Expr::Assign { target, op, value } => {
                let rhs = self.eval_expr(value)?;
                match target.as_ref() {
                    Expr::Ident(name) => {
                        let new_val = match op {
                            AssignOp::Set => rhs,
                            AssignOp::AddSet => {
                                let cur = self.lookup(name).unwrap_or(JsValue::Null);
                                eval_binary(BinOp::Add, cur, rhs)
                            }
                            AssignOp::SubSet => {
                                let cur = self.lookup(name).unwrap_or(JsValue::Null);
                                eval_binary(BinOp::Sub, cur, rhs)
                            }
                            AssignOp::MulSet => {
                                let cur = self.lookup(name).unwrap_or(JsValue::Null);
                                eval_binary(BinOp::Mul, cur, rhs)
                            }
                            AssignOp::DivSet => {
                                let cur = self.lookup(name).unwrap_or(JsValue::Null);
                                eval_binary(BinOp::Div, cur, rhs)
                            }
                        };
                        self.assign_var(name, new_val.clone());
                        Ok(new_val)
                    }
                    _ => Err(runtime_err("unsupported assignment target")),
                }
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_expr(cond)?.is_truthy() {
                    self.eval_expr(then_expr)
                } else {
                    self.eval_expr(else_expr)
                }
            }
            Expr::Arrow { params, body } => Ok(JsValue::Function(JsFunc::User {
                params: params.clone(),
                body: body.clone(),
            })),
        }
    }

    fn call_func(&mut self, func: JsFunc, args: Vec<JsValue>) -> Result<JsValue, StructuredError> {
        match func {
            JsFunc::Native(name) => {
                if let Some(cb) = self.natives.remove(&name) {
                    let res = cb(self, args);
                    self.natives.insert(name, cb);
                    res
                } else {
                    Err(runtime_err(&format!("unknown native function '{name}'")))
                }
            }
            JsFunc::User { params, body } => {
                self.scopes.push(HashMap::new());
                for (idx, p) in params.iter().enumerate() {
                    let val = args.get(idx).cloned().unwrap_or(JsValue::Null);
                    if let Some(top) = self.scopes.last_mut() {
                        top.insert(p.clone(), val);
                    }
                }
                let res = match self.exec_block(&body)? {
                    Flow::Return(v) => v,
                    _ => JsValue::Null,
                };
                self.scopes.pop();
                Ok(res)
            }
        }
    }
}

fn eval_binary(op: BinOp, l: JsValue, r: JsValue) -> JsValue {
    match op {
        BinOp::Add => match (&l, &r) {
            (JsValue::String(a), _) => JsValue::String(format!("{a}{}", r.as_display_string())),
            (_, JsValue::String(b)) => JsValue::String(format!("{}{b}", l.as_display_string())),
            _ => JsValue::Number(l.as_number() + r.as_number()),
        },
        BinOp::Sub => JsValue::Number(l.as_number() - r.as_number()),
        BinOp::Mul => JsValue::Number(l.as_number() * r.as_number()),
        BinOp::Div => JsValue::Number(l.as_number() / r.as_number()),
        BinOp::Mod => JsValue::Number(l.as_number() % r.as_number()),
        BinOp::Eq => JsValue::Bool(l == r),
        BinOp::Neq => JsValue::Bool(l != r),
        BinOp::Lt => JsValue::Bool(l.as_number() < r.as_number()),
        BinOp::Lte => JsValue::Bool(l.as_number() <= r.as_number()),
        BinOp::Gt => JsValue::Bool(l.as_number() > r.as_number()),
        BinOp::Gte => JsValue::Bool(l.as_number() >= r.as_number()),
        BinOp::And | BinOp::Or => JsValue::Null,
    }
}

fn syntax_err(msg: &str) -> StructuredError {
    StructuredError::new(
        "E_SCRIPT_SYNTAX",
        "script.source",
        msg,
        "Fix the JavaScript syntax error in the script.",
    )
}

fn runtime_err(msg: &str) -> StructuredError {
    StructuredError::new(
        "E_SCRIPT_RUNTIME",
        "script.runtime",
        msg,
        "Check variable names, types, and function calls in the script.",
    )
}
