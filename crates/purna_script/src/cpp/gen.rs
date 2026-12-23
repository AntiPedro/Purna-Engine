//! Luau code generator for the C++ game-script subset.
//!
//! Output keeps statements on the line they have in the C++ source, so Luau runtime errors point at
//! the right C++ line.
use super::parse::*;
use std::collections::{BTreeSet, HashMap, HashSet};

type R<X> = Result<X, (usize, String)>;

#[derive(Clone, PartialEq, Debug)]
enum K {
    Int,
    Num,
    Str,
    Bool,
    Vec3,
    Void,
    List(Box<K>),
    Map(Box<K>),
    Cls(String),
    Any,
}

impl K {
    fn numeric(&self) -> bool {
        matches!(self, K::Int | K::Num)
    }
}

#[derive(Clone)]
struct VarInfo {
    lua: String,
    k: K,
}

#[derive(Default, Clone)]
struct ClassInfo {
    base: Option<String>,
    fields: HashMap<String, K>,
    statics: HashSet<String>,
    methods: HashMap<String, (K, bool)>,
}

type CtorPrefix<'p, 'a> = Option<&'p dyn Fn(&mut Gen<'a>) -> R<String>>;

enum Ctx {
    Loop(Option<String>),
    Switch,
}

const RESERVED: &[&str] = &[
    "and",
    "break",
    "do",
    "else",
    "elseif",
    "end",
    "false",
    "for",
    "function",
    "if",
    "in",
    "local",
    "nil",
    "not",
    "or",
    "repeat",
    "return",
    "then",
    "true",
    "until",
    "while",
    "continue",
    "self",
    "table",
    "math",
    "string",
    "vector",
    "task",
    "bit32",
    "tostring",
    "tonumber",
    "type",
    "print",
    "warn",
    "pairs",
    "ipairs",
    "setmetatable",
    "getmetatable",
    "error",
    "pcall",
    "select",
    "next",
    "os",
    "coroutine",
    "utf8",
    "buffer",
    "assert",
    "unpack",
    "require",
    "typeof",
    "game",
    "workspace",
    "script",
    "Enum",
    "Instance",
    "Vector3",
    "Color3",
    "CFrame",
    "TweenInfo",
];

fn mangle(name: &str) -> String {
    if RESERVED.contains(&name) || name.starts_with("__") {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn member_key(name: &str) -> String {
    if RESERVED.contains(&name) {
        format!("[\"{name}\"]")
    } else {
        format!(".{name}")
    }
}

const ENGINE_TYPES: &[&str] = &[
    "Vector3",
    "Color3",
    "CFrame",
    "TweenInfo",
    "RaycastParams",
    "OverlapParams",
    "Instance",
    "NumberRange",
    "UDim2",
    "Vector2",
    "Ray",
    "Random",
];

fn prop_kind(name: &str) -> K {
    match name {
        "Name" | "ClassName" | "Text" | "Source" | "Title" => K::Str,
        "Position"
        | "Size"
        | "Rotation"
        | "Orientation"
        | "Color"
        | "Velocity"
        | "AssemblyLinearVelocity"
        | "AssemblyAngularVelocity"
        | "MoveDirection"
        | "LookVector"
        | "UpVector"
        | "RightVector"
        | "Direction" => K::Vec3,
        "Anchored" | "CanCollide" | "CanTouch" | "CanQuery" | "Visible" | "Enabled" | "Looped"
        | "Playing" | "IsPlaying" | "Archivable" | "Locked" | "Disabled" | "Jump" | "Sit" => {
            K::Bool
        }
        "Transparency" | "Health" | "MaxHealth" | "WalkSpeed" | "JumpPower" | "Volume"
        | "Brightness" | "Range" | "TimePosition" | "TimeLength" | "Speed" | "Mass"
        | "PlaybackSpeed" | "Length" => K::Num,
        _ => K::Any,
    }
}

pub struct Gen<'a> {
    unit: &'a Unit,
    out: String,
    cur: usize,
    scopes: Vec<HashMap<String, VarInfo>>,
    funcs: HashMap<String, (K, usize)>,
    classes: HashMap<String, ClassInfo>,
    enums: HashSet<String>,
    cls: Option<String>,
    in_static: bool,
    ctx: Vec<Ctx>,
    uses: BTreeSet<&'static str>,
    hoist: Vec<String>,
    tmp: usize,
    line: usize,
    ret: K,
}

pub fn generate(unit: &Unit) -> R<String> {
    let mut g = Gen {
        unit,
        out: String::new(),
        cur: 1,
        scopes: vec![HashMap::new()],
        funcs: HashMap::new(),
        classes: HashMap::new(),
        enums: HashSet::new(),
        cls: None,
        in_static: false,
        ctx: Vec::new(),
        uses: BTreeSet::new(),
        hoist: Vec::new(),
        tmp: 0,
        line: 1,
        ret: K::Void,
    };
    g.run()
}

fn kind_of(ty: &Ty, classes: &HashMap<String, ClassInfo>) -> K {
    let arg = |i: usize| ty.args.get(i).map_or(K::Any, |t| kind_of(t, classes));
    match ty.name.as_str() {
        "int" | "long" | "short" | "size_t" => {
            if ty.ptr {
                K::Any
            } else {
                K::Int
            }
        }
        "double" | "float" => K::Num,
        "bool" => K::Bool,
        "char" | "string" | "basic_string" | "string_view" | "String" => K::Str,
        "vector" | "array" | "deque" | "list" | "initializer_list" | "set" | "unordered_set"
        | "stack" | "queue" => K::List(Box::new(arg(0))),
        "map" | "unordered_map" => K::Map(Box::new(arg(1))),
        "Vector3" | "Color3" | "Vector2" => K::Vec3,
        "void" => {
            if ty.ptr {
                K::Any
            } else {
                K::Void
            }
        }
        n if classes.contains_key(n) => K::Cls(n.to_string()),
        _ => K::Any,
    }
}

impl<'a> Gen<'a> {
    fn fail<X>(&self, msg: impl Into<String>) -> R<X> {
        Err((self.line, msg.into()))
    }
    fn kind(&self, ty: &Ty) -> K {
        kind_of(ty, &self.classes)
    }
    fn sync(&mut self, line: usize) {
        self.line = line;
        while self.cur < line {
            self.out.push('\n');
            self.cur += 1;
        }
    }
    fn push(&mut self, s: &str) {
        self.out.push_str(s);
    }
    fn declare(&mut self, name: &str, k: K) -> String {
        let lua = mangle(name);
        self.scopes.last_mut().unwrap().insert(
            name.to_string(),
            VarInfo {
                lua: lua.clone(),
                k,
            },
        );
        lua
    }
    fn lookup(&self, name: &str) -> Option<VarInfo> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }
    fn open(&mut self) {
        self.scopes.push(HashMap::new());
    }
    fn close(&mut self) {
        self.scopes.pop();
    }
    fn fresh(&mut self, base: &str) -> String {
        self.tmp += 1;
        format!("__{base}{}", self.tmp)
    }
    fn used(&mut self, helper: &'static str) {
        self.uses.insert(helper);
    }

    // ---- class lookups ----
    fn field_kind(&self, class: &str, name: &str) -> Option<(K, bool)> {
        let mut c = Some(class.to_string());
        while let Some(n) = c {
            let info = self.classes.get(&n)?;
            if let Some(k) = info.fields.get(name) {
                return Some((k.clone(), info.statics.contains(name)));
            }
            c = info.base.clone();
        }
        None
    }
    fn method_info(&self, class: &str, name: &str) -> Option<(K, bool, String)> {
        let mut c = Some(class.to_string());
        while let Some(n) = c {
            let info = self.classes.get(&n)?;
            if let Some((k, st)) = info.methods.get(name) {
                return Some((k.clone(), *st, n));
            }
            c = info.base.clone();
        }
        None
    }

    // ---- program ----
    fn run(&mut self) -> R<String> {
        let unit = self.unit;
        for item in &unit.items {
            match item {
                Item::Class(c) => {
                    let mut info = ClassInfo {
                        base: c.base.clone(),
                        ..ClassInfo::default()
                    };
                    self.classes.insert(c.name.clone(), ClassInfo::default());
                    for f in &c.fields {
                        info.fields.insert(f.name.clone(), K::Any);
                        if f.is_static {
                            info.statics.insert(f.name.clone());
                        }
                    }
                    self.classes.insert(c.name.clone(), info);
                }
                Item::Enum(e) => {
                    if let Some(n) = &e.name {
                        self.enums.insert(n.clone());
                    }
                }
                _ => {}
            }
        }
        // Second pass: now that every class name is known, real kinds.
        for item in &unit.items {
            if let Item::Class(c) = item {
                let mut fields = HashMap::new();
                for f in &c.fields {
                    let k = if f.arr.is_some() {
                        K::List(Box::new(self.kind(&f.ty)))
                    } else {
                        self.kind(&f.ty)
                    };
                    fields.insert(f.name.clone(), k);
                }
                let mut methods = HashMap::new();
                for m in &c.methods {
                    methods.insert(m.name.clone(), (self.kind(&m.ret), m.is_static));
                }
                let info = self.classes.get_mut(&c.name).unwrap();
                info.fields = fields;
                info.methods = methods;
            }
        }
        let mut hoisted: Vec<String> = Vec::new();
        for item in &unit.items {
            match item {
                Item::Func(f) => {
                    let k = self.kind(&f.ret);
                    // keep the definition (with a body) over a bare prototype
                    let defined = f.body.is_some();
                    if defined || !self.funcs.contains_key(&f.name) {
                        self.funcs.insert(f.name.clone(), (k, f.params.len()));
                    }
                    let n = mangle(&f.name);
                    if !hoisted.contains(&n) {
                        hoisted.push(n);
                    }
                }
                Item::Class(c) => hoisted.push(mangle(&c.name)),
                Item::Enum(EnumDef { name: Some(n), .. }) => hoisted.push(mangle(n)),
                _ => {}
            }
        }
        for item in &unit.items {
            match item {
                Item::Func(f) => {
                    if let Some(body) = &f.body {
                        self.sync(f.line);
                        let name = mangle(&f.name);
                        self.push(&format!("{name} = "));
                        self.function(&f.params, body, self.kind(&f.ret), false, None)?;
                        self.push("; ");
                    }
                }
                Item::Class(c) => self.class(c)?,
                Item::Enum(e) => self.enum_def(e)?,
                Item::Global(s) => {
                    self.sync(s.line);
                    self.stmt(s)?;
                }
            }
        }
        // entry points
        let has = |n: &str| {
            unit.items
                .iter()
                .any(|i| matches!(i, Item::Func(f) if f.name == n && f.body.is_some()))
        };
        let mut tail = String::new();
        if has("main") {
            tail.push_str("main(); ");
        }
        if has("Start") {
            tail.push_str("Start(); ");
        }
        if has("Update") {
            tail.push_str("game:GetService(\"RunService\").Heartbeat:Connect(Update); ");
        }
        let mut prefix = String::new();
        let all: Vec<String> = hoisted.into_iter().chain(self.hoist.drain(..)).collect();
        if !all.is_empty() {
            prefix.push_str(&format!("local {}; ", all.join(", ")));
        }
        for h in &self.uses {
            prefix.push_str(helper(h));
        }
        Ok(format!("{prefix}{}\n{tail}", self.out))
    }

    fn enum_def(&mut self, e: &EnumDef) -> R<()> {
        let mut next = 0i64;
        let mut parts: Vec<(String, String)> = Vec::new();
        for (name, v) in &e.items {
            let code = match v {
                Some(x) => {
                    let (c, _) = self.ex(x)?;
                    if let E::Num(n) = x {
                        if let Ok(v) = n.parse::<i64>() {
                            next = v;
                        }
                    }
                    c
                }
                None => next.to_string(),
            };
            next += 1;
            parts.push((name.clone(), code));
        }
        match &e.name {
            Some(n) => {
                let body: Vec<String> = parts.iter().map(|(k, v)| format!("{k} = {v}")).collect();
                self.push(&format!("{} = {{{}}}; ", mangle(n), body.join(", ")));
            }
            None => {
                for (k, v) in parts {
                    let lua = self.declare(&k, K::Int);
                    self.push(&format!("local {lua} = {v}; "));
                }
            }
        }
        Ok(())
    }

    // ---- functions ----
    fn function(
        &mut self,
        params: &[Param],
        body: &[Stmt],
        ret: K,
        method: bool,
        ctor_prefix: CtorPrefix<'_, 'a>,
    ) -> R<()> {
        let saved_ctx = std::mem::take(&mut self.ctx);
        let saved_ret = std::mem::replace(&mut self.ret, ret);
        self.open();
        let mut names = Vec::new();
        if method {
            names.push("self".to_string());
        }
        for p in params {
            let k = self.kind(&p.ty);
            names.push(self.declare(&p.name, k));
        }
        self.push(&format!("function({}) ", names.join(", ")));
        for p in params {
            if let Some(d) = &p.def {
                let (code, _) = self.ex(d)?;
                let n = mangle(&p.name);
                self.push(&format!("if {n} == nil then {n} = {code} end "));
            }
        }
        if let Some(f) = ctor_prefix {
            let text = f(self)?;
            self.push(&text);
        }
        self.stmts(body)?;
        self.push(" end");
        self.close();
        self.ret = saved_ret;
        self.ctx = saved_ctx;
        Ok(())
    }

    fn zero(&mut self, ty: &Ty) -> R<String> {
        if ty.ptr || ty.reference {
            return Ok("nil".into());
        }
        Ok(match self.kind(ty) {
            K::Int | K::Num => "0".into(),
            K::Bool => "false".into(),
            K::Str => "\"\"".into(),
            K::List(_) | K::Map(_) => "{}".into(),
            K::Vec3 => "Vector3.zero".into(),
            K::Cls(c) => format!("{}.new()", mangle(&c)),
            _ => "nil".into(),
        })
    }

    fn class(&mut self, c: &Class) -> R<()> {
        self.sync(c.line);
        let name = mangle(&c.name);
        match &c.base {
            Some(b) => {
                if !self.classes.contains_key(b) {
                    return self.fail(format!("unknown base class '{b}'"));
                }
                self.push(&format!(
                    "{name} = setmetatable({{}}, {{__index = {}}}); ",
                    mangle(b)
                ));
            }
            None => self.push(&format!("{name} = {{}}; ")),
        }
        self.push(&format!("{name}.__index = {name}; "));
        let saved = self.cls.replace(c.name.clone());
        // static fields
        for f in c.fields.iter().filter(|f| f.is_static) {
            let code = self.field_init(f)?;
            self.push(&format!("{name}.{} = {code}; ", f.name));
        }
        // methods
        for m in &c.methods {
            let Some(body) = &m.body else { continue };
            self.sync(m.line);
            self.in_static = m.is_static;
            let sep = if m.is_static { "." } else { ":" };
            self.push(&format!("function {name}{sep}{}", m.name));
            let mut buf = String::new();
            std::mem::swap(&mut buf, &mut self.out);
            self.function(&m.params, body, self.kind(&m.ret), false, None)?;
            std::mem::swap(&mut buf, &mut self.out);
            // `function(params) ... end` -> `(params) ... end`
            let sig = buf.strip_prefix("function").unwrap_or(&buf).to_string();
            self.push(&sig);
            self.push("; ");
        }
        self.in_static = false;
        // constructors
        let aggregate = c.ctors.is_empty();
        let ctors: Vec<Ctor> = if aggregate {
            // No constructor: `T{a, b}` fills the data members in declaration order.
            let params = c
                .fields
                .iter()
                .filter(|f| !f.is_static)
                .enumerate()
                .map(|(i, f)| Param {
                    ty: f.ty.clone(),
                    name: format!("_agg{i}"),
                    def: None,
                })
                .collect();
            vec![Ctor {
                params,
                inits: Vec::new(),
                body: Vec::new(),
                line: c.line,
            }]
        } else {
            c.ctors.clone()
        };
        for (i, k) in ctors.iter().enumerate() {
            self.sync(k.line);
            self.push(&format!("{name}.__ctor{i} = "));
            let class = c.clone();
            let ctor = k.clone();
            let prefix = move |g: &mut Self| g.ctor_prefix(&class, &ctor, aggregate);
            self.function(&k.params, &k.body, K::Void, true, Some(&prefix))?;
            self.push("; ");
        }
        if ctors.len() == 1 {
            self.push(&format!("{name}.__init = {name}.__ctor0; "));
        } else {
            let mut d =
                format!("{name}.__init = function(self, ...) local __n = select('#', ...); ");
            for (i, k) in ctors.iter().enumerate() {
                let min = k.params.iter().filter(|p| p.def.is_none()).count();
                d.push_str(&format!(
                    "if __n >= {min} and __n <= {} then return {name}.__ctor{i}(self, ...) end; ",
                    k.params.len()
                ));
            }
            d.push_str(&format!(
                "error(\"no matching constructor for {}\", 2) end; ",
                c.name
            ));
            self.push(&d);
        }
        self.push(&format!(
            "{name}.new = function(...) local self = setmetatable({{}}, {name}); {name}.__init(self, ...); return self end; "
        ));
        self.cls = saved;
        Ok(())
    }

    fn field_init(&mut self, f: &Field) -> R<String> {
        if let Some(size) = &f.arr {
            let zero = self.zero(&f.ty)?;
            return match (size, &f.init) {
                (_, Init::Brace(items)) => {
                    let mut parts = Vec::new();
                    for e in items {
                        parts.push(self.ex(e)?.0);
                    }
                    Ok(format!("{{{}}}", parts.join(", ")))
                }
                (Some(n), _) => {
                    let (n, _) = self.ex(n)?;
                    Ok(format!("table.create({n}, {zero})"))
                }
                _ => Ok("{}".into()),
            };
        }
        self.init_code(&f.ty, &f.init, true)
    }

    fn ctor_prefix(&mut self, c: &Class, k: &Ctor, aggregate: bool) -> R<String> {
        let mut text = String::new();
        let mut saved = String::new();
        std::mem::swap(&mut saved, &mut self.out);
        if let Some(base) = &c.base {
            let args = k.inits.iter().find(|(n, _)| n == base);
            let mut parts = Vec::new();
            if let Some((_, a)) = args {
                for e in a {
                    parts.push(self.ex(e)?.0);
                }
            }
            let mut call = format!("{}.__init(self", mangle(base));
            for p in parts {
                call.push_str(&format!(", {p}"));
            }
            call.push_str("); ");
            text.push_str(&call);
        }
        for (i, f) in c.fields.iter().filter(|f| !f.is_static).enumerate() {
            if aggregate {
                let default = self.field_init(f)?;
                text.push_str(&format!(
                    "if _agg{i} ~= nil then self.{0} = _agg{i} else self.{0} = {default} end; ",
                    f.name
                ));
                continue;
            }
            let code = if let Some((_, a)) = k.inits.iter().find(|(n, _)| *n == f.name) {
                let mut parts = Vec::new();
                for e in a {
                    parts.push(self.ex(e)?.0);
                }
                if a.len() == 1 {
                    parts[0].clone()
                } else {
                    self.ctor_code(&f.ty, a)?
                }
            } else {
                self.field_init(f)?
            };
            text.push_str(&format!("self.{} = {code}; ", f.name));
        }
        std::mem::swap(&mut saved, &mut self.out);
        Ok(text)
    }

    // ---- statements ----
    fn stmts(&mut self, list: &[Stmt]) -> R<()> {
        for s in list {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn block_of(&mut self, s: &Stmt) -> R<()> {
        self.open();
        match &s.s {
            S::Block(list) => self.stmts(list)?,
            _ => self.stmt(s)?,
        }
        self.close();
        Ok(())
    }

    fn truthy(&self, code: String, k: &K) -> String {
        if k.numeric() {
            format!("({code} ~= 0)")
        } else {
            code
        }
    }
    fn cond(&mut self, e: &E) -> R<String> {
        let (c, k) = self.ex(e)?;
        Ok(self.truthy(c, &k))
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        self.sync(s.line);
        match &s.s {
            S::Empty => {}
            S::Block(list) => {
                self.push("do ");
                self.open();
                self.stmts(list)?;
                self.close();
                self.push(" end ");
            }
            S::Decl(ty, vars, is_static) => {
                for v in vars {
                    self.decl(ty, v, *is_static)?;
                }
            }
            S::Expr(e) => self.expr_stmt(e)?,
            S::If(c, a, b) => {
                let cond = self.cond(c)?;
                self.push(&format!("if {cond} then "));
                self.block_of(a)?;
                let mut other = b.as_deref();
                while let Some(o) = other {
                    if let S::If(c2, a2, b2) = &o.s {
                        self.sync(o.line);
                        let cond = self.cond(c2)?;
                        self.push(&format!(" elseif {cond} then "));
                        self.block_of(a2)?;
                        other = b2.as_deref();
                    } else {
                        self.push(" else ");
                        self.block_of(o)?;
                        other = None;
                    }
                }
                self.push(" end ");
            }
            S::While(c, body) => {
                let cond = self.cond(c)?;
                self.push(&format!("while {cond} do "));
                self.ctx.push(Ctx::Loop(None));
                self.block_of(body)?;
                self.ctx.pop();
                self.push(" end ");
            }
            S::DoWhile(body, c) => {
                self.push("repeat ");
                self.ctx.push(Ctx::Loop(None));
                self.block_of(body)?;
                self.ctx.pop();
                let cond = self.cond(c)?;
                self.push(&format!(" until not {cond} "));
            }
            S::For(init, cond, step, body) => {
                self.push("do ");
                self.open();
                if let Some(i) = init {
                    self.stmt(i)?;
                }
                let c = match cond {
                    Some(c) => self.cond(c)?,
                    None => "true".into(),
                };
                let step_code = match step {
                    Some(e) => {
                        let (cur, line) = (self.cur, self.line);
                        let mut parts = Vec::new();
                        let mut list = Vec::new();
                        comma_list(e, &mut list);
                        for x in list {
                            parts.push(self.stmt_code(x)?);
                        }
                        self.cur = cur;
                        self.line = line;
                        parts.join(" ")
                    }
                    None => String::new(),
                };
                self.push(&format!("while {c} do "));
                self.ctx.push(Ctx::Loop(Some(step_code.clone())));
                self.push("do ");
                self.block_of(body)?;
                self.push(" end ");
                self.ctx.pop();
                self.push(&step_code);
                self.push(" end ");
                self.close();
                self.push(" end ");
            }
            S::Each(ty, names, iter, body) => self.each(ty, names, iter, body)?,
            S::Switch(e, cases) => self.switch(e, cases)?,
            S::Return(v) => match v {
                None => self.push("do return end "),
                Some(e) => {
                    let code = self.conv_to(e, &self.ret.clone())?;
                    self.push(&format!("do return {code} end "));
                }
            },
            S::Break => match self.ctx.last() {
                Some(Ctx::Loop(_)) => self.push("do break end "),
                Some(Ctx::Switch) => {
                    return self.fail(
                        "'break' inside a nested block of a switch case is not supported; end the case with 'break;' at its top level",
                    )
                }
                None => return self.fail("'break' outside of a loop or switch"),
            },
            S::Continue => {
                let step = self.ctx.iter().rev().find_map(|c| match c {
                    Ctx::Loop(s) => Some(s.clone()),
                    Ctx::Switch => None,
                });
                match step {
                    Some(Some(s)) => self.push(&format!("{s} continue ")),
                    Some(None) => self.push("continue "),
                    None => return self.fail("'continue' outside of a loop"),
                }
            }
            S::Throw(e) => {
                let code = self.throw_value(e)?;
                self.push(&format!("error({code}, 0) "));
            }
            S::Try(body, var, handler) => {
                if contains_flow(body) {
                    return self.fail(
                        "return, break and continue are not supported inside a try block",
                    );
                }
                let ok = self.fresh("ok");
                let er = self.fresh("err");
                self.push(&format!("local {ok}, {er} = pcall(function() "));
                self.open();
                let saved = std::mem::take(&mut self.ctx);
                self.stmts(body)?;
                self.ctx = saved;
                self.close();
                self.push(&format!(" end); if not {ok} then "));
                self.open();
                if let Some(v) = var {
                    let lua = self.declare(v, K::Str);
                    self.push(&format!("local {lua} = {er}; "));
                }
                self.stmts(handler)?;
                self.close();
                self.push(" end ");
            }
        }
        Ok(())
    }

    fn throw_value(&mut self, e: &E) -> R<String> {
        let exception = |n: &str| {
            n.ends_with("_error")
                || n.ends_with("exception")
                || n == "invalid_argument"
                || n == "out_of_range"
        };
        let args = match e {
            E::Ctor(ty, args) if exception(&ty.name) => Some(args),
            E::Call(f, args) if self.path(f).is_some_and(|p| exception(p.last().unwrap())) => {
                Some(args)
            }
            _ => None,
        };
        match args {
            Some(a) => match a.first() {
                Some(a) => Ok(self.ex(a)?.0),
                None => Ok("\"exception\"".into()),
            },
            None => Ok(self.ex(e)?.0),
        }
    }

    fn each(&mut self, ty: &Ty, names: &[String], iter: &E, body: &Stmt) -> R<()> {
        let (it, k) = self.ex(iter)?;
        self.open();
        let declared = self.kind(ty);
        match (&k, names.len()) {
            (K::Str, 1) => {
                let i = self.fresh("i");
                let n = self.declare(&names[0], K::Str);
                self.push(&format!(
                    "local {i}s = {it}; for {i} = 1, #{i}s do local {n} = string.sub({i}s, {i}, {i}); "
                ));
            }
            (K::Map(v), 2) => {
                let a = self.declare(&names[0], K::Any);
                let b = self.declare(&names[1], (**v).clone());
                self.push(&format!("for {a}, {b} in pairs({it}) do "));
            }
            (K::Map(v), 1) => {
                let (a, b) = (self.fresh("k"), self.fresh("v"));
                let n = self.declare(&names[0], K::Any);
                let _ = v;
                self.push(&format!(
                    "for {a}, {b} in pairs({it}) do local {n} = {{first = {a}, second = {b}}}; "
                ));
            }
            (_, 2) => {
                let a = self.declare(&names[0], K::Any);
                let b = self.declare(&names[1], K::Any);
                self.push(&format!("for {a}, {b} in pairs({it}) do "));
            }
            _ => {
                let elem = match (&k, &declared) {
                    (K::List(e), K::Any) => (**e).clone(),
                    (_, d) => d.clone(),
                };
                let n = self.declare(&names[0], elem);
                self.push(&format!("for _, {n} in ipairs({it}) do "));
            }
        }
        self.ctx.push(Ctx::Loop(None));
        self.block_of(body)?;
        self.ctx.pop();
        self.push(" end ");
        self.close();
        Ok(())
    }

    fn switch(&mut self, e: &E, cases: &[Case]) -> R<()> {
        let (code, k) = self.ex(e)?;
        let tmp = self.fresh("sw");
        self.push(&format!("do local {tmp} = {code}; "));
        // merge empty-bodied labels into the next non-empty case
        let mut groups: Vec<(Vec<&E>, bool, &[Stmt])> = Vec::new();
        let mut labels: Vec<&E> = Vec::new();
        let mut default = false;
        for (i, c) in cases.iter().enumerate() {
            labels.extend(c.labels.iter());
            default |= c.default;
            if c.body.is_empty() && i + 1 < cases.len() {
                continue;
            }
            groups.push((std::mem::take(&mut labels), default, &c.body));
            default = false;
        }
        let mut first = true;
        let mut default_body: Option<&[Stmt]> = None;
        for (labels, is_default, body) in &groups {
            let mut body: &[Stmt] = body;
            if matches!(body.last().map(|s| &s.s), Some(S::Break)) {
                body = &body[..body.len() - 1];
            } else if !matches!(
                body.last().map(|s| &s.s),
                Some(S::Return(_) | S::Continue | S::Throw(_))
            ) && !std::ptr::eq(body, groups.last().unwrap().2)
            {
                return self.fail(
                    "switch case falls through to the next case; end every case with 'break;' or 'return'",
                );
            }
            if *is_default {
                default_body = Some(body);
                if labels.is_empty() {
                    continue;
                }
            }
            let mut conds = Vec::new();
            for l in labels {
                let (lc, _) = self.ex(l)?;
                conds.push(format!("{tmp} == {lc}"));
            }
            let _ = &k;
            self.push(&format!(
                "{} {} then ",
                if first { "if" } else { "elseif" },
                conds.join(" or ")
            ));
            first = false;
            self.switch_body(body)?;
        }
        if let Some(body) = default_body {
            if first {
                self.push("do ");
            } else {
                self.push("else ");
            }
            self.switch_body(body)?;
            self.push(" end ");
        } else if !first {
            self.push(" end ");
        }
        self.push(" end ");
        Ok(())
    }

    fn switch_body(&mut self, body: &[Stmt]) -> R<()> {
        self.ctx.push(Ctx::Switch);
        self.open();
        self.stmts(body)?;
        self.close();
        self.ctx.pop();
        Ok(())
    }

    fn decl(&mut self, ty: &Ty, v: &Var, is_static: bool) -> R<()> {
        let mut k = self.kind(ty);
        let code = if let Some(size) = &v.arr {
            let zero = self.zero(ty)?;
            k = K::List(Box::new(k));
            match (&v.init, size) {
                (Init::Brace(items), _) => {
                    let mut parts = Vec::new();
                    for e in items {
                        parts.push(self.ex(e)?.0);
                    }
                    format!("{{{}}}", parts.join(", "))
                }
                (_, Some(n)) => format!("table.create({}, {zero})", self.ex(n)?.0),
                _ => "{}".into(),
            }
        } else {
            match &v.init {
                Init::Eq(e) => {
                    let (code, ek) = self.ex_hint(e, ty)?;
                    if k == K::Any {
                        k = ek.clone();
                    }
                    if k == K::Int && ek == K::Num {
                        self.used("trunc");
                        format!("__trunc({code})")
                    } else if matches!(k, K::Cls(_))
                        && !ty.ptr
                        && !ty.reference
                        && matches!(e, E::Id(_) | E::Mem(..))
                    {
                        format!("table.clone({code})")
                    } else {
                        code
                    }
                }
                other => self.init_code(ty, other, false)?,
            }
        };
        if is_static && self.scopes.len() > 1 {
            // function-local static: initialised once, kept in an upvalue
            let name = self.fresh("static");
            self.hoist.push(name.clone());
            self.scopes.last_mut().unwrap().insert(
                v.name.clone(),
                VarInfo {
                    lua: name.clone(),
                    k,
                },
            );
            self.push(&format!("if {name} == nil then {name} = {code} end "));
            return Ok(());
        }
        let lua = self.declare(&v.name, k);
        self.push(&format!("local {lua} = {code}; "));
        Ok(())
    }

    /// Initial value of a declaration with no `=` expression.
    fn init_code(&mut self, ty: &Ty, init: &Init, _field: bool) -> R<String> {
        match init {
            Init::None => self.zero(ty),
            Init::Eq(e) => Ok(self.ex_hint(e, ty)?.0),
            Init::Ctor(args) => self.ctor_code(ty, args),
            Init::Brace(args) => self.brace_code(ty, args),
        }
    }

    fn ex_hint(&mut self, e: &E, ty: &Ty) -> R<(String, K)> {
        if let E::List(items) = e {
            let code = self.brace_code(ty, items)?;
            return Ok((code, self.kind(ty)));
        }
        let (c, k) = self.ex(e)?;
        let want = self.kind(ty);
        if want == K::Int && k == K::Num {
            self.used("trunc");
            return Ok((format!("__trunc({c})"), K::Int));
        }
        Ok((c, if want == K::Any { k } else { want }))
    }

    fn brace_code(&mut self, ty: &Ty, args: &[E]) -> R<String> {
        match self.kind(ty) {
            K::Map(_) => {
                let mut parts = Vec::new();
                for a in args {
                    match a {
                        E::List(kv) if kv.len() == 2 => {
                            let k = self.ex(&kv[0])?.0;
                            let v = self.ex(&kv[1])?.0;
                            parts.push(format!("[{k}] = {v}"));
                        }
                        _ => return self.fail("map initialisers must be {key, value} pairs"),
                    }
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            K::Cls(_) | K::Vec3 => self.ctor_code(ty, args),
            _ => {
                if ty.name == "pair" {
                    return self.ctor_code(ty, args);
                }
                let mut parts = Vec::new();
                for a in args {
                    parts.push(self.ex(a)?.0);
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
        }
    }

    fn args_code(&mut self, args: &[E]) -> R<Vec<String>> {
        let mut parts = Vec::new();
        for a in args {
            parts.push(self.ex(a)?.0);
        }
        Ok(parts)
    }

    fn ctor_code(&mut self, ty: &Ty, args: &[E]) -> R<String> {
        let name = ty.name.as_str();
        if matches!(name, "make_shared" | "make_unique") {
            if let Some(inner) = ty.args.first() {
                return self.ctor_code(inner, args);
            }
        }
        let parts = self.args_code(args)?;
        let joined = parts.join(", ");
        if self.classes.contains_key(name) {
            return Ok(format!("{}.new({joined})", mangle(name)));
        }
        Ok(match name {
            "vector" | "array" | "deque" | "list" | "set" | "unordered_set" | "stack" | "queue"
            | "initializer_list" => {
                let elem = ty.args.first().cloned().unwrap_or_default();
                let zero = self.zero(&elem)?;
                match args {
                    [] => "{}".into(),
                    [E::Num(_)] | [E::Id(_)]
                        if name != "initializer_list"
                            && args.len() == 1
                            && !matches!(args[0], E::List(_)) =>
                    {
                        format!("table.create({}, {zero})", parts[0])
                    }
                    [_, _] if name == "vector" => {
                        format!("table.create({}, {})", parts[0], parts[1])
                    }
                    _ => format!("{{{joined}}}"),
                }
            }
            "map" | "unordered_map" => self.brace_code(ty, args)?,
            "string" | "basic_string" => match parts.len() {
                0 => "\"\"".into(),
                2 => format!("string.rep({}, {})", parts[1], parts[0]),
                _ => format!("tostring({joined})"),
            },
            "pair" => format!(
                "{{first = {}, second = {}}}",
                parts.first().cloned().unwrap_or("nil".into()),
                parts.get(1).cloned().unwrap_or("nil".into())
            ),
            "shared_ptr" | "unique_ptr" | "function" | "optional" => {
                parts.first().cloned().unwrap_or("nil".into())
            }
            "int" | "long" | "short" | "size_t" => parts.first().cloned().unwrap_or("0".into()),
            "double" | "float" => parts.first().cloned().unwrap_or("0".into()),
            "bool" => parts.first().cloned().unwrap_or("false".into()),
            "Vector3" | "Color3" if parts.is_empty() => "Vector3.zero".into(),
            _ => format!("{name}.new({joined})"),
        })
    }

    fn conv_to(&mut self, e: &E, want: &K) -> R<String> {
        if let E::List(items) = e {
            let parts = self.args_code(items)?;
            return Ok(match want {
                K::Cls(c) => format!("{}.new({})", mangle(c), parts.join(", ")),
                K::Vec3 => format!("Vector3.new({})", parts.join(", ")),
                _ => format!("{{{}}}", parts.join(", ")),
            });
        }
        let (c, k) = self.ex(e)?;
        if *want == K::Int && k == K::Num {
            self.used("trunc");
            return Ok(format!("__trunc({c})"));
        }
        Ok(c)
    }

    // ---- expression statements ----
    fn expr_stmt(&mut self, e: &E) -> R<()> {
        let mut list = Vec::new();
        comma_list(e, &mut list);
        for x in list {
            let code = self.stmt_code(x)?;
            self.push(&code);
            self.push(" ");
        }
        Ok(())
    }

    /// Code for an expression used as a statement.
    fn stmt_code(&mut self, e: &E) -> R<String> {
        match e {
            E::Asg(op, l, r) => self.assign(op, l, r),
            E::Inc(t, d, _) => {
                let (l, k) = self.ex(t)?;
                let _ = k;
                Ok(format!("{l} = {l} {} 1;", if *d > 0 { "+" } else { "-" }))
            }
            E::Call(f, args) if is_named(f, "swap") && args.len() == 2 => {
                let a = self.ex(&args[0])?.0;
                let b = self.ex(&args[1])?.0;
                Ok(format!("{a}, {b} = {b}, {a};"))
            }
            E::Call(f, _) if is_named(f, "__delete") => Ok(String::new()),
            E::Call(..) | E::Bin("<<", ..) => {
                let (c, _) = self.ex(e)?;
                Ok(format!("{c};"))
            }
            _ => {
                let (c, _) = self.ex(e)?;
                if c == "nil" {
                    Ok(String::new())
                } else {
                    Ok(format!("local _ = {c};"))
                }
            }
        }
    }

    fn assign(&mut self, op: &str, l: &E, r: &E) -> R<String> {
        let (lc, lk) = self.ex(l)?;
        if op == "=" {
            let want = lk.clone();
            let code = self.conv_to(r, &want)?;
            return Ok(format!("{lc} = {code};"));
        }
        let (rc, rk) = self.ex(r)?;
        let bin = &op[..op.len() - 1];
        let value = self.binop(bin, lc.clone(), lk.clone(), rc, rk)?.0;
        let value = if lk == K::Int
            && !matches!(bin, "/" | "%")
            && matches!(r, E::Num(n) if n.contains('.'))
        {
            self.used("trunc");
            format!("__trunc({value})")
        } else {
            value
        };
        Ok(format!("{lc} = {value};"))
    }

    // ---- expressions ----
    fn lit_num(n: &str) -> K {
        let hex = n.starts_with("0x") || n.starts_with("0X");
        if !hex && (n.contains('.') || n.contains('e') || n.contains('E')) {
            K::Num
        } else {
            K::Int
        }
    }

    fn wrap_recv(code: String) -> String {
        match code.chars().next() {
            Some('"') | Some('{') => format!("({code})"),
            Some(c) if c.is_ascii_digit() => format!("({code})"),
            _ => code,
        }
    }

    fn binop(&mut self, op: &str, l: String, lk: K, r: String, rk: K) -> R<(String, K)> {
        let both_int = lk == K::Int && rk == K::Int;
        let kind_arith = |lk: &K, rk: &K| {
            if *lk == K::Vec3 || *rk == K::Vec3 {
                K::Vec3
            } else if both_int {
                K::Int
            } else if lk.numeric() && rk.numeric() {
                K::Num
            } else {
                K::Any
            }
        };
        Ok(match op {
            "+" => {
                if lk == K::Str || rk == K::Str {
                    let wrap = |c: String, k: &K| {
                        if *k == K::Str {
                            c
                        } else {
                            format!("tostring({c})")
                        }
                    };
                    (format!("({} .. {})", wrap(l, &lk), wrap(r, &rk)), K::Str)
                } else if (lk.numeric() || lk == K::Vec3) && (rk.numeric() || rk == K::Vec3) {
                    (format!("({l} + {r})"), kind_arith(&lk, &rk))
                } else {
                    self.used("add");
                    (format!("__add({l}, {r})"), K::Any)
                }
            }
            "-" | "*" => (format!("({l} {op} {r})"), kind_arith(&lk, &rk)),
            "/" => {
                if both_int {
                    self.used("idiv");
                    (format!("__idiv({l}, {r})"), K::Int)
                } else {
                    (format!("({l} / {r})"), kind_arith(&lk, &rk))
                }
            }
            "%" => (
                format!("math.fmod({l}, {r})"),
                if both_int { K::Int } else { K::Num },
            ),
            "==" => (format!("({l} == {r})"), K::Bool),
            "!=" => (format!("({l} ~= {r})"), K::Bool),
            "<" | ">" | "<=" | ">=" => (format!("({l} {op} {r})"), K::Bool),
            "&&" => (
                format!("({} and {})", self.truthy(l, &lk), self.truthy(r, &rk)),
                K::Bool,
            ),
            "||" => (
                format!("({} or {})", self.truthy(l, &lk), self.truthy(r, &rk)),
                K::Bool,
            ),
            "&" => (format!("bit32.band({l}, {r})"), K::Int),
            "|" => (format!("bit32.bor({l}, {r})"), K::Int),
            "^" => (format!("bit32.bxor({l}, {r})"), K::Int),
            "<<" => (format!("bit32.lshift({l}, {r})"), K::Int),
            ">>" => (format!("bit32.rshift({l}, {r})"), K::Int),
            _ => return self.fail(format!("unsupported operator '{op}'")),
        })
    }

    fn path(&self, e: &E) -> Option<Vec<String>> {
        match e {
            E::Id(n) => Some(vec![n.clone()]),
            E::Scope(b, n) => {
                let mut p = self.path(b)?;
                p.push(n.clone());
                Some(p)
            }
            _ => None,
        }
    }

    /// Drop `std::` / namespace prefixes: `Purna::Vector3` -> `Vector3`.
    fn strip_ns(&self, mut p: Vec<String>) -> Vec<String> {
        while p.len() > 1
            && (p[0] == "std"
                || p[0] == "Purna"
                || p[0] == "chrono"
                || p[0] == "this_thread"
                || self.unit.namespaces.contains(&p[0]))
        {
            p.remove(0);
        }
        p
    }

    fn ex(&mut self, e: &E) -> R<(String, K)> {
        Ok(match e {
            E::Num(n) => (n.clone(), Self::lit_num(n)),
            E::Str(s) => (format!("\"{s}\""), K::Str),
            E::Bool(b) => (b.to_string(), K::Bool),
            E::Nil => ("nil".into(), K::Any),
            E::This => match &self.cls {
                Some(c) if !self.in_static => ("self".into(), K::Cls(c.clone())),
                _ => return self.fail("'this' used outside of a member function"),
            },
            E::Id(n) => self.ident(n)?,
            E::Scope(..) => {
                let p = self
                    .path(e)
                    .ok_or((self.line, "unsupported scope expression".to_string()))?;
                self.scoped(p)?
            }
            E::Mem(obj, name) => self.member(obj, name)?,
            E::Idx(a, i) => {
                let (ac, ak) = self.ex(a)?;
                let (ic, ik) = self.ex(i)?;
                match ak {
                    K::Map(v) => (format!("{ac}[{ic}]"), *v),
                    K::Str => {
                        let i1 = plus_one(&ic, &ik);
                        (format!("string.sub({ac}, {i1}, {i1})"), K::Str)
                    }
                    K::List(el) => (format!("{ac}[{}]", plus_one(&ic, &ik)), *el),
                    _ => (format!("{ac}[{}]", plus_one(&ic, &ik)), K::Any),
                }
            }
            E::Call(f, args) => self.call(f, args)?,
            E::Un(op, x) => {
                let (c, k) = self.ex(x)?;
                match *op {
                    "!" => {
                        if k.numeric() {
                            (format!("({c} == 0)"), K::Bool)
                        } else {
                            (format!("(not {c})"), K::Bool)
                        }
                    }
                    "-" => (format!("(-{c})"), k),
                    "+" | "*" | "&" => (c, k),
                    "~" => (format!("bit32.bnot({c})"), K::Int),
                    _ => return self.fail("unsupported unary operator"),
                }
            }
            E::Bin(op, l, r) => {
                if *op == "<<" {
                    let mut items = Vec::new();
                    if let Some(is_err) = cout_chain(l, &mut items) {
                        items.push(r);
                        return Ok((self.print_code(&items, is_err)?, K::Void));
                    }
                }
                if *op == "," {
                    return self.fail("the comma operator is only supported in for-loop headers");
                }
                let (lc, lk) = self.ex(l)?;
                let (rc, rk) = self.ex(r)?;
                self.binop(op, lc, lk, rc, rk)?
            }
            E::Asg(..) | E::Inc(..) => {
                let (body, ret, k) = match e {
                    E::Asg(op, l, r) => {
                        let (lc, lk) = self.ex(l)?;
                        (self.assign(op, l, r)?, lc, lk)
                    }
                    E::Inc(t, d, prefix) => {
                        let (lc, lk) = self.ex(t)?;
                        let step = format!("{lc} = {lc} {} 1;", if *d > 0 { "+" } else { "-" });
                        if *prefix {
                            (step, lc, lk)
                        } else {
                            let tmp = self.fresh("old");
                            (format!("local {tmp} = {lc}; {step}"), tmp, lk)
                        }
                    }
                    _ => unreachable!(),
                };
                (format!("(function() {body} return {ret} end)()"), k)
            }
            E::Cond(c, a, b) => {
                let cc = self.cond(c)?;
                let (ac, ak) = self.ex(a)?;
                let (bc, bk) = self.ex(b)?;
                (
                    format!("(if {cc} then {ac} else {bc})"),
                    if ak == K::Any { bk } else { ak },
                )
            }
            E::Cast(ty, x) => {
                let (c, k) = self.ex(x)?;
                match self.kind(ty) {
                    K::Int => {
                        if k == K::Int {
                            (c, K::Int)
                        } else if k == K::Str {
                            self.used("trunc");
                            (format!("__trunc(tonumber({c}))"), K::Int)
                        } else {
                            self.used("trunc");
                            (format!("__trunc({c})"), K::Int)
                        }
                    }
                    K::Num => (c, K::Num),
                    K::Bool => (self.truthy(c, &k), K::Bool),
                    K::Str if k != K::Str => (format!("tostring({c})"), K::Str),
                    other => (c, other),
                }
            }
            E::Lambda(params, body) => {
                let mut saved = String::new();
                std::mem::swap(&mut saved, &mut self.out);
                let r = self.function(params, body, K::Any, false, None);
                std::mem::swap(&mut saved, &mut self.out);
                r?;
                (format!("({saved})"), K::Any)
            }
            E::List(items) => {
                let parts = self.args_code(items)?;
                (
                    format!("{{{}}}", parts.join(", ")),
                    K::List(Box::new(K::Any)),
                )
            }
            E::Ctor(ty, args) => {
                let code = self.ctor_code(ty, args)?;
                let mut t = ty.clone();
                if matches!(t.name.as_str(), "make_shared" | "make_unique") {
                    if let Some(i) = t.args.first() {
                        t = i.clone();
                    }
                }
                (code, self.kind(&t))
            }
        })
    }

    fn ident(&mut self, n: &str) -> R<(String, K)> {
        if let Some(v) = self.lookup(n) {
            return Ok((v.lua, v.k));
        }
        if let Some(c) = self.cls.clone() {
            if let Some((k, is_static)) = self.field_kind(&c, n) {
                let owner = self.field_owner(&c, n);
                return Ok(if is_static {
                    (format!("{}.{n}", mangle(&owner)), k)
                } else if self.in_static {
                    return self.fail(format!(
                        "'{n}' is an instance member used in a static function"
                    ));
                } else {
                    (format!("self.{n}"), k)
                });
            }
            if let Some((_, is_static, owner)) = self.method_info(&c, n) {
                return Ok(if is_static {
                    (format!("{}.{n}", mangle(&owner)), K::Any)
                } else {
                    (format!("self.{n}"), K::Any)
                });
            }
        }
        if let Some((k, _)) = self.funcs.get(n) {
            return Ok((mangle(n), k.clone()));
        }
        if self.classes.contains_key(n) || self.enums.contains(n) {
            return Ok((mangle(n), K::Any));
        }
        Ok(match n {
            "M_PI" | "PI" => ("math.pi".into(), K::Num),
            "INT_MAX" => ("2147483647".into(), K::Int),
            "INT_MIN" => ("-2147483648".into(), K::Int),
            "FLT_MAX" | "DBL_MAX" | "INFINITY" | "HUGE_VAL" => ("math.huge".into(), K::Num),
            "RAND_MAX" => ("2147483647".into(), K::Int),
            _ => (n.to_string(), K::Any),
        })
    }

    fn field_owner(&self, class: &str, name: &str) -> String {
        let mut c = Some(class.to_string());
        while let Some(n) = c {
            if let Some(info) = self.classes.get(&n) {
                if info.fields.contains_key(name) {
                    return n;
                }
                c = info.base.clone();
            } else {
                break;
            }
        }
        class.to_string()
    }

    fn scoped(&mut self, p: Vec<String>) -> R<(String, K)> {
        let p = self.strip_ns(p);
        if p.len() == 1 {
            return self.ident(&p[0]);
        }
        let joined = p.join(".");
        match joined.as_str() {
            "string.npos" | "npos" => return Ok(("-1".into(), K::Int)),
            "numbers.pi" => return Ok(("math.pi".into(), K::Num)),
            "numeric_limits.max" => return Ok(("math.huge".into(), K::Num)),
            _ => {}
        }
        if self.enums.contains(&p[0]) {
            return Ok((format!("{}.{}", mangle(&p[0]), p[1..].join(".")), K::Int));
        }
        if self.classes.contains_key(&p[0]) {
            let k = self.field_kind(&p[0], &p[1]).map_or(K::Any, |x| x.0);
            return Ok((format!("{}.{}", mangle(&p[0]), p[1..].join(".")), k));
        }
        let k = if p.len() == 2 && matches!(p[0].as_str(), "Vector3" | "Color3") {
            K::Vec3
        } else if p[0] == "Enum" {
            K::Int
        } else {
            K::Any
        };
        Ok((joined, k))
    }

    fn member(&mut self, obj: &E, name: &str) -> R<(String, K)> {
        // `Foo::bar` handled by Scope; `x.y` here.
        let (oc, ok) = self.ex(obj)?;
        let oc = Self::wrap_recv(oc);
        match name {
            "Magnitude" => return Ok((format!("vector.magnitude({oc})"), K::Num)),
            "Unit" => return Ok((format!("vector.normalize({oc})"), K::Vec3)),
            "R" if ok == K::Vec3 || ok == K::Any => return Ok((format!("{oc}.x"), K::Num)),
            "G" if ok == K::Vec3 || ok == K::Any => return Ok((format!("{oc}.y"), K::Num)),
            "B" if ok == K::Vec3 || ok == K::Any => return Ok((format!("{oc}.z"), K::Num)),
            "X" | "Y" | "Z" if ok == K::Vec3 => return Ok((format!("{oc}.{name}"), K::Num)),
            _ => {}
        }
        let k = match &ok {
            K::Cls(c) => self.field_kind(c, name).map_or(K::Any, |x| x.0),
            _ => prop_kind(name),
        };
        let k = if matches!(name, "first" | "second") {
            K::Any
        } else {
            k
        };
        Ok((format!("{oc}{}", member_key(name)), k))
    }

    fn print_code(&mut self, items: &[&E], is_err: bool) -> R<String> {
        let mut parts: Vec<String> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            if matches!(self.path(it).as_deref(), Some([.., last]) if last == "endl" || last == "flush")
            {
                continue;
            }
            if let E::Str(s) = it {
                let last = i + 1 == items.len();
                if last && s.ends_with("\\n") {
                    let t = &s[..s.len() - 2];
                    if !t.is_empty() {
                        parts.push(format!("\"{t}\""));
                    }
                    continue;
                }
            }
            let (c, k) = self.ex(it)?;
            parts.push(if k == K::Str {
                c
            } else {
                format!("tostring({c})")
            });
        }
        let body = if parts.is_empty() {
            "\"\"".to_string()
        } else {
            parts.join(" .. ")
        };
        Ok(format!("{}({body})", if is_err { "warn" } else { "print" }))
    }

    fn call(&mut self, f: &E, args: &[E]) -> R<(String, K)> {
        // method call: obj.name(args)
        if let E::Mem(obj, name) = f {
            return self.method_call(obj, name, args);
        }
        if let Some(p) = self.path(f) {
            let p = self.strip_ns(p);
            let last = p.last().unwrap().clone();
            let qualified = p.len() > 1;
            // `Base::method(args)` inside a derived class
            if qualified && self.classes.contains_key(&p[0]) && p.len() == 2 {
                if let Some((k, is_static, owner)) = self.method_info(&p[0], &p[1]) {
                    let parts = self.args_code(args)?;
                    return Ok(if is_static {
                        (
                            format!("{}.{}({})", mangle(&owner), p[1], parts.join(", ")),
                            k,
                        )
                    } else {
                        let mut all = vec!["self".to_string()];
                        all.extend(parts);
                        (
                            format!("{}.{}({})", mangle(&owner), p[1], all.join(", ")),
                            k,
                        )
                    });
                }
            }
            if !qualified {
                // plain function / constructor-style call
                if self.lookup(&last).is_none() {
                    if let Some(c) = self.cls.clone() {
                        if let Some((k, is_static, owner)) = self.method_info(&c, &last) {
                            let parts = self.args_code(args)?;
                            return Ok(if is_static {
                                (
                                    format!("{}.{last}({})", mangle(&owner), parts.join(", ")),
                                    k,
                                )
                            } else {
                                (format!("self:{last}({})", parts.join(", ")), k)
                            });
                        }
                    }
                    if let Some((k, _)) = self.funcs.get(&last).cloned() {
                        let parts = self.args_code(args)?;
                        return Ok((format!("{}({})", mangle(&last), parts.join(", ")), k));
                    }
                    if self.classes.contains_key(&last) {
                        let parts = self.args_code(args)?;
                        return Ok((
                            format!("{}.new({})", mangle(&last), parts.join(", ")),
                            K::Cls(last),
                        ));
                    }
                }
            }
            if self.lookup(&p[0]).is_none() && !self.classes.contains_key(&p[0]) {
                if let Some(r) = self.std_call(&last, args, qualified)? {
                    return Ok(r);
                }
                if !qualified && ENGINE_TYPES.contains(&last.as_str()) && last != "Instance" {
                    let parts = self.args_code(args)?;
                    let k = if matches!(last.as_str(), "Vector3" | "Color3") {
                        K::Vec3
                    } else {
                        K::Any
                    };
                    return Ok((format!("{last}.new({})", parts.join(", ")), k));
                }
            }
            let (callee, _) = if qualified {
                self.scoped(p.clone())?
            } else {
                self.ident(&last)?
            };
            let parts = self.args_code(args)?;
            let k = match callee.as_str() {
                "Vector3.new" | "Color3.new" | "Color3.fromRGB" | "Color3.fromHSV" => K::Vec3,
                "math.floor" | "math.ceil" => K::Int,
                "tostring" => K::Str,
                "tonumber" => K::Num,
                _ => K::Any,
            };
            return Ok((format!("{callee}({})", parts.join(", ")), k));
        }
        // call of an arbitrary expression (lambda, function value)
        let (c, _) = self.ex(f)?;
        let parts = self.args_code(args)?;
        Ok((
            format!("{}({})", Self::wrap_recv(c), parts.join(", ")),
            K::Any,
        ))
    }

    fn std_call(&mut self, name: &str, args: &[E], qualified: bool) -> R<Option<(String, K)>> {
        let _ = qualified;
        let mut a = Vec::new();
        let mut kinds = Vec::new();
        // sort/reverse take iterator pairs
        if matches!(name, "sort" | "reverse" | "stable_sort") {
            let target = match args.first() {
                Some(E::Call(f, _)) => match &**f {
                    E::Mem(o, m) if m == "begin" => Some(&**o),
                    _ => None,
                },
                _ => None,
            };
            let Some(t) = target else {
                return self.fail(format!(
                    "std::{name} expects (v.begin(), v.end()[, compare])"
                ));
            };
            let tc = self.ex(t)?.0;
            if name == "reverse" {
                self.used("reverse");
                return Ok(Some((format!("__reverse({tc})"), K::Void)));
            }
            return Ok(Some(match args.get(2) {
                Some(cmp) => (format!("table.sort({tc}, {})", self.ex(cmp)?.0), K::Void),
                None => (format!("table.sort({tc})"), K::Void),
            }));
        }
        for x in args {
            let (c, k) = self.ex(x)?;
            a.push(c);
            kinds.push(k);
        }
        let all_int = !kinds.is_empty() && kinds.iter().all(|k| *k == K::Int);
        let num_kind = if all_int { K::Int } else { K::Num };
        let one = |f: &str| format!("{f}({})", a.join(", "));
        Ok(Some(match name {
            "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" | "atan2"
            | "fmod" => (format!("math.{name}({})", a.join(", ")), K::Num),
            "log" | "log10" => (one(&format!("math.{name}")), K::Num),
            "abs" | "fabs" | "labs" => (format!("math.abs({})", a.join(", ")), num_kind),
            "floor" | "ceil" => (format!("math.{name}({})", a.join(", ")), K::Int),
            "round" => {
                self.used("round");
                (one("__round"), K::Int)
            }
            "min" | "max" => (format!("math.{name}({})", a.join(", ")), num_kind),
            "clamp" => (format!("math.clamp({})", a.join(", ")), num_kind),
            "pow" => {
                if a.len() != 2 {
                    return self.fail("pow expects two arguments");
                }
                (format!("({} ^ {})", a[0], a[1]), K::Num)
            }
            "hypot" => (format!("math.sqrt({0}*{0} + {1}*{1})", a[0], a[1]), K::Num),
            "to_string" => (format!("tostring({})", a.join(", ")), K::Str),
            "stoi" | "stol" | "stoll" => {
                self.used("trunc");
                (format!("__trunc(tonumber({}))", a.join(", ")), K::Int)
            }
            "stof" | "stod" | "atof" => (format!("tonumber({})", a.join(", ")), K::Num),
            "atoi" => {
                self.used("trunc");
                (format!("__trunc(tonumber({}))", a.join(", ")), K::Int)
            }
            "rand" => ("math.random(0, 2147483647)".into(), K::Int),
            "srand" => (format!("math.randomseed({})", a.join(", ")), K::Void),
            "time" => ("os.time()".into(), K::Int),
            "clock" => ("os.clock()".into(), K::Num),
            "toupper" => (format!("string.upper({})", a.join(", ")), K::Str),
            "tolower" => (format!("string.lower({})", a.join(", ")), K::Str),
            "make_pair" => (format!("{{first = {}, second = {}}}", a[0], a[1]), K::Any),
            "move" | "forward" | "ref" | "cref" => (a[0].clone(), kinds[0].clone()),
            "milliseconds" => (format!("(({}) / 1000)", a[0]), K::Num),
            "seconds" => (format!("({})", a[0]), K::Num),
            "sleep_for" => (format!("task.wait({})", a[0]), K::Void),
            "wait" if !qualified => (format!("task.wait({})", a.join(", ")), K::Num),
            "puts" => (format!("print({})", a[0]), K::Void),
            "printf" => {
                let Some(E::Str(f)) = args.first() else {
                    return self.fail("printf needs a string literal format");
                };
                let mut fmt = fix_format(f);
                if fmt.ends_with("\\n") {
                    fmt.truncate(fmt.len() - 2);
                }
                let rest: Vec<String> = a[1..].to_vec();
                let call = if rest.is_empty() {
                    format!("print(string.format(\"{fmt}\"))")
                } else {
                    format!("print(string.format(\"{fmt}\", {}))", rest.join(", "))
                };
                (call, K::Void)
            }
            _ => return Ok(None),
        }))
    }

    fn method_call(&mut self, obj: &E, name: &str, args: &[E]) -> R<(String, K)> {
        // `std::cout.flush()` and friends are no-ops
        // user class method / static through an object
        let (oc, ok) = self.ex(obj)?;
        let oc = Self::wrap_recv(oc);
        let n = |g: &mut Self, i: usize| -> R<(String, K)> {
            match args.get(i) {
                Some(e) => g.ex(e),
                None => g.fail(format!("{name}() is missing an argument")),
            }
        };
        let is_cls = matches!(ok, K::Cls(_));
        if !is_cls {
            match name {
                "size" | "length" if args.is_empty() => {
                    return Ok(match ok {
                        K::Str | K::List(_) => (format!("#{oc}"), K::Int),
                        _ => {
                            self.used("size");
                            (format!("__size({oc})"), K::Int)
                        }
                    })
                }
                "empty" if args.is_empty() => {
                    self.used("size");
                    return Ok((format!("(__size({oc}) == 0)"), K::Bool));
                }
                "push_back" | "emplace_back" | "push" => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("table.insert({oc}, {a})"), K::Void));
                }
                "pop_back" => return Ok((format!("table.remove({oc})"), K::Void)),
                "clear" if args.is_empty() => return Ok((format!("table.clear({oc})"), K::Void)),
                "front" => return Ok((format!("{oc}[1]"), K::Any)),
                "back" => return Ok((format!("{oc}[#{oc}]"), K::Any)),
                "at" => {
                    let (i, ik) = n(self, 0)?;
                    return Ok((format!("{oc}[{}]", plus_one(&i, &ik)), K::Any));
                }
                "c_str" | "str" | "data" | "what" => return Ok((oc, K::Str)),
                "substr" => {
                    let (a, ak) = n(self, 0)?;
                    let from = plus_one(&a, &ak);
                    return Ok(if args.len() > 1 {
                        let (b, _) = n(self, 1)?;
                        (format!("string.sub({oc}, {from}, {a} + {b})"), K::Str)
                    } else {
                        (format!("string.sub({oc}, {from})"), K::Str)
                    });
                }
                "find" if !matches!(ok, K::Map(_)) => {
                    self.used("find");
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("__find({oc}, {a})"), K::Int));
                }
                "count" if matches!(ok, K::Map(_) | K::Any) && args.len() == 1 => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("({oc}[{a}] ~= nil and 1 or 0)"), K::Int));
                }
                "contains" if args.len() == 1 => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("({oc}[{a}] ~= nil)"), K::Bool));
                }
                "erase" if args.len() == 1 => {
                    // v.erase(v.begin() + i)
                    if let E::Bin("+", l, r) = &args[0] {
                        if matches!(&**l, E::Call(f, _) if matches!(&**f, E::Mem(_, m) if m == "begin"))
                        {
                            let (i, ik) = self.ex(r)?;
                            return Ok((
                                format!("table.remove({oc}, {})", plus_one(&i, &ik)),
                                K::Void,
                            ));
                        }
                    }
                    let (a, _) = n(self, 0)?;
                    self.used("erase");
                    return Ok((format!("__erase({oc}, {a})"), K::Void));
                }
                "Magnitude" => return Ok((format!("vector.magnitude({oc})"), K::Num)),
                "Unit" | "Normalize" | "Normalized" => {
                    return Ok((format!("vector.normalize({oc})"), K::Vec3))
                }
                "Dot" => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("vector.dot({oc}, {a})"), K::Num));
                }
                "Cross" => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("vector.cross({oc}, {a})"), K::Vec3));
                }
                "Distance" => {
                    let (a, _) = n(self, 0)?;
                    return Ok((format!("vector.magnitude({oc} - {a})"), K::Num));
                }
                "Lerp" if ok == K::Vec3 || ok == K::Any => {
                    let (a, _) = n(self, 0)?;
                    let (t, _) = n(self, 1)?;
                    return Ok((format!("({oc} + ({a} - {oc}) * {t})"), K::Vec3));
                }
                "flush" => return Ok(("nil".into(), K::Void)),
                _ => {}
            }
        }
        let parts = self.args_code(args)?;
        let (k, call) = match &ok {
            K::Cls(c) => match self.method_info(c, name) {
                Some((k, true, owner)) => (
                    k,
                    format!("{}.{name}({})", mangle(&owner), parts.join(", ")),
                ),
                Some((k, false, _)) => (k, format!("{oc}:{name}({})", parts.join(", "))),
                None => (K::Any, format!("{oc}:{name}({})", parts.join(", "))),
            },
            _ => {
                let k = match name {
                    "IsA" | "IsDescendantOf" | "IsAncestorOf" | "HasTag" | "IsPlaying" => K::Bool,
                    "GetChildren" | "GetDescendants" | "GetPlayers" | "GetTagged" => {
                        K::List(Box::new(K::Any))
                    }
                    "GetFullName" | "GetAttribute" | "JSONEncode" | "GenerateGUID" => K::Any,
                    _ => K::Any,
                };
                (k, format!("{oc}:{name}({})", parts.join(", ")))
            }
        };
        Ok((call, k))
    }
}

fn plus_one(code: &str, k: &K) -> String {
    if let Ok(n) = code.parse::<i64>() {
        return (n + 1).to_string();
    }
    match k {
        // string keys index tables directly
        K::Str => code.to_string(),
        K::Int | K::Num => format!("{code} + 1"),
        // unknown at compile time: C++ array index (0-based) or table key
        _ => format!("(type({code}) == \"number\" and {code} + 1 or {code})"),
    }
}

fn is_named(e: &E, name: &str) -> bool {
    match e {
        E::Id(n) => n == name,
        E::Scope(_, n) => n == name,
        _ => false,
    }
}

fn comma_list<'e>(e: &'e E, out: &mut Vec<&'e E>) {
    if let E::Bin(",", l, r) = e {
        comma_list(l, out);
        comma_list(r, out);
    } else {
        out.push(e);
    }
}

fn cout_chain<'e>(e: &'e E, items: &mut Vec<&'e E>) -> Option<bool> {
    match e {
        E::Bin("<<", l, r) => {
            let root = cout_chain(l, items)?;
            items.push(r);
            Some(root)
        }
        E::Id(n) | E::Scope(_, n) if matches!(n.as_str(), "cout" | "cerr" | "clog") => {
            Some(n != "cout")
        }
        _ => None,
    }
}

fn contains_flow(list: &[Stmt]) -> bool {
    list.iter().any(|s| match &s.s {
        S::Return(_) | S::Break | S::Continue => true,
        S::Block(b) => contains_flow(b),
        S::If(_, a, b) => {
            contains_flow(std::slice::from_ref(a))
                || b.as_ref()
                    .is_some_and(|b| contains_flow(std::slice::from_ref(b)))
        }
        S::While(_, b) | S::DoWhile(b, _) | S::For(_, _, _, b) | S::Each(_, _, _, b) => {
            // break/continue inside a nested loop are local to it; only a return escapes
            has_return(std::slice::from_ref(b))
        }
        S::Switch(_, cases) => cases.iter().any(|c| has_return(&c.body)),
        S::Try(a, _, b) => contains_flow(a) || contains_flow(b),
        _ => false,
    })
}

fn has_return(list: &[Stmt]) -> bool {
    list.iter().any(|s| match &s.s {
        S::Return(_) => true,
        S::Block(b) => has_return(b),
        S::If(_, a, b) => {
            has_return(std::slice::from_ref(a))
                || b.as_ref()
                    .is_some_and(|b| has_return(std::slice::from_ref(b)))
        }
        S::While(_, b) | S::DoWhile(b, _) | S::For(_, _, _, b) | S::Each(_, _, _, b) => {
            has_return(std::slice::from_ref(b))
        }
        S::Switch(_, cases) => cases.iter().any(|c| has_return(&c.body)),
        S::Try(a, _, b) => has_return(a) || has_return(b),
        _ => false,
    })
}

/// C printf length modifiers and `%u`/`%i` are not understood by Luau's string.format.
fn fix_format(f: &str) -> String {
    let chars: Vec<char> = f.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        out.push(chars[i]);
        if chars[i] == '%' && i + 1 < chars.len() {
            i += 1;
            if chars[i] == '%' {
                out.push('%');
                i += 1;
                continue;
            }
            while i < chars.len() && "-+ #0123456789.".contains(chars[i]) {
                out.push(chars[i]);
                i += 1;
            }
            while i < chars.len() && "hlLzjt".contains(chars[i]) {
                i += 1;
            }
            if i < chars.len() {
                out.push(match chars[i] {
                    'u' | 'i' => 'd',
                    c => c,
                });
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    out
}

fn helper(name: &str) -> &'static str {
    match name {
        "idiv" => "local function __idiv(a, b) if b == 0 then error(\"division by zero\", 2) end local q = a / b if q < 0 then return math.ceil(q) end return math.floor(q) end; ",
        "trunc" => "local function __trunc(x) if x < 0 then return math.ceil(x) end return math.floor(x) end; ",
        "add" => "local function __add(a, b) if type(a) == \"string\" or type(b) == \"string\" then return tostring(a) .. tostring(b) end return a + b end; ",
        "size" => "local function __size(x) if type(x) == \"string\" then return #x end local n = #x if n > 0 or next(x) == nil then return n end local c = 0 for _ in pairs(x) do c += 1 end return c end; ",
        "find" => "local function __find(s, x) local i = string.find(s, x, 1, true) if i then return i - 1 end return -1 end; ",
        "round" => "local function __round(x) if x < 0 then return -math.floor(-x + 0.5) end return math.floor(x + 0.5) end; ",
        "erase" => "local function __erase(t, k) t[k] = nil end; ",
        "reverse" => "local function __reverse(t) local n = #t for i = 1, n // 2 do t[i], t[n - i + 1] = t[n - i + 1], t[i] end end; ",
        _ => "",
    }
}
