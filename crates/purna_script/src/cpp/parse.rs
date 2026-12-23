//! Lexer, syntax tree and recursive-descent parser for the C++ subset used by Purna game scripts.
use std::collections::{HashMap, HashSet};

pub type PResult<T> = Result<T, (usize, String)>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum T {
    Ident,
    Num,
    Str,
    Char,
    Op,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub t: T,
    pub s: String,
    pub line: usize,
    /// No whitespace between this token and the previous one (used to rebuild `>>`).
    pub adj: bool,
}

fn err<X>(line: usize, msg: impl Into<String>) -> PResult<X> {
    Err((line, msg.into()))
}

const OPS: &[&str] = &[
    "...", "<<=", "->", "::", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<",
    "==", "!=", "<=", ">=", "&&", "||",
];

fn luau_escape(raw: &str, quote: char) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\'') => out.push('\''),
                Some('?') => out.push('?'),
                Some('"') => out.push_str("\\\""),
                Some(n) => {
                    out.push('\\');
                    out.push(n);
                }
                None => out.push_str("\\\\"),
            }
        } else if c == '"' && quote == '\'' {
            out.push_str("\\\"");
        } else {
            out.push(c);
        }
    }
    out
}

pub fn lex(src: &str) -> PResult<Vec<Tok>> {
    lex_from(src, 1)
}

fn lex_from(src: &str, first_line: usize) -> PResult<Vec<Tok>> {
    let b: Vec<char> = src.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let (mut i, mut line) = (0usize, first_line);
    let mut line_start = true;
    let mut space = true;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
            i += 1;
            line_start = true;
            space = true;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            space = true;
            continue;
        }
        if c == '#' && line_start {
            // Preprocessor: only `#define NAME value` has an effect; the rest is ignored.
            let begin = line;
            let mut text = String::new();
            while i < b.len() && b[i] != '\n' {
                if b[i] == '\\' && b.get(i + 1) == Some(&'\n') {
                    line += 1;
                    i += 2;
                    text.push(' ');
                    continue;
                }
                text.push(b[i]);
                i += 1;
            }
            let body = text[1..].trim_start();
            if let Some(rest) = body.strip_prefix("define") {
                let rest = rest.trim_start();
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if name.is_empty() {
                    return err(begin, "#define needs a name");
                }
                let value = &rest[name.len()..];
                if value.starts_with('(') {
                    return err(
                        begin,
                        "function-like macros are not supported; use a function or constexpr",
                    );
                }
                let mut value_toks = lex_from(value, begin)?;
                value_toks.pop(); // Eof
                if value_toks.is_empty() {
                    value_toks.push(Tok {
                        t: T::Ident,
                        s: "true".into(),
                        line: begin,
                        adj: false,
                    });
                }
                let mk = |t, s: &str| Tok {
                    t,
                    s: s.into(),
                    line: begin,
                    adj: false,
                };
                out.push(mk(T::Ident, "constexpr"));
                out.push(mk(T::Ident, "auto"));
                out.push(mk(T::Ident, &name));
                out.push(mk(T::Op, "="));
                out.extend(value_toks);
                out.push(mk(T::Op, ";"));
            }
            continue;
        }
        line_start = false;
        let adj = !space;
        space = false;
        let push = |out: &mut Vec<Tok>, t, s: String, line| out.push(Tok { t, s, line, adj });
        if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && b.get(i + 1) == Some(&'*') {
            let start = line;
            i += 2;
            loop {
                if i + 1 >= b.len() {
                    return err(start, "unclosed block comment /*");
                }
                if b[i] == '*' && b[i + 1] == '/' {
                    i += 2;
                    break;
                }
                if b[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            space = true;
            continue;
        }
        // Raw string literal R"delim( ... )delim"
        if c == 'R' && b.get(i + 1) == Some(&'"') {
            let mut j = i + 2;
            let mut delim = String::new();
            while j < b.len() && b[j] != '(' {
                delim.push(b[j]);
                j += 1;
            }
            let close: Vec<char> = format!("){delim}\"").chars().collect();
            let start = line;
            let body_start = j + 1;
            let mut k = body_start;
            while k + close.len() <= b.len() && b[k..k + close.len()] != close[..] {
                k += 1;
            }
            if k + close.len() > b.len() {
                return err(start, "unterminated raw string literal");
            }
            let mut s = String::new();
            for &ch in &b[body_start..k] {
                match ch {
                    '\n' => {
                        line += 1;
                        s.push_str("\\n")
                    }
                    '\\' => s.push_str("\\\\"),
                    '"' => s.push_str("\\\""),
                    '\r' => {}
                    _ => s.push(ch),
                }
            }
            push(&mut out, T::Str, s, start);
            i = k + close.len();
            continue;
        }
        if c == '"' || c == '\'' {
            let start = line;
            let mut j = i + 1;
            let mut raw = String::new();
            loop {
                match b.get(j) {
                    None | Some('\n') => {
                        return err(
                            start,
                            if c == '"' {
                                "unterminated string literal"
                            } else {
                                "unterminated character literal"
                            },
                        )
                    }
                    Some('\\') => {
                        raw.push('\\');
                        if let Some(n) = b.get(j + 1) {
                            raw.push(*n);
                        }
                        j += 2;
                    }
                    Some(&q) if q == c => break,
                    Some(&x) => {
                        raw.push(x);
                        j += 1;
                    }
                }
            }
            i = j + 1;
            let kind = if c == '"' { T::Str } else { T::Char };
            push(&mut out, kind, luau_escape(&raw, c), start);
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut j = i;
            let mut s = String::new();
            let hex = c == '0' && matches!(b.get(i + 1), Some('x' | 'X' | 'b' | 'B'));
            while j < b.len() {
                let ch = b[j];
                let prev_exp =
                    !hex && matches!(s.chars().last(), Some('e' | 'E')) && matches!(ch, '+' | '-');
                if ch.is_ascii_alphanumeric() || ch == '.' || prev_exp {
                    s.push(ch);
                } else if ch == '\'' && b.get(j + 1).is_some_and(|d| d.is_ascii_alphanumeric()) {
                    j += 1;
                    continue;
                } else {
                    break;
                }
                j += 1;
            }
            i = j;
            let suffixes: &[char] = if hex {
                &['u', 'U', 'l', 'L']
            } else {
                &['f', 'F', 'u', 'U', 'l', 'L', 'z']
            };
            while s.len() > 1 && s.ends_with(suffixes) {
                s.pop();
            }
            if !hex {
                if s.starts_with('.') {
                    s.insert(0, '0');
                }
                if s.ends_with('.') {
                    s.push('0');
                }
            }
            push(&mut out, T::Num, s, line);
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < b.len() && (b[j].is_alphanumeric() || b[j] == '_') {
                j += 1;
            }
            let word: String = b[i..j].iter().collect();
            // Encoding prefixes: L"..", u8"..", u".." are plain strings here.
            if matches!(word.as_str(), "L" | "u" | "U" | "u8") && matches!(b.get(j), Some('"')) {
                i = j;
                continue;
            }
            i = j;
            push(&mut out, T::Ident, word, line);
            continue;
        }
        let rest: String = b[i..(i + 3).min(b.len())].iter().collect();
        let op = OPS
            .iter()
            .find(|o| rest.starts_with(**o))
            .map(|o| o.to_string())
            .unwrap_or_else(|| c.to_string());
        if !"+-*/%=<>!&|^~?:;,.(){}[]".contains(op.chars().next().unwrap()) {
            return err(line, format!("unexpected character '{c}'"));
        }
        i += op.chars().count();
        push(&mut out, T::Op, op, line);
    }
    out.push(Tok {
        t: T::Eof,
        s: String::new(),
        line,
        adj: false,
    });
    Ok(out)
}

// ---------------------------------------------------------------------------------------
// Syntax tree
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Ty {
    pub name: String,
    pub args: Vec<Ty>,
    pub ptr: bool,
    pub reference: bool,
    pub konst: bool,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub ty: Ty,
    pub name: String,
    pub def: Option<E>,
}

#[derive(Clone, Debug)]
pub enum E {
    Num(String),
    Str(String),
    Bool(bool),
    Nil,
    This,
    Id(String),
    Scope(Box<E>, String),
    Mem(Box<E>, String),
    Idx(Box<E>, Box<E>),
    Call(Box<E>, Vec<E>),
    Un(&'static str, Box<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Asg(&'static str, Box<E>, Box<E>),
    Inc(Box<E>, i8, bool),
    Cond(Box<E>, Box<E>, Box<E>),
    Cast(Ty, Box<E>),
    Lambda(Vec<Param>, Vec<Stmt>),
    List(Vec<E>),
    Ctor(Ty, Vec<E>),
}

#[derive(Clone, Debug)]
pub enum Init {
    None,
    Eq(E),
    Ctor(Vec<E>),
    Brace(Vec<E>),
}

#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub init: Init,
    /// `Some(size)` for `T name[size]`; `Some(None)` for `T name[]`.
    pub arr: Option<Option<E>>,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub labels: Vec<E>,
    pub default: bool,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub line: usize,
    pub s: S,
}

#[derive(Clone, Debug)]
pub enum S {
    Decl(Ty, Vec<Var>, bool),
    Expr(E),
    Block(Vec<Stmt>),
    If(E, Box<Stmt>, Option<Box<Stmt>>),
    While(E, Box<Stmt>),
    DoWhile(Box<Stmt>, E),
    For(Option<Box<Stmt>>, Option<E>, Option<E>, Box<Stmt>),
    Each(Ty, Vec<String>, E, Box<Stmt>),
    Switch(E, Vec<Case>),
    Return(Option<E>),
    Break,
    Continue,
    Try(Vec<Stmt>, Option<String>, Vec<Stmt>),
    Throw(E),
    Empty,
}

#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub qual: Option<String>,
    pub ret: Ty,
    pub params: Vec<Param>,
    pub body: Option<Vec<Stmt>>,
    pub line: usize,
    pub is_static: bool,
}

#[derive(Clone, Debug)]
pub struct Ctor {
    pub params: Vec<Param>,
    pub inits: Vec<(String, Vec<E>)>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub ty: Ty,
    pub name: String,
    pub init: Init,
    pub is_static: bool,
    pub arr: Option<Option<E>>,
}

#[derive(Clone, Debug, Default)]
pub struct Class {
    pub name: String,
    pub base: Option<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Func>,
    pub ctors: Vec<Ctor>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct EnumDef {
    pub name: Option<String>,
    pub items: Vec<(String, Option<E>)>,
}

#[derive(Clone, Debug)]
pub enum Item {
    Func(Func),
    Class(Class),
    Enum(EnumDef),
    Global(Stmt),
}

#[derive(Default)]
pub struct Unit {
    pub items: Vec<Item>,
    pub namespaces: HashSet<String>,
}

// ---------------------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------------------

const BUILTIN: &[&str] = &[
    "int", "float", "double", "bool", "char", "void", "long", "short", "unsigned", "signed",
    "auto", "size_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t",
    "uint64_t", "wchar_t", "char16_t", "char32_t",
];
const QUALS: &[&str] = &[
    "const",
    "static",
    "constexpr",
    "inline",
    "volatile",
    "mutable",
    "extern",
    "register",
    "virtual",
    "typename",
    "explicit",
    "friend",
    "thread_local",
    "consteval",
];
const STMT_KW: &[&str] = &[
    "if",
    "else",
    "while",
    "do",
    "for",
    "switch",
    "case",
    "default",
    "return",
    "break",
    "continue",
    "try",
    "catch",
    "throw",
    "new",
    "delete",
    "this",
    "true",
    "false",
    "nullptr",
    "NULL",
    "sizeof",
    "goto",
    "template",
    "operator",
    "namespace",
    "using",
    "typedef",
    "class",
    "struct",
    "enum",
];

pub struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    aliases: HashMap<String, Ty>,
    unit: Unit,
    outside: Vec<Func>,
}

pub fn parse(toks: Vec<Tok>) -> PResult<Unit> {
    let mut p = Parser {
        toks,
        pos: 0,
        aliases: HashMap::new(),
        unit: Unit::default(),
        outside: Vec::new(),
    };
    p.top_level(false)?;
    // Attach `Type Class::method(...) {}` definitions to their classes.
    for f in std::mem::take(&mut p.outside) {
        let q = f.qual.clone().unwrap();
        let line = f.line;
        let Some(Item::Class(c)) = p
            .unit
            .items
            .iter_mut()
            .find(|i| matches!(i, Item::Class(c) if c.name == q))
        else {
            return err(line, format!("definition of unknown class '{q}'"));
        };
        if f.name == q {
            c.ctors.push(Ctor {
                params: f.params,
                inits: Vec::new(),
                body: f.body.unwrap_or_default(),
                line,
            });
        } else if let Some(m) = c.methods.iter_mut().find(|m| m.name == f.name) {
            m.body = f.body;
            m.params = f.params;
        } else {
            c.methods.push(f);
        }
    }
    Ok(p.unit)
}

impl Parser {
    fn cur(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)]
    }
    fn peek(&self, n: usize) -> &Tok {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)]
    }
    fn line(&self) -> usize {
        self.cur().line
    }
    fn is(&self, s: &str) -> bool {
        let t = self.cur();
        matches!(t.t, T::Op | T::Ident) && t.s == s
    }
    fn is_at(&self, n: usize, s: &str) -> bool {
        let t = self.peek(n);
        matches!(t.t, T::Op | T::Ident) && t.s == s
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.is(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn found(&self) -> String {
        let t = self.cur();
        if t.t == T::Eof {
            "end of file".into()
        } else {
            format!("'{}'", t.s)
        }
    }
    fn expect(&mut self, s: &str) -> PResult<()> {
        if self.eat(s) {
            Ok(())
        } else {
            err(
                self.line(),
                format!("expected '{s}' but found {}", self.found()),
            )
        }
    }
    fn ident(&mut self) -> PResult<String> {
        let t = self.cur().clone();
        if t.t == T::Ident {
            self.pos += 1;
            Ok(t.s)
        } else {
            err(
                t.line,
                format!("expected a name but found {}", self.found()),
            )
        }
    }
    fn skip_balanced(&mut self, open: &str, close: &str) -> PResult<()> {
        let line = self.line();
        let mut depth = 0;
        loop {
            if self.cur().t == T::Eof {
                return err(line, format!("unclosed '{open}'"));
            }
            if self.is(open) {
                depth += 1;
            } else if self.is(close) {
                depth -= 1;
                if depth == 0 {
                    self.pos += 1;
                    return Ok(());
                }
            }
            self.pos += 1;
        }
    }
    fn skip_to_semicolon(&mut self) {
        while self.cur().t != T::Eof && !self.is(";") {
            if self.is("{") {
                let _ = self.skip_balanced("{", "}");
                continue;
            }
            self.pos += 1;
        }
        self.eat(";");
    }

    // ---- types ----
    fn type_args(&mut self) -> Option<Vec<Ty>> {
        // at '<'
        if !self.eat("<") {
            return None;
        }
        let mut args = Vec::new();
        if self.eat(">") {
            return Some(args);
        }
        loop {
            if self.cur().t == T::Num {
                self.pos += 1;
                args.push(Ty {
                    name: "int".into(),
                    ..Ty::default()
                });
            } else {
                args.push(self.try_type()?);
                // function signature inside std::function<R(Args)>
                if self.is("(") {
                    self.skip_balanced("(", ")").ok()?;
                }
            }
            if self.eat(",") {
                continue;
            }
            if self.eat(">") {
                return Some(args);
            }
            return None;
        }
    }

    pub fn try_type(&mut self) -> Option<Ty> {
        let save = self.pos;
        let mut ty = Ty::default();
        let mut words: Vec<String> = Vec::new();
        let mut name: Option<String> = None;
        loop {
            let t = self.cur().clone();
            if t.t != T::Ident {
                break;
            }
            if QUALS.contains(&t.s.as_str()) {
                if t.s == "const" {
                    ty.konst = true;
                }
                self.pos += 1;
                continue;
            }
            if matches!(t.s.as_str(), "struct" | "class" | "enum") && name.is_none() {
                self.pos += 1;
                continue;
            }
            if BUILTIN.contains(&t.s.as_str()) && name.is_none() {
                words.push(t.s);
                self.pos += 1;
                continue;
            }
            if name.is_none() && words.is_empty() && !STMT_KW.contains(&t.s.as_str()) {
                // Qualified name: a::b::c<...>
                let mut last = t.s.clone();
                self.pos += 1;
                loop {
                    if self.is("<") {
                        let before = self.pos;
                        match self.type_args() {
                            Some(a) => ty.args = a,
                            None => {
                                self.pos = before;
                                break;
                            }
                        }
                    }
                    if self.is("::") && self.peek(1).t == T::Ident {
                        self.pos += 1;
                        last = self.cur().s.clone();
                        self.pos += 1;
                        continue;
                    }
                    break;
                }
                name = Some(last);
                continue;
            }
            break;
        }
        let base = match (name, words.is_empty()) {
            (Some(n), true) => n,
            (None, false) => {
                let w = words.join(" ");
                if w.contains("double") || w.contains("float") {
                    "double".to_string()
                } else if w == "bool" {
                    "bool".into()
                } else if w == "void" {
                    "void".into()
                } else if w == "auto" {
                    "auto".into()
                } else if w.contains("char") && !w.contains("unsigned") && !w.contains("signed") {
                    "char".into()
                } else {
                    "int".into()
                }
            }
            _ => {
                self.pos = save;
                return None;
            }
        };
        ty.name = base;
        loop {
            if self.eat("*") {
                ty.ptr = true;
            } else if self.eat("&") || self.eat("&&") {
                ty.reference = true;
            } else if self.is("const") {
                self.pos += 1;
            } else {
                break;
            }
        }
        if let Some(alias) = self.aliases.get(&ty.name) {
            let mut a = alias.clone();
            a.ptr |= ty.ptr;
            a.reference |= ty.reference;
            return Some(a);
        }
        Some(ty)
    }

    // ---- items ----
    fn top_level(&mut self, in_ns: bool) -> PResult<()> {
        while self.cur().t != T::Eof {
            if in_ns && self.is("}") {
                return Ok(());
            }
            self.item()?;
        }
        if in_ns {
            return err(self.line(), "unclosed 'namespace'");
        }
        Ok(())
    }

    fn item(&mut self) -> PResult<()> {
        let line = self.line();
        if self.eat(";") {
            return Ok(());
        }
        if self.is("template") {
            return err(line, "templates are not supported in game scripts");
        }
        if self.is("using") || self.is("typedef") {
            return self.alias();
        }
        if self.is("namespace") {
            self.pos += 1;
            if self.cur().t == T::Ident {
                let n = self.ident()?;
                self.unit.namespaces.insert(n);
            }
            self.expect("{")?;
            self.top_level(true)?;
            self.expect("}")?;
            return Ok(());
        }
        if self.is("extern") && self.peek(1).t == T::Str {
            self.pos += 2;
            if self.eat("{") {
                self.top_level(true)?;
                self.expect("}")?;
            }
            return Ok(());
        }
        if (self.is("struct") || self.is("class"))
            && self.peek(1).t == T::Ident
            && (self.is_at(2, "{") || self.is_at(2, ":") || self.is_at(2, "final"))
        {
            let class = self.class_def()?;
            self.expect(";")?;
            self.unit.items.push(Item::Class(class));
            return Ok(());
        }
        if self.is("enum") {
            let e = self.enum_def()?;
            self.unit.items.push(Item::Enum(e));
            return Ok(());
        }
        if self.is("static_assert") {
            self.skip_to_semicolon();
            return Ok(());
        }
        // function or global variable
        let is_static = self.is("static");
        let Some(ty) = self.try_type() else {
            return err(
                line,
                format!("expected a declaration but found {}", self.found()),
            );
        };
        let (name, qual) = self.declarator_name()?;
        if self.is("(") {
            let f = self.function_rest(ty, name, qual, line, is_static)?;
            if f.qual.is_some() {
                self.outside.push(f);
            } else {
                self.unit.items.push(Item::Func(f));
            }
            return Ok(());
        }
        let vars = self.var_list(name)?;
        self.expect(";")?;
        if let Some(q) = qual {
            // `int Counter::count = 0;` defines a static member declared inside the class.
            for v in vars {
                let Some(Item::Class(c)) = self
                    .unit
                    .items
                    .iter_mut()
                    .find(|i| matches!(i, Item::Class(c) if c.name == q))
                else {
                    return err(line, format!("definition of unknown class '{q}'"));
                };
                match c.fields.iter_mut().find(|f| f.name == v.name) {
                    Some(f) => f.init = v.init,
                    None => return err(line, format!("'{}' is not a member of '{q}'", v.name)),
                }
            }
            return Ok(());
        }
        self.unit.items.push(Item::Global(Stmt {
            line,
            s: S::Decl(ty, vars, is_static),
        }));
        Ok(())
    }

    fn alias(&mut self) -> PResult<()> {
        let line = self.line();
        if self.eat("typedef") {
            let Some(ty) = self.try_type() else {
                return err(line, "bad typedef");
            };
            let name = self.ident()?;
            self.aliases.insert(name, ty);
            self.expect(";")?;
            return Ok(());
        }
        self.pos += 1; // using
        if self.eat("namespace") {
            self.skip_to_semicolon();
            return Ok(());
        }
        if self.cur().t == T::Ident && self.is_at(1, "=") {
            let name = self.ident()?;
            self.pos += 1;
            let Some(ty) = self.try_type() else {
                return err(line, "bad type alias");
            };
            self.aliases.insert(name, ty);
        }
        self.skip_to_semicolon();
        Ok(())
    }

    fn declarator_name(&mut self) -> PResult<(String, Option<String>)> {
        let line = self.line();
        let no_ops = "operator overloading is not supported in game scripts";
        if self.is("operator") {
            return err(line, no_ops);
        }
        let mut name = self.ident()?;
        let mut qual = None;
        while self.is("::") {
            self.pos += 1;
            if self.is("operator") {
                return err(line, no_ops);
            }
            if self.eat("~") {
                let n = self.ident()?;
                return Ok((format!("~{n}"), Some(name)));
            }
            let next = self.ident()?;
            qual = Some(name.clone());
            name = next;
        }
        Ok((name, qual))
    }

    fn params(&mut self) -> PResult<Vec<Param>> {
        self.expect("(")?;
        let mut out = Vec::new();
        if self.eat(")") {
            return Ok(out);
        }
        loop {
            if !self.eat("...") {
                let Some(ty) = self.try_type() else {
                    return err(
                        self.line(),
                        format!("expected a parameter type but found {}", self.found()),
                    );
                };
                if ty.name == "void" && !ty.ptr && self.is(")") && out.is_empty() {
                    self.pos += 1;
                    return Ok(out);
                }
                let name = if self.cur().t == T::Ident {
                    self.ident()?
                } else {
                    format!("_p{}", out.len())
                };
                while self.eat("[") {
                    while !self.is("]") && self.cur().t != T::Eof {
                        self.pos += 1;
                    }
                    self.expect("]")?;
                }
                let def = if self.eat("=") {
                    Some(self.assign()?)
                } else {
                    None
                };
                out.push(Param { ty, name, def });
            }
            if self.eat(",") {
                continue;
            }
            self.expect(")")?;
            return Ok(out);
        }
    }

    fn function_rest(
        &mut self,
        ret: Ty,
        name: String,
        qual: Option<String>,
        line: usize,
        is_static: bool,
    ) -> PResult<Func> {
        let params = self.params()?;
        while self.cur().t == T::Ident
            && matches!(
                self.cur().s.as_str(),
                "const" | "override" | "final" | "noexcept"
            )
        {
            self.pos += 1;
        }
        if self.eat("->") {
            self.try_type();
        }
        let body = if self.is("{") {
            Some(self.block()?)
        } else if self.eat("=") {
            self.skip_to_semicolon();
            None
        } else {
            self.expect(";")?;
            None
        };
        Ok(Func {
            name,
            qual,
            ret,
            params,
            body,
            line,
            is_static,
        })
    }

    fn enum_def(&mut self) -> PResult<EnumDef> {
        self.pos += 1;
        if self.is("class") || self.is("struct") {
            self.pos += 1;
        }
        let name = if self.cur().t == T::Ident {
            Some(self.ident()?)
        } else {
            None
        };
        if self.eat(":") {
            self.try_type();
        }
        self.expect("{")?;
        let mut items = Vec::new();
        while !self.is("}") {
            let n = self.ident()?;
            let v = if self.eat("=") {
                Some(self.assign()?)
            } else {
                None
            };
            items.push((n, v));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        self.expect(";")?;
        Ok(EnumDef { name, items })
    }

    fn class_def(&mut self) -> PResult<Class> {
        let line = self.line();
        self.pos += 1;
        let name = self.ident()?;
        self.eat("final");
        let mut base = None;
        if self.eat(":") {
            loop {
                while matches!(
                    self.cur().s.as_str(),
                    "public" | "private" | "protected" | "virtual"
                ) {
                    self.pos += 1;
                }
                let Some(t) = self.try_type() else {
                    return err(self.line(), "expected a base class name");
                };
                if base.is_some() {
                    return err(line, "multiple inheritance is not supported");
                }
                base = Some(t.name);
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect("{")?;
        let mut c = Class {
            name: name.clone(),
            base,
            line,
            ..Class::default()
        };
        while !self.is("}") {
            if self.cur().t == T::Eof {
                return err(line, format!("unclosed class '{name}'"));
            }
            self.member(&mut c)?;
        }
        self.expect("}")?;
        Ok(c)
    }

    fn member(&mut self, c: &mut Class) -> PResult<()> {
        let line = self.line();
        if matches!(self.cur().s.as_str(), "public" | "private" | "protected") && self.is_at(1, ":")
        {
            self.pos += 2;
            return Ok(());
        }
        if self.eat(";") {
            return Ok(());
        }
        if self.is("using") || self.is("typedef") {
            return self.alias();
        }
        if self.is("friend") || self.is("static_assert") {
            self.skip_to_semicolon();
            return Ok(());
        }
        if self.is("template") {
            return err(line, "templates are not supported in game scripts");
        }
        if self.is("enum") {
            let e = self.enum_def()?;
            self.unit.items.push(Item::Enum(e));
            return Ok(());
        }
        if (self.is("struct") || self.is("class")) && self.peek(1).t == T::Ident {
            let inner = self.class_def()?;
            self.expect(";")?;
            self.unit.items.push(Item::Class(inner));
            return Ok(());
        }
        let mut is_static = false;
        while self.cur().t == T::Ident
            && QUALS.contains(&self.cur().s.as_str())
            && !matches!(self.cur().s.as_str(), "const" | "constexpr")
        {
            if self.is("static") {
                is_static = true;
            }
            self.pos += 1;
        }
        // constructor
        if self.cur().t == T::Ident && self.cur().s == c.name && self.is_at(1, "(") {
            self.pos += 1;
            let params = self.params()?;
            let mut inits = Vec::new();
            if self.eat(":") {
                loop {
                    let n = self.ident()?;
                    let open = if self.is("{") { "{" } else { "(" };
                    let close = if open == "{" { "}" } else { ")" };
                    self.expect(open)?;
                    let args = self.args(close)?;
                    inits.push((n, args));
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            if self.eat("=") {
                self.skip_to_semicolon();
                if !c.ctors.iter().any(|k| k.params.is_empty()) {
                    c.ctors.push(Ctor {
                        params: Vec::new(),
                        inits: Vec::new(),
                        body: Vec::new(),
                        line,
                    });
                }
                return Ok(());
            }
            let body = if self.is("{") {
                self.block()?
            } else {
                self.expect(";")?;
                Vec::new()
            };
            c.ctors.push(Ctor {
                params,
                inits,
                body,
                line,
            });
            return Ok(());
        }
        // destructor
        if self.is("~") {
            self.pos += 1;
            self.ident()?;
            self.expect("(")?;
            self.expect(")")?;
            while self.cur().t == T::Ident
                && matches!(self.cur().s.as_str(), "override" | "noexcept" | "final")
            {
                self.pos += 1;
            }
            if self.is("{") {
                self.skip_balanced("{", "}")?;
            } else {
                self.skip_to_semicolon();
            }
            return Ok(());
        }
        let Some(ty) = self.try_type() else {
            return err(
                line,
                format!("expected a member declaration but found {}", self.found()),
            );
        };
        let (name, _) = self.declarator_name()?;
        if self.is("(") {
            let f = self.function_rest(ty, name, None, line, is_static)?;
            c.methods.push(f);
            return Ok(());
        }
        let vars = self.var_list(name)?;
        self.expect(";")?;
        for v in vars {
            c.fields.push(Field {
                ty: ty.clone(),
                name: v.name,
                init: v.init,
                is_static,
                arr: v.arr,
            });
        }
        Ok(())
    }

    /// `name [= init] , name2 ...` after the first name has been read.
    fn var_list(&mut self, first: String) -> PResult<Vec<Var>> {
        let mut vars = Vec::new();
        let mut name = first;
        loop {
            let mut arr = None;
            if self.eat("[") {
                if self.eat("]") {
                    arr = Some(None);
                } else {
                    let size = self.assign()?;
                    self.expect("]")?;
                    arr = Some(Some(size));
                }
                if self.is("[") {
                    return err(self.line(), "multi-dimensional arrays are not supported");
                }
            }
            let init = if self.eat("=") {
                if self.eat("{") {
                    Init::Brace(self.args("}")?)
                } else {
                    Init::Eq(self.assign()?)
                }
            } else if self.eat("(") {
                Init::Ctor(self.args(")")?)
            } else if self.eat("{") {
                Init::Brace(self.args("}")?)
            } else {
                Init::None
            };
            vars.push(Var { name, init, arr });
            if self.eat(",") {
                while self.eat("*") || self.eat("&") {}
                name = self.ident()?;
                continue;
            }
            return Ok(vars);
        }
    }

    // ---- statements ----
    pub fn block(&mut self) -> PResult<Vec<Stmt>> {
        let line = self.line();
        self.expect("{")?;
        let mut out = Vec::new();
        while !self.is("}") {
            if self.cur().t == T::Eof {
                return err(line, "unclosed '{'");
            }
            out.push(self.stmt()?);
        }
        self.pos += 1;
        Ok(out)
    }

    fn looks_like_decl(&mut self) -> bool {
        let t = self.cur().clone();
        if t.t != T::Ident || STMT_KW.contains(&t.s.as_str()) {
            return false;
        }
        let save = self.pos;
        let ok = self.try_type().is_some()
            && self.cur().t == T::Ident
            && !STMT_KW.contains(&self.cur().s.as_str())
            && self.peek(1).t == T::Op
            && matches!(self.peek(1).s.as_str(), "=" | ";" | "(" | "{" | "[" | ",");
        self.pos = save;
        ok
    }

    pub fn stmt(&mut self) -> PResult<Stmt> {
        let line = self.line();
        let s = self.stmt_kind()?;
        Ok(Stmt { line, s })
    }

    fn sub(&mut self) -> PResult<Box<Stmt>> {
        Ok(Box::new(self.stmt()?))
    }

    fn stmt_kind(&mut self) -> PResult<S> {
        let line = self.line();
        if self.is("{") {
            return Ok(S::Block(self.block()?));
        }
        if self.eat(";") {
            return Ok(S::Empty);
        }
        if self.cur().t == T::Ident {
            match self.cur().s.clone().as_str() {
                "if" => {
                    self.pos += 1;
                    self.eat("constexpr");
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    let then = self.sub()?;
                    let other = if self.eat("else") {
                        Some(self.sub()?)
                    } else {
                        None
                    };
                    return Ok(S::If(c, then, other));
                }
                "while" => {
                    self.pos += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    return Ok(S::While(c, self.sub()?));
                }
                "do" => {
                    self.pos += 1;
                    let body = self.sub()?;
                    self.expect("while")?;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    self.expect(";")?;
                    return Ok(S::DoWhile(body, c));
                }
                "for" => return self.for_stmt(),
                "switch" => return self.switch_stmt(),
                "return" => {
                    self.pos += 1;
                    let v = if self.is(";") {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.expect(";")?;
                    return Ok(S::Return(v));
                }
                "break" => {
                    self.pos += 1;
                    self.expect(";")?;
                    return Ok(S::Break);
                }
                "continue" => {
                    self.pos += 1;
                    self.expect(";")?;
                    return Ok(S::Continue);
                }
                "goto" => return err(line, "goto is not supported"),
                "throw" => {
                    self.pos += 1;
                    let v = self.expr()?;
                    self.expect(";")?;
                    return Ok(S::Throw(v));
                }
                "try" => {
                    self.pos += 1;
                    let body = self.block()?;
                    self.expect("catch")?;
                    self.expect("(")?;
                    let mut var = None;
                    if !self.eat("...") {
                        self.try_type();
                        if self.cur().t == T::Ident {
                            var = Some(self.ident()?);
                        }
                    }
                    self.expect(")")?;
                    let handler = self.block()?;
                    return Ok(S::Try(body, var, handler));
                }
                "using" | "typedef" => {
                    self.alias()?;
                    return Ok(S::Empty);
                }
                "static_assert" => {
                    self.skip_to_semicolon();
                    return Ok(S::Empty);
                }
                "delete" => {
                    self.pos += 1;
                    if self.eat("[") {
                        self.expect("]")?;
                    }
                    let e = self.unary()?;
                    self.expect(";")?;
                    return Ok(S::Expr(E::Call(
                        Box::new(E::Id("__delete".into())),
                        vec![e],
                    )));
                }
                "struct" | "class" | "enum" => {
                    return err(
                        line,
                        "declare classes and enums at file scope, outside of functions",
                    )
                }
                _ => {}
            }
        }
        if self.looks_like_decl() {
            let is_static = self.is("static");
            let ty = self.try_type().unwrap();
            let name = self.ident()?;
            let vars = self.var_list(name)?;
            self.expect(";")?;
            return Ok(S::Decl(ty, vars, is_static));
        }
        let e = self.expr()?;
        self.expect(";")?;
        Ok(S::Expr(e))
    }

    fn for_stmt(&mut self) -> PResult<S> {
        self.pos += 1;
        self.expect("(")?;
        // range-for?
        let save = self.pos;
        if let Some(ty) = self.try_type() {
            let mut names = Vec::new();
            let mut ok = false;
            if self.eat("[") {
                loop {
                    names.push(self.ident()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                ok = self.eat("]");
            } else if self.cur().t == T::Ident {
                names.push(self.ident()?);
                ok = true;
            }
            if ok && self.eat(":") {
                let iter = self.expr()?;
                self.expect(")")?;
                let body = self.sub()?;
                return Ok(S::Each(ty, names, iter, body));
            }
        }
        self.pos = save;
        let init = if self.eat(";") {
            None
        } else {
            Some(self.sub()?)
        };
        let cond = if self.is(";") {
            None
        } else {
            Some(self.expr()?)
        };
        self.expect(";")?;
        let step = if self.is(")") {
            None
        } else {
            Some(self.expr()?)
        };
        self.expect(")")?;
        let body = self.sub()?;
        Ok(S::For(init, cond, step, body))
    }

    fn switch_stmt(&mut self) -> PResult<S> {
        self.pos += 1;
        self.expect("(")?;
        let e = self.expr()?;
        self.expect(")")?;
        let open = self.line();
        self.expect("{")?;
        let mut cases: Vec<Case> = Vec::new();
        while !self.is("}") {
            if self.cur().t == T::Eof {
                return err(open, "unclosed switch");
            }
            if self.eat("case") {
                let v = self.ternary()?;
                self.expect(":")?;
                cases.push(Case {
                    labels: vec![v],
                    default: false,
                    body: Vec::new(),
                });
            } else if self.eat("default") {
                self.expect(":")?;
                cases.push(Case {
                    labels: Vec::new(),
                    default: true,
                    body: Vec::new(),
                });
            } else {
                let s = self.stmt()?;
                match cases.last_mut() {
                    Some(c) => c.body.push(s),
                    None => return err(s.line, "statement before the first 'case'"),
                }
            }
        }
        self.pos += 1;
        Ok(S::Switch(e, cases))
    }

    // ---- expressions ----
    pub fn args(&mut self, close: &str) -> PResult<Vec<E>> {
        let mut out = Vec::new();
        if self.eat(close) {
            return Ok(out);
        }
        loop {
            out.push(self.assign()?);
            if self.eat(",") {
                if self.eat(close) {
                    return Ok(out);
                }
                continue;
            }
            self.expect(close)?;
            return Ok(out);
        }
    }

    pub fn expr(&mut self) -> PResult<E> {
        let mut e = self.assign()?;
        // comma operator (for-loop steps)
        while self.eat(",") {
            let r = self.assign()?;
            e = E::Bin(",", Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn assign(&mut self) -> PResult<E> {
        let l = self.ternary()?;
        let t = self.cur().clone();
        if t.t == T::Op {
            let op: Option<&'static str> = match t.s.as_str() {
                "=" => Some("="),
                "+=" => Some("+="),
                "-=" => Some("-="),
                "*=" => Some("*="),
                "/=" => Some("/="),
                "%=" => Some("%="),
                "&=" => Some("&="),
                "|=" => Some("|="),
                "^=" => Some("^="),
                "<<=" => Some("<<="),
                _ => None,
            };
            if let Some(op) = op {
                self.pos += 1;
                let r = self.assign()?;
                return Ok(E::Asg(op, Box::new(l), Box::new(r)));
            }
        }
        Ok(l)
    }

    fn ternary(&mut self) -> PResult<E> {
        let c = self.binary(0)?;
        if self.eat("?") {
            let a = self.assign()?;
            self.expect(":")?;
            let b = self.assign()?;
            return Ok(E::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }

    fn bin_op(&self) -> Option<(&'static str, u8, usize)> {
        let t = self.cur();
        if t.t != T::Op {
            return None;
        }
        Some(match t.s.as_str() {
            "||" => ("||", 1, 1),
            "&&" => ("&&", 2, 1),
            "|" => ("|", 3, 1),
            "^" => ("^", 4, 1),
            "&" => ("&", 5, 1),
            "==" => ("==", 6, 1),
            "!=" => ("!=", 6, 1),
            "<" => ("<", 7, 1),
            "<=" => ("<=", 7, 1),
            ">=" => (">=", 7, 1),
            ">" => {
                let n = self.peek(1);
                if n.s == ">" && n.adj && n.t == T::Op {
                    (">>", 8, 2)
                } else {
                    (">", 7, 1)
                }
            }
            "<<" => ("<<", 8, 1),
            "+" => ("+", 9, 1),
            "-" => ("-", 9, 1),
            "*" => ("*", 10, 1),
            "/" => ("/", 10, 1),
            "%" => ("%", 10, 1),
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> PResult<E> {
        let mut l = self.unary()?;
        while let Some((op, prec, width)) = self.bin_op() {
            if prec < min.max(1) {
                break;
            }
            self.pos += width;
            let r = self.binary(prec + 1)?;
            l = E::Bin(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn unary(&mut self) -> PResult<E> {
        let t = self.cur().clone();
        if t.t == T::Op {
            let op: Option<&'static str> = match t.s.as_str() {
                "!" => Some("!"),
                "-" => Some("-"),
                "+" => Some("+"),
                "~" => Some("~"),
                "*" => Some("*"),
                "&" => Some("&"),
                _ => None,
            };
            if let Some(op) = op {
                self.pos += 1;
                let e = self.unary()?;
                return Ok(E::Un(op, Box::new(e)));
            }
            if t.s == "++" || t.s == "--" {
                self.pos += 1;
                let e = self.unary()?;
                return Ok(E::Inc(Box::new(e), if t.s == "++" { 1 } else { -1 }, true));
            }
        }
        if t.t == T::Ident && t.s == "new" {
            self.pos += 1;
            let Some(ty) = self.try_type() else {
                return err(t.line, "expected a type after 'new'");
            };
            let args = if self.eat("(") {
                self.args(")")?
            } else if self.eat("{") {
                self.args("}")?
            } else {
                Vec::new()
            };
            return Ok(E::Ctor(ty, args));
        }
        self.postfix()
    }

    fn postfix(&mut self) -> PResult<E> {
        let mut e = self.primary()?;
        loop {
            if self.eat("(") {
                let a = self.args(")")?;
                e = E::Call(Box::new(e), a);
            } else if self.eat("[") {
                let i = self.expr()?;
                self.expect("]")?;
                e = E::Idx(Box::new(e), Box::new(i));
            } else if self.is(".") || self.is("->") {
                self.pos += 1;
                if self.is("template") {
                    self.pos += 1;
                }
                let n = self.ident()?;
                e = E::Mem(Box::new(e), n);
            } else if self.is("++") || self.is("--") {
                let d = if self.cur().s == "++" { 1 } else { -1 };
                self.pos += 1;
                e = E::Inc(Box::new(e), d, false);
            } else if self.is("{") && self.brace_ctor_ok(&e) {
                self.pos += 1;
                let a = self.args("}")?;
                let name = match &e {
                    E::Id(n) | E::Scope(_, n) => n.clone(),
                    _ => unreachable!(),
                };
                e = E::Ctor(
                    Ty {
                        name,
                        ..Ty::default()
                    },
                    a,
                );
            } else {
                return Ok(e);
            }
        }
    }

    fn brace_ctor_ok(&self, e: &E) -> bool {
        // `Vector3{1,2,3}`: only capitalised type-like names written without a space.
        match e {
            E::Id(n) | E::Scope(_, n) => {
                n.chars().next().is_some_and(|c| c.is_uppercase()) && self.cur().adj
            }
            _ => false,
        }
    }

    fn primary(&mut self) -> PResult<E> {
        let t = self.cur().clone();
        match t.t {
            T::Num => {
                self.pos += 1;
                Ok(E::Num(t.s))
            }
            T::Str => {
                self.pos += 1;
                let mut s = t.s;
                while self.cur().t == T::Str {
                    s.push_str(&self.cur().s);
                    self.pos += 1;
                }
                Ok(E::Str(s))
            }
            T::Char => {
                self.pos += 1;
                Ok(E::Str(t.s))
            }
            T::Eof => err(t.line, "unexpected end of file in expression"),
            T::Op => match t.s.as_str() {
                "(" => {
                    // C-style cast to a builtin type?
                    let save = self.pos;
                    self.pos += 1;
                    if self.cur().t == T::Ident && BUILTIN.contains(&self.cur().s.as_str()) {
                        if let Some(ty) = self.try_type() {
                            if self.eat(")") {
                                let v = self.unary()?;
                                return Ok(E::Cast(ty, Box::new(v)));
                            }
                        }
                    }
                    self.pos = save + 1;
                    let e = self.expr()?;
                    self.expect(")")?;
                    Ok(e)
                }
                "{" => {
                    self.pos += 1;
                    Ok(E::List(self.args("}")?))
                }
                "[" => self.lambda(),
                "::" => {
                    self.pos += 1;
                    self.primary()
                }
                _ => err(t.line, format!("unexpected {} in expression", self.found())),
            },
            T::Ident => {
                match t.s.as_str() {
                    "true" => {
                        self.pos += 1;
                        return Ok(E::Bool(true));
                    }
                    "false" => {
                        self.pos += 1;
                        return Ok(E::Bool(false));
                    }
                    "nullptr" | "NULL" => {
                        self.pos += 1;
                        return Ok(E::Nil);
                    }
                    "this" => {
                        self.pos += 1;
                        return Ok(E::This);
                    }
                    "static_cast" | "dynamic_cast" | "reinterpret_cast" | "const_cast" => {
                        self.pos += 1;
                        self.expect("<")?;
                        let Some(ty) = self.try_type() else {
                            return err(t.line, "expected a type in cast");
                        };
                        self.expect(">")?;
                        self.expect("(")?;
                        let v = self.expr()?;
                        self.expect(")")?;
                        return Ok(E::Cast(ty, Box::new(v)));
                    }
                    "operator" => return err(t.line, "operator overloading is not supported"),
                    "template" | "typeid" | "sizeof" | "co_await" => {
                        return err(t.line, format!("'{}' is not supported", t.s))
                    }
                    _ => {}
                }
                self.pos += 1;
                let mut e = E::Id(t.s.clone());
                // Qualified names and template-ids: a::b::c, std::vector<int>{...}
                loop {
                    if self.is("::") && self.peek(1).t == T::Ident {
                        self.pos += 1;
                        let n = self.ident()?;
                        e = E::Scope(Box::new(e), n);
                        continue;
                    }
                    if self.is("<") && self.template_call_ahead() {
                        let line = self.line();
                        let Some(args) = self.type_args() else {
                            return err(line, "bad template arguments");
                        };
                        let name = match &e {
                            E::Id(n) | E::Scope(_, n) => n.clone(),
                            _ => unreachable!(),
                        };
                        let mut ty = Ty {
                            name,
                            args,
                            ..Ty::default()
                        };
                        if let Some(a) = self.aliases.get(&ty.name) {
                            ty = a.clone();
                        }
                        let a = if self.eat("(") {
                            self.args(")")?
                        } else {
                            self.expect("{")?;
                            self.args("}")?
                        };
                        return Ok(E::Ctor(ty, a));
                    }
                    break;
                }
                Ok(e)
            }
        }
    }

    /// At '<' after a name: is this `name<types>(` or `name<types>{`?
    fn template_call_ahead(&mut self) -> bool {
        let save = self.pos;
        let ok = self.type_args().is_some() && (self.is("(") || self.is("{")) && self.cur().adj;
        self.pos = save;
        ok
    }

    fn lambda(&mut self) -> PResult<E> {
        let line = self.line();
        self.skip_balanced("[", "]")?;
        let params = if self.is("(") {
            self.params()?
        } else {
            Vec::new()
        };
        while self.cur().t == T::Ident
            && matches!(self.cur().s.as_str(), "mutable" | "noexcept" | "constexpr")
        {
            self.pos += 1;
        }
        if self.eat("->") {
            self.try_type();
        }
        if !self.is("{") {
            return err(line, "expected '{' for the lambda body");
        }
        let body = self.block()?;
        Ok(E::Lambda(params, body))
    }
}
