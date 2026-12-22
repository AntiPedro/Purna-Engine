//! C++ game-script front-end: lexer, syntax diagnostics, and Purna VM lowering.

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Ident,
    Number,
    String,
    Op,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    text: String,
    line: usize,
}

fn tokenize(source: &str) -> Result<Vec<Token>, (usize, String)> {
    let mut out = Vec::new();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut line = 1usize;

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Preprocessor lines (#include, #pragma, #define) at start of line
        if b == b'#'
            && (source[..i]
                .rsplit('\n')
                .next()
                .is_none_or(|prefix| prefix.trim().is_empty()))
        {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Single-line comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Multi-line comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start_line = line;
            i += 2;
            let mut closed = false;
            while i + 1 < len {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err((start_line, "unclosed block comment /*".into()));
            }
            continue;
        }
        // String or char literal
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' && i + 1 < len {
                    if bytes[i + 1] == b'\n' {
                        line += 1;
                    }
                    i += 2;
                    continue;
                }
                if c == b'\n' {
                    break;
                }
                if c == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err((start_line, "unterminated string literal".into()));
            }
            let raw = &source[start..i];
            let text = if quote == b'\'' {
                format!("\"{}\"", &raw[1..raw.len() - 1])
            } else {
                raw.to_owned()
            };
            out.push(Token {
                kind: Kind::String,
                text,
                line: start_line,
            });
            continue;
        }
        // Number literal (including 0.5f, .5f, 10u, 10L)
        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            let raw = source[start..i].replace('_', "");
            let trimmed = raw.trim_end_matches(['f', 'F', 'l', 'L', 'u', 'U']);
            let text = if trimmed.starts_with('.') {
                format!("0{trimmed}")
            } else {
                trimmed.to_owned()
            };
            out.push(Token {
                kind: Kind::Number,
                text,
                line,
            });
            continue;
        }
        // Identifier
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Token {
                kind: Kind::Ident,
                text: source[start..i].to_owned(),
                line,
            });
            continue;
        }
        // Two-character operators
        if i + 1 < len {
            let two = &source[i..i + 2];
            if matches!(
                two,
                "::" | "->"
                    | "&&"
                    | "||"
                    | "=="
                    | "!="
                    | "<="
                    | ">="
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "++"
                    | "--"
                    | "<<"
                    | ">>"
            ) {
                out.push(Token {
                    kind: Kind::Op,
                    text: two.to_owned(),
                    line,
                });
                i += 2;
                continue;
            }
        }
        // Single-character punctuation/operator
        let ch = source[i..].chars().next().unwrap();
        out.push(Token {
            kind: Kind::Op,
            text: ch.to_string(),
            line,
        });
        i += ch.len_utf8();
    }

    Ok(out)
}

/// Returns `true` when `source` should be compiled as C++ (default for Purna scripts).
pub fn is_cpp(source: &str) -> bool {
    let Ok(tokens) = tokenize(source) else {
        // If there is a C++ style comment/string error, let C++ diagnostics report it.
        return !source.contains("--");
    };
    let has_luau_marker = tokens.iter().enumerate().any(|(idx, t)| {
        t.kind == Kind::Ident
            && matches!(
                t.text.as_str(),
                "local" | "elseif" | "then" | "repeat" | "until" | "end"
            )
            || (t.kind == Kind::Ident
                && t.text == "function"
                && tokens.get(idx + 1).is_some_and(|n| {
                    n.kind == Kind::Ident || n.text == "(" || n.text == ":" || n.text == "."
                }))
    });
    if has_luau_marker || source.lines().any(|l| l.trim_start().starts_with("--")) {
        return false;
    }
    true
}

/// 1-based C++ syntax diagnostic without executing project code.
pub fn syntax_error(name: &str, source: &str) -> Option<(usize, String)> {
    let tokens = match tokenize(source) {
        Ok(t) => t,
        Err((line, msg)) => return Some((line, format!("{name}:{line}  {msg}"))),
    };
    let mut stack: Vec<(char, usize)> = Vec::new();
    for tok in &tokens {
        if tok.kind != Kind::Op {
            continue;
        }
        match tok.text.as_str() {
            "(" => stack.push((')', tok.line)),
            "[" => stack.push((']', tok.line)),
            "{" => stack.push(('}', tok.line)),
            ")" | "]" | "}" => {
                let ch = tok.text.chars().next().unwrap();
                match stack.pop() {
                    Some((exp, _)) if exp == ch => {}
                    Some((exp, _)) => {
                        return Some((
                            tok.line,
                            format!("{name}:{}  expected '{exp}', found '{ch}'", tok.line),
                        ));
                    }
                    None => {
                        return Some((
                            tok.line,
                            format!("{name}:{}  unexpected '{ch}'", tok.line),
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    if let Some((exp, line)) = stack.pop() {
        return Some((line, format!("{name}:{line}  unclosed delimiter, expected '{exp}'")));
    }
    None
}

fn is_type_keyword(s: &str) -> bool {
    matches!(
        s,
        "void"
            | "auto"
            | "int"
            | "float"
            | "double"
            | "bool"
            | "char"
            | "short"
            | "long"
            | "unsigned"
            | "size_t"
            | "string"
            | "Vector3"
            | "Color3"
            | "CFrame"
            | "TweenInfo"
            | "Instance"
            | "Part"
            | "Model"
            | "Sound"
            | "Humanoid"
            | "Animator"
            | "Animation"
            | "ParticleEmitter"
            | "Players"
            | "TweenService"
            | "RunService"
            | "UserInputService"
            | "CollectionService"
            | "Debris"
    )
}

fn is_static_namespace(s: &str) -> bool {
    matches!(
        s,
        "Instance"
            | "Vector3"
            | "Color3"
            | "CFrame"
            | "TweenInfo"
            | "Enum"
            | "Task"
            | "task"
            | "math"
            | "string"
            | "table"
            | "vector"
            | "std"
            | "Purna"
    )
}

fn default_for_type(ty: &str) -> &'static str {
    match ty {
        "bool" => "false",
        "string" | "std::string" => "\"\"",
        "Vector3" => "Vector3.zero",
        "Color3" => "Color3.new(1, 1, 1)",
        "CFrame" => "CFrame.new()",
        "int" | "float" | "double" | "long" | "short" | "size_t" | "unsigned" => "0",
        _ => "nil",
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    has_on_start: bool,
    has_on_update: bool,
    has_on_heartbeat: bool,
    has_on_render: bool,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            has_on_start: false,
            has_on_update: false,
            has_on_heartbeat: false,
            has_on_render: false,
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn peek(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn is_op(&self, op: &str) -> bool {
        self.peek(0)
            .is_some_and(|t| t.kind == Kind::Op && t.text == op)
    }

    fn is_ident(&self, id: &str) -> bool {
        self.peek(0)
            .is_some_and(|t| t.kind == Kind::Ident && t.text == id)
    }

    fn eat_op(&mut self, op: &str) -> bool {
        if self.is_op(op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_ident(&mut self, id: &str) -> bool {
        if self.is_ident(id) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn match_paren_range(&self, open_idx: usize) -> Option<usize> {
        let open = self.tokens.get(open_idx)?;
        let close = match open.text.as_str() {
            "(" => ")",
            "[" => "]",
            "{" => "}",
            _ => return None,
        };
        let mut depth = 0usize;
        for idx in open_idx..self.tokens.len() {
            let t = &self.tokens[idx];
            if t.kind == Kind::Op {
                if t.text == open.text {
                    depth += 1;
                } else if t.text == close {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
            }
        }
        None
    }

    /// Consumes a C++ type prefix (e.g. `const std::string&`, `Instance*`, `auto`) if present.
    fn try_consume_type(&mut self) -> Option<String> {
        let save = self.pos;
        while self.eat_ident("const") || self.eat_ident("static") || self.eat_ident("inline") {}
        let mut base = if self.is_ident("std")
            && self.peek(1).is_some_and(|t| t.text == "::")
            && self.peek(2).is_some_and(|t| t.text == "string")
        {
            self.pos += 3;
            "std::string".to_owned()
        } else if let Some(t) = self.peek(0).filter(|t| t.kind == Kind::Ident && is_type_keyword(&t.text)) {
            let name = t.text.clone();
            self.pos += 1;
            name
        } else {
            self.pos = save;
            return None;
        };
        // Handle template args on type e.g. std::vector<int>
        if self.is_op("<") {
            let mut depth = 0usize;
            let mut idx = self.pos;
            while idx < self.tokens.len() {
                if self.tokens[idx].text == "<" {
                    depth += 1;
                } else if self.tokens[idx].text == ">" {
                    depth -= 1;
                    if depth == 0 {
                        self.pos = idx + 1;
                        break;
                    }
                } else if matches!(self.tokens[idx].text.as_str(), ";" | "{" | "(") {
                    break;
                }
                idx += 1;
            }
        }
        while self.eat_op("*") || self.eat_op("&") {}
        if base == "unsigned" && self.is_ident("int") {
            self.pos += 1;
            base = "int".into();
        }
        Some(base)
    }

    fn looks_like_function_def(&self) -> bool {
        let mut probe = Parser::new(self.tokens[self.pos..].to_vec());
        if probe.try_consume_type().is_none() {
            return false;
        }
        let Some(name) = probe.next() else {
            return false;
        };
        if name.kind != Kind::Ident || !probe.is_op("(") {
            return false;
        }
        let Some(close) = probe.match_paren_range(probe.pos) else {
            return false;
        };
        probe
            .tokens
            .get(close + 1)
            .is_some_and(|t| t.kind == Kind::Op && t.text == "{")
    }

    fn looks_like_var_decl(&self) -> bool {
        let mut probe = Parser::new(self.tokens[self.pos..].to_vec());
        if probe.try_consume_type().is_none() {
            return false;
        }
        let Some(name) = probe.next() else {
            return false;
        };
        if name.kind != Kind::Ident {
            return false;
        }
        probe.is_op("=") || probe.is_op(";") || probe.is_op(",") || probe.is_op("{")
    }

    fn parse_param_list(&mut self) -> Vec<String> {
        let mut params = Vec::new();
        if !self.eat_op("(") {
            return params;
        }
        while !self.eof() && !self.is_op(")") {
            let _ty = self.try_consume_type();
            if let Some(tok) = self.next() {
                if tok.kind == Kind::Ident && tok.text != "void" {
                    params.push(tok.text);
                }
            }
            // Skip optional default value `= expr`
            if self.eat_op("=") {
                let mut depth = 0usize;
                while !self.eof() {
                    if self.is_op("(") {
                        depth += 1;
                    } else if self.is_op(")") {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    } else if self.is_op(",") && depth == 0 {
                        break;
                    }
                    self.pos += 1;
                }
            }
            self.eat_op(",");
        }
        self.eat_op(")");
        params
    }

    fn parse_program(&mut self) -> String {
        let mut out = String::new();
        while !self.eof() {
            if self.eat_ident("using") {
                while !self.eof() && !self.eat_op(";") {
                    self.pos += 1;
                }
                continue;
            }
            if self.looks_like_function_def() {
                out.push_str(&self.parse_function_def());
                out.push('\n');
            } else {
                out.push_str(&self.parse_stmt());
                out.push('\n');
            }
        }
        if self.has_on_start {
            out.push_str("OnStart()\n");
        }
        if self.has_on_render {
            out.push_str("game:GetService('RunService').RenderStepped:Connect(OnRenderStepped)\n");
        }
        if self.has_on_heartbeat {
            out.push_str("game:GetService('RunService').Heartbeat:Connect(OnHeartbeat)\n");
        }
        if self.has_on_update {
            out.push_str("return OnUpdate\n");
        }
        out
    }

    fn parse_function_def(&mut self) -> String {
        let _ret = self.try_consume_type();
        let name = self.next().map(|t| t.text).unwrap_or_default();
        match name.as_str() {
            "OnStart" => self.has_on_start = true,
            "OnUpdate" => self.has_on_update = true,
            "OnHeartbeat" => self.has_on_heartbeat = true,
            "OnRenderStepped" => self.has_on_render = true,
            _ => {}
        }
        let params = self.parse_param_list();
        let body = self.parse_block();
        format!("local function {name}({})\n{body}\nend", params.join(", "))
    }

    fn parse_block(&mut self) -> String {
        if !self.eat_op("{") {
            return self.parse_stmt();
        }
        let mut lines = Vec::new();
        while !self.eof() && !self.is_op("}") {
            lines.push(self.parse_stmt());
        }
        self.eat_op("}");
        lines.join("\n")
    }

    fn parse_stmt(&mut self) -> String {
        if self.eat_op(";") {
            return String::new();
        }
        if self.is_op("{") {
            let body = self.parse_block();
            return format!("do\n{body}\nend");
        }
        if self.eat_ident("if") {
            let cond = self.parse_paren_expr();
            let then_body = self.parse_block();
            let mut out = format!("if {cond} then\n{then_body}");
            while self.eat_ident("else") {
                if self.eat_ident("if") {
                    let c2 = self.parse_paren_expr();
                    let b2 = self.parse_block();
                    out.push_str(&format!("\nelseif {c2} then\n{b2}"));
                } else {
                    let else_body = self.parse_block();
                    out.push_str(&format!("\nelse\n{else_body}"));
                    break;
                }
            }
            out.push_str("\nend");
            return out;
        }
        if self.eat_ident("while") {
            let cond = self.parse_paren_expr();
            let body = self.parse_block();
            return format!("while {cond} do\n{body}\nend");
        }
        if self.eat_ident("for") {
            return self.parse_for();
        }
        if self.eat_ident("return") {
            if self.eat_op(";") {
                return "return".into();
            }
            let expr = self.parse_expr_until(&[";", "}"]);
            self.eat_op(";");
            return format!("return {expr}");
        }
        if self.eat_ident("break") {
            self.eat_op(";");
            return "break".into();
        }
        if self.eat_ident("continue") {
            self.eat_op(";");
            return "continue".into();
        }
        // std::cout << ... << std::endl; / std::cerr << ...;
        if self.is_ident("std")
            && self.peek(1).is_some_and(|t| t.text == "::")
            && self
                .peek(2)
                .is_some_and(|t| t.text == "cout" || t.text == "cerr")
        {
            let is_err = self.peek(2).is_some_and(|t| t.text == "cerr");
            self.pos += 3;
            let mut parts = Vec::new();
            while self.eat_op("<<") {
                let expr = self.parse_expr_until(&["<<", ";", "}"]);
                if expr != "std.endl" && expr != "endl" && !expr.is_empty() {
                    parts.push(expr);
                }
            }
            self.eat_op(";");
            let fn_name = if is_err { "warn" } else { "print" };
            if parts.is_empty() {
                return format!("{fn_name}(\"\")");
            }
            let joined = parts
                .into_iter()
                .map(|p| format!("tostring({p})"))
                .collect::<Vec<_>>()
                .join(" .. ");
            return format!("{fn_name}({joined})");
        }
        if self.looks_like_var_decl() {
            return self.parse_var_decl();
        }
        // Expression statement (including x++, ++x, assignments, calls)
        let expr = self.parse_expr_until(&[";", "}"]);
        self.eat_op(";");
        expr
    }

    fn parse_var_decl(&mut self) -> String {
        let ty = self.try_consume_type().unwrap_or_else(|| "auto".into());
        let mut names = Vec::new();
        let mut vals = Vec::new();
        loop {
            let Some(id) = self.next() else { break };
            names.push(id.text);
            if self.eat_op("=") {
                vals.push(self.parse_expr_until(&[",", ";", "}"]));
            } else if self.is_op("{") {
                vals.push(self.parse_brace_init());
            } else {
                vals.push(default_for_type(&ty).to_owned());
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.eat_op(";");
        format!("local {} = {}", names.join(", "), vals.join(", "))
    }

    fn parse_for(&mut self) -> String {
        if !self.eat_op("(") {
            return String::new();
        }
        let close = self
            .match_paren_range(self.pos - 1)
            .unwrap_or(self.tokens.len());
        let header = self.tokens[self.pos..close].to_vec();
        self.pos = (close + 1).min(self.tokens.len());

        // Range-based for: `for (auto item : list)`
        let has_semicolon = header.iter().any(|t| t.kind == Kind::Op && t.text == ";");
        if !has_semicolon {
            if let Some(colon_idx) = header.iter().position(|t| t.kind == Kind::Op && t.text == ":")
            {
                let mut lp = Parser::new(header[..colon_idx].to_vec());
                let _ = lp.try_consume_type();
                let var = lp.next().map(|t| t.text).unwrap_or_else(|| "_item".into());
                let mut rp = Parser::new(header[colon_idx + 1..].to_vec());
                let range = rp.parse_expr_until(&[]);
                let body = self.parse_block();
                return format!("for _, {var} in ipairs({range}) do\n{body}\nend");
            }
        }

        // C-style `for (init; cond; step)`
        let sections: Vec<Vec<Token>> = header
            .split(|t| t.kind == Kind::Op && t.text == ";")
            .map(<[Token]>::to_vec)
            .collect();
        let init_toks = sections.first().cloned().unwrap_or_default();
        let cond_toks = sections.get(1).cloned().unwrap_or_default();
        let step_toks = sections.get(2).cloned().unwrap_or_default();

        // Fast-path numeric loop: `int i = A; i < B; i++` or `i <= B`
        if let Some((var, start, end_expr, step_expr)) =
            try_numeric_for(&init_toks, &cond_toks, &step_toks)
        {
            let body = self.parse_block();
            if step_expr == "1" {
                return format!("for {var} = {start}, {end_expr} do\n{body}\nend");
            }
            return format!("for {var} = {start}, {end_expr}, {step_expr} do\n{body}\nend");
        }

        let mut init_p = Parser::new(init_toks);
        let init_s = if init_p.looks_like_var_decl() {
            init_p.parse_var_decl()
        } else {
            init_p.parse_expr_until(&[])
        };
        let mut cond_p = Parser::new(cond_toks);
        let cond_s = if cond_p.tokens.is_empty() {
            "true".into()
        } else {
            cond_p.parse_expr_until(&[])
        };
        let mut step_p = Parser::new(step_toks);
        let step_s = step_p.parse_expr_until(&[]);
        let body = self.parse_block();
        format!("do\n{init_s}\nwhile {cond_s} do\n{body}\n{step_s}\nend\nend")
    }

    fn parse_paren_expr(&mut self) -> String {
        if !self.eat_op("(") {
            return "true".into();
        }
        let close = self
            .match_paren_range(self.pos - 1)
            .unwrap_or(self.tokens.len());
        let inner = self.tokens[self.pos..close].to_vec();
        self.pos = (close + 1).min(self.tokens.len());
        let mut p = Parser::new(inner);
        p.parse_expr_until(&[])
    }

    fn parse_brace_init(&mut self) -> String {
        if !self.eat_op("{") {
            return "{}".into();
        }
        let close = self
            .match_paren_range(self.pos - 1)
            .unwrap_or(self.tokens.len());
        let inner = self.tokens[self.pos..close].to_vec();
        self.pos = (close + 1).min(self.tokens.len());
        let mut p = Parser::new(inner);
        let mut items = Vec::new();
        while !p.eof() {
            if p.eat_op("{") {
                // Dict entry: {"Key", value}
                let k = p.parse_expr_until(&[","]);
                p.eat_op(",");
                let v = p.parse_expr_until(&["}"]);
                p.eat_op("}");
                items.push(format!("[{k}] = {v}"));
            } else {
                let item = p.parse_expr_until(&[","]);
                if !item.is_empty() {
                    items.push(item);
                }
            }
            p.eat_op(",");
        }
        format!("{{{}}}", items.join(", "))
    }

    fn parse_expr_until(&mut self, stops: &[&str]) -> String {
        let mut raw_parts: Vec<(String, bool)> = Vec::new(); // (rendered, is_stringish)
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;

        while !self.eof() {
            let tok = self.peek(0).unwrap().clone();
            if paren_depth == 0
                && bracket_depth == 0
                && tok.kind == Kind::Op
                && stops.contains(&tok.text.as_str())
            {
                break;
            }
            if tok.kind == Kind::Op && tok.text == "(" {
                // Check C-style cast e.g. `(float)x`
                if let Some(close) = self.match_paren_range(self.pos) {
                    if close == self.pos + 2
                        && is_type_keyword(&self.tokens[self.pos + 1].text)
                        && self.tokens.get(close + 1).is_some_and(|n| {
                            matches!(n.kind, Kind::Ident | Kind::Number) || n.text == "("
                        })
                    {
                        self.pos = close + 1;
                        continue;
                    }
                }
                paren_depth += 1;
                raw_parts.push(("(".into(), false));
                self.pos += 1;
                continue;
            }
            if tok.kind == Kind::Op && tok.text == ")" {
                if paren_depth == 0 {
                    break;
                }
                paren_depth -= 1;
                raw_parts.push((")".into(), false));
                self.pos += 1;
                continue;
            }
            if tok.kind == Kind::Op && tok.text == "[" {
                // Check C++ lambda: `[&](args){body}` or `[=](args){body}` or `[](){body}`
                if let Some(close_br) = self.match_paren_range(self.pos) {
                    if self.tokens.get(close_br + 1).is_some_and(|t| t.text == "(") {
                        if let Some(close_par) = self.match_paren_range(close_br + 1) {
                            if self.tokens.get(close_par + 1).is_some_and(|t| t.text == "{") {
                                self.pos = close_br + 1;
                                let params = self.parse_param_list();
                                let body = self.parse_block();
                                raw_parts.push((
                                    format!("function({})\n{body}\nend", params.join(", ")),
                                    false,
                                ));
                                continue;
                            }
                        }
                    }
                }
                bracket_depth += 1;
                raw_parts.push(("[".into(), false));
                self.pos += 1;
                continue;
            }
            if tok.kind == Kind::Op && tok.text == "]" {
                if bracket_depth == 0 {
                    break;
                }
                bracket_depth -= 1;
                raw_parts.push(("]".into(), false));
                self.pos += 1;
                continue;
            }

            // Ternary operator `cond ? a : b`
            if tok.kind == Kind::Op && tok.text == "?" && paren_depth == 0 && bracket_depth == 0 {
                let cond = join_expr(&raw_parts);
                raw_parts.clear();
                self.pos += 1;
                let a = self.parse_expr_until(&[":"]);
                self.eat_op(":");
                let b = self.parse_expr_until(stops);
                raw_parts.push((
                    format!("((function() if ({cond}) then return ({a}) else return ({b}) end end)())"),
                    false,
                ));
                break;
            }

            // Dict{...} / List{...}
            if tok.kind == Kind::Ident
                && matches!(tok.text.as_str(), "Dict" | "List")
                && self.peek(1).is_some_and(|t| t.text == "{")
            {
                self.pos += 1;
                let tbl = self.parse_brace_init();
                raw_parts.push((tbl, false));
                continue;
            }

            // Standalone `{...}` initializer
            if tok.kind == Kind::Op && tok.text == "{" && paren_depth == 0 && bracket_depth == 0 {
                let tbl = self.parse_brace_init();
                raw_parts.push((tbl, false));
                continue;
            }

            // Prefix ++ / --
            if tok.kind == Kind::Op
                && matches!(tok.text.as_str(), "++" | "--")
                && self.peek(1).is_some_and(|n| n.kind == Kind::Ident)
            {
                let op = if tok.text == "++" { "+=" } else { "-=" };
                self.pos += 1;
                let id = self.next().unwrap().text;
                raw_parts.push((format!("{id} {op} 1"), false));
                continue;
            }

            // Postfix ++ / --
            if tok.kind == Kind::Op
                && matches!(tok.text.as_str(), "++" | "--")
                && !raw_parts.is_empty()
            {
                let op = if tok.text == "++" { "+=" } else { "-=" };
                self.pos += 1;
                let prev = raw_parts.pop().unwrap().0;
                raw_parts.push((format!("{prev} {op} 1"), false));
                continue;
            }

            // `std::...`
            if tok.kind == Kind::Ident
                && tok.text == "std"
                && self.peek(1).is_some_and(|t| t.text == "::")
            {
                self.pos += 2;
                let member = self.next().map(|t| t.text).unwrap_or_default();
                let mapped = match member.as_str() {
                    "to_string" => "tostring",
                    "format" => "string.format",
                    "abs" | "min" | "max" | "clamp" | "sin" | "cos" | "tan" | "sqrt" | "floor"
                    | "ceil" | "round" | "pow" | "fmod" | "atan2" | "asin" | "acos" => {
                        raw_parts.push((format!("math.{member}"), false));
                        continue;
                    }
                    other => {
                        raw_parts.push((format!("std.{other}"), false));
                        continue;
                    }
                };
                raw_parts.push((mapped.into(), mapped == "tostring" || mapped == "string.format"));
                continue;
            }

            // `Namespace::Member` (with optional `<T>` template argument)
            if tok.kind == Kind::Ident && self.peek(1).is_some_and(|t| t.text == "::") {
                let ns = tok.text.clone();
                self.pos += 2;
                let member = self.next().map(|t| t.text).unwrap_or_default();
                let mapped = map_static_member(&ns, &member);
                // Check `<T>(args)` e.g. `Instance::New<Part>(workspace)`
                if self.is_op("<") && self.is_template_call_at(self.pos) {
                    let close_ang = self.find_matching_angle(self.pos).unwrap();
                    let type_arg = self.tokens[self.pos + 1..close_ang]
                        .iter()
                        .map(|t| t.text.as_str())
                        .collect::<Vec<_>>()
                        .join("");
                    self.pos = close_ang + 1;
                    if self.eat_op("(") {
                        let args_close = self.match_paren_range(self.pos - 1).unwrap_or(self.pos);
                        let inner = self.tokens[self.pos..args_close].to_vec();
                        self.pos = (args_close + 1).min(self.tokens.len());
                        let mut ap = Parser::new(inner);
                        let rest_args = ap.parse_expr_until(&[]);
                        if rest_args.is_empty() {
                            raw_parts.push((format!("{mapped}(\"{type_arg}\")"), false));
                        } else {
                            raw_parts.push((format!("{mapped}(\"{type_arg}\", {rest_args})"), false));
                        }
                        continue;
                    }
                }
                raw_parts.push((mapped, false));
                continue;
            }

            // `->` or `.` member access, with `->Method(args)` / `->GetService<Players>()`
            if tok.kind == Kind::Op && matches!(tok.text.as_str(), "->" | ".") {
                let is_arrow = tok.text == "->";
                self.pos += 1;
                if let Some(member) = self.next() {
                    // Check template method call `->GetService<Players>()`
                    if self.is_op("<") && self.is_template_call_at(self.pos) {
                        let close_ang = self.find_matching_angle(self.pos).unwrap();
                        let type_arg = self.tokens[self.pos + 1..close_ang]
                            .iter()
                            .map(|t| t.text.as_str())
                            .collect::<Vec<_>>()
                            .join("");
                        self.pos = close_ang + 1;
                        if self.eat_op("(") {
                            let args_close =
                                self.match_paren_range(self.pos - 1).unwrap_or(self.pos);
                            let inner = self.tokens[self.pos..args_close].to_vec();
                            self.pos = (args_close + 1).min(self.tokens.len());
                            let mut ap = Parser::new(inner);
                            let rest_args = ap.parse_expr_until(&[]);
                            if rest_args.is_empty() {
                                raw_parts.push((
                                    format!(":{}({:?})", member.text, type_arg),
                                    false,
                                ));
                            } else {
                                raw_parts.push((
                                    format!(":{}({:?}, {rest_args})", member.text, type_arg),
                                    false,
                                ));
                            }
                            continue;
                        }
                    }
                    if matches!(member.text.as_str(), "size" | "length" | "empty")
                        && self.is_op("(")
                        && self.peek(1).is_some_and(|t| t.text == ")")
                        && !raw_parts.is_empty()
                    {
                        self.pos += 2;
                        let target = join_expr(&raw_parts);
                        raw_parts.clear();
                        if member.text == "empty" {
                            raw_parts.push((format!("(#({target}) == 0)"), false));
                        } else {
                            raw_parts.push((format!("(#({target}))"), false));
                        }
                        continue;
                    }
                    let prev_is_ns = raw_parts
                        .last()
                        .is_some_and(|(s, _)| is_static_namespace(s));
                    let next_is_call = self.is_op("(");
                    if next_is_call && (is_arrow || !prev_is_ns) {
                        raw_parts.push((format!(":{}", member.text), false));
                    } else {
                        raw_parts.push((format!(".{}", member.text), false));
                    }
                }
                continue;
            }

            // Constructor syntax `Vector3(x, y, z)` / `Color3(r, g, b)` / `CFrame(x, y, z)` / `TweenInfo(t)`
            if tok.kind == Kind::Ident
                && matches!(
                    tok.text.as_str(),
                    "Vector3" | "Color3" | "CFrame" | "TweenInfo"
                )
                && self.peek(1).is_some_and(|t| t.text == "(")
            {
                self.pos += 1;
                raw_parts.push((format!("{}.new", tok.text), false));
                continue;
            }

            // `TextFormat(...)` helper -> `string.format(...)`
            if tok.kind == Kind::Ident && tok.text == "TextFormat" {
                self.pos += 1;
                raw_parts.push(("string.format".into(), true));
                continue;
            }

            // `+` string concatenation vs numeric/vector addition
            if tok.kind == Kind::Op && tok.text == "+" {
                let left_str = raw_parts.last().is_some_and(|(_, s)| *s);
                let right_str = self.peek(1).is_some_and(|n| {
                    n.kind == Kind::String
                        || (n.kind == Kind::Ident
                            && matches!(n.text.as_str(), "std" | "TextFormat" | "tostring"))
                });
                self.pos += 1;
                if left_str || right_str {
                    raw_parts.push(("..".into(), true));
                } else {
                    raw_parts.push(("+".into(), false));
                }
                continue;
            }

            // General token mapping
            self.pos += 1;
            let mapped = match (tok.kind, tok.text.as_str()) {
                (Kind::Ident, "nullptr" | "NULL") => ("nil".into(), false),
                (Kind::Op, "!=") => ("~=".into(), false),
                (Kind::Op, "&&") => ("and".into(), false),
                (Kind::Op, "||") => ("or".into(), false),
                (Kind::Op, "!") => ("not ".into(), false),
                (Kind::String, s) => (s.to_owned(), true),
                (_, s) => (s.to_owned(), false),
            };
            raw_parts.push(mapped);
        }

        join_expr(&raw_parts)
    }

    fn is_template_call_at(&self, idx: usize) -> bool {
        let Some(close) = self.find_matching_angle(idx) else {
            return false;
        };
        self.tokens.get(close + 1).is_some_and(|t| t.text == "(")
    }

    fn find_matching_angle(&self, open_idx: usize) -> Option<usize> {
        let mut depth = 0usize;
        for idx in open_idx..self.tokens.len() {
            let t = &self.tokens[idx];
            if t.kind == Kind::Op {
                if t.text == "<" {
                    depth += 1;
                } else if t.text == ">" {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                } else if !matches!(t.text.as_str(), "::" | ",") {
                    return None;
                }
            } else if t.kind != Kind::Ident {
                return None;
            }
        }
        None
    }
}

fn map_static_member(ns: &str, member: &str) -> String {
    match (ns, member) {
        ("Instance", "New") => "Instance.new".into(),
        ("Vector3", "New") => "Vector3.new".into(),
        ("Vector3", "Zero") => "Vector3.zero".into(),
        ("Vector3", "One") => "Vector3.one".into(),
        ("Vector3", "XAxis") => "Vector3.xAxis".into(),
        ("Vector3", "YAxis") => "Vector3.yAxis".into(),
        ("Vector3", "ZAxis") => "Vector3.zAxis".into(),
        ("Vector3", "Magnitude") => "vector.magnitude".into(),
        ("Vector3", "Normalize") => "vector.normalize".into(),
        ("Color3", "New") => "Color3.new".into(),
        ("Color3", "FromRGB") => "Color3.fromRGB".into(),
        ("CFrame", "New") => "CFrame.new".into(),
        ("CFrame", "Angles") => "CFrame.Angles".into(),
        ("CFrame", "LookAt") => "CFrame.lookAt".into(),
        ("TweenInfo", "New") => "TweenInfo.new".into(),
        ("Task", "Wait") => "task.wait".into(),
        ("Task", "Delay") => "task.delay".into(),
        ("Task", "Spawn") => "task.spawn".into(),
        ("Task", "Defer") => "task.defer".into(),
        ("Task", "Cancel") => "task.cancel".into(),
        _ => format!("{ns}.{member}"),
    }
}

fn join_expr(parts: &[(String, bool)]) -> String {
    let mut out = String::new();
    for (idx, (tok, _)) in parts.iter().enumerate() {
        if idx > 0 {
            let prev = &parts[idx - 1].0;
            let no_space_before = matches!(tok.as_str(), "(" | ")" | "[" | "]" | ",")
                || tok.starts_with('.')
                || tok.starts_with(':');
            let no_space_after = matches!(prev.as_str(), "(" | "[")
                || prev.ends_with("not ");
            let call_paren = tok == "("
                && !matches!(prev.as_str(), "and" | "or" | "not " | "return" | "if" | "elseif" | "while");
            if (!no_space_before && !no_space_after) || (tok == "(" && !call_paren) {
                out.push(' ');
            }
        }
        out.push_str(tok);
    }
    out
}

fn try_numeric_for(
    init: &[Token],
    cond: &[Token],
    step: &[Token],
) -> Option<(String, String, String, String)> {
    let mut ip = Parser::new(init.to_vec());
    let _ = ip.try_consume_type();
    let var = ip.next().filter(|t| t.kind == Kind::Ident)?.text;
    if !ip.eat_op("=") {
        return None;
    }
    let start = ip.parse_expr_until(&[]);

    if cond.len() < 3 || cond[0].text != var {
        return None;
    }
    let cmp = cond[1].text.as_str();
    if !matches!(cmp, "<" | "<=" | ">" | ">=") {
        return None;
    }
    let mut cp = Parser::new(cond[2..].to_vec());
    let bound = cp.parse_expr_until(&[]);

    let step_val = if step.len() == 2
        && ((step[0].text == var && step[1].text == "++")
            || (step[0].text == "++" && step[1].text == var))
    {
        "1".to_owned()
    } else if step.len() == 2
        && ((step[0].text == var && step[1].text == "--")
            || (step[0].text == "--" && step[1].text == var))
    {
        "-1".to_owned()
    } else if step.len() >= 3 && step[0].text == var && step[1].text == "+=" {
        Parser::new(step[2..].to_vec()).parse_expr_until(&[])
    } else if step.len() >= 3 && step[0].text == var && step[1].text == "-=" {
        format!("-({})", Parser::new(step[2..].to_vec()).parse_expr_until(&[]))
    } else {
        return None;
    };

    let end_expr = match cmp {
        "<" => format!("({bound}) - 1"),
        ">" => format!("({bound}) + 1"),
        "<=" | ">=" => bound,
        _ => return None,
    };
    Some((var, start, end_expr, step_val))
}

/// Transpiles a Purna C++ game script into sandboxed Purna VM bytecode source.
pub fn transpile(source: &str) -> Result<String, String> {
    if let Some((_, msg)) = syntax_error("Script", source) {
        return Err(msg);
    }
    let tokens = tokenize(source).map_err(|(_, m)| m)?;
    let mut parser = Parser::new(tokens);
    Ok(parser.parse_program())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cpp_vs_luau() {
        assert!(is_cpp("#include <Purna.hpp>\nvoid OnStart() { print(\"hi\"); }"));
        assert!(is_cpp("auto p = Instance::New(\"Part\", workspace);"));
        assert!(!is_cpp("local x = 1\nif x == 1 then print(x) end"));
        assert!(!is_cpp("-- comment\nreturn function(dt) end"));
    }

    #[test]
    fn reports_syntax_errors_with_lines() {
        assert!(syntax_error("Hero", "void OnStart() {\n  print(\"ok\");\n}").is_none());
        let err = syntax_error("Hero", "void OnStart() {\n  print(\"unclosed);\n}").unwrap();
        assert_eq!(err.0, 2);
        let err2 = syntax_error("Hero", "void OnStart() {\n  if (true) {\n}").unwrap();
        assert_eq!(err2.0, 1);
    }

    #[test]
    fn transpiles_cpp_game_script() {
        let cpp = r#"
        #include <Purna.hpp>
        using namespace Purna;

        int score = 0;
        void OnStart() {
            auto p = Instance::New("Part", workspace);
            p->Color = Color3::FromRGB(255, 100, 50);
            p->Position = Vector3(0, 5, 0);
            std::cout << "Coin" << std::to_string(1) << std::endl;
        }
        void OnUpdate(float dt) {
            score += 1;
        }
        "#;
        let out = transpile(cpp).unwrap();
        assert!(out.contains("local score = 0"));
        assert!(out.contains("local function OnStart()"));
        assert!(out.contains("Instance.new(\"Part\", workspace)"));
        assert!(out.contains("Color3.fromRGB(255, 100, 50)"));
        assert!(out.contains("Vector3.new(0, 5, 0)"));
        assert!(out.contains("OnStart()"));
        assert!(out.contains("return OnUpdate"));
    }
}
