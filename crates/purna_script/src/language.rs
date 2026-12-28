//! Purna 0.1. A line-oriented front end for the existing C++20 game ABI.
//! No user expression is inserted into generated code without parsing.
use std::collections::HashMap;
use std::fmt::Write;

pub const TEMPLATE: &str = r#"#!purna
başla
    parça kutu
    konum kutu 8 4 0
    boyut kutu 3 3 3
    renk kutu 255 143 46
    sabitle kutu evet
son

güncelle
    basılı D
        hız kutu 6 0 0
    son
    basılı A
        hız kutu -6 0 0
    son
    basınca E
        konum kutu 8 4 0
        yaz "Kutu başlangıca döndü"
    son
son
"#;

pub fn recognizes(source: &str) -> bool {
    source
        .trim_start()
        .lines()
        .next()
        .is_some_and(|s| s.trim() == "#!purna")
}

#[derive(Default)]
struct Program {
    parts: HashMap<String, usize>,
    start: bool,
    update: bool,
    in_update: bool,
    blocks: Vec<usize>,
    declarations: String,
    code: String,
}

fn literal(s: &str) -> String {
    let mut out = String::from("\"");
    for byte in s.bytes() {
        write!(out, "\\{byte:03o}").unwrap();
    }
    out.push('"');
    out
}

fn axes(v: [&str; 3]) -> Result<String, &'static str> {
    let mut numbers = [0f32; 3];
    for (n, value) in numbers.iter_mut().zip(v) {
        *n = value
            .parse()
            .ok()
            .filter(|x: &f32| x.is_finite())
            .ok_or("Üç geçerli sayı bekleniyor")?;
    }
    let [x, y, z] = numbers;
    Ok(format!("Vector3({x:e}f,{y:e}f,{z:e}f)"))
}

impl Program {
    fn part(&self, name: &str) -> Result<String, &'static str> {
        self.parts
            .get(name)
            .map(|i| format!("obj{i}"))
            .ok_or("Parça önce başla bloğunda tanımlanmalı")
    }

    fn line(&mut self, line: &str, n: usize) -> Result<(), &'static str> {
        if line.is_empty() || line.starts_with("//") {
            return Ok(());
        }
        if line == "son" {
            self.blocks.pop().ok_or("Fazladan son")?;
            self.code.push_str("}\n");
            return Ok(());
        }
        if self.blocks.is_empty() {
            match line {
                "başla" if !self.start && !self.update => {
                    self.start = true;
                    self.code.push_str("void Start(){\n");
                }
                "güncelle" if !self.update => {
                    self.in_update = true;
                    self.update = true;
                    self.code.push_str("void Update(float dt){\n");
                }
                _ => return Err("Önce başla, ardından güncelle bloğu kullanılabilir"),
            }
            self.blocks.push(n);
            return Ok(());
        }
        let tokens: Vec<_> = line.split_whitespace().take(6).collect();
        let statement = match tokens.as_slice() {
            ["parça", name] => {
                if self.in_update {
                    return Err("Parça bildirimi başla bloğunda olmalı");
                }
                if !name.starts_with(char::is_alphabetic)
                    || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
                    || name.len() > 64
                {
                    return Err(
                        "Parça adı harfle başlamalı ve yalnızca harf, sayı veya _ içermeli",
                    );
                }
                let i = self.parts.len();
                if self.parts.insert(name.to_string(), i).is_some() {
                    return Err("Aynı isimde iki parça olamaz");
                }
                writeln!(self.declarations, "static Instance obj{i};").unwrap();
                format!(
                    "obj{i}=Instance::New(\"Part\",purna::workspace());obj{i}.Set(\"Name\",{});",
                    literal(name)
                )
            }
            ["konum" | "boyut" | "hız", name, x, y, z] => {
                let obj = self.part(name)?;
                let v = axes([x, y, z])?;
                match tokens[0] {
                    "hız" if !self.in_update => {
                        return Err("hız yalnızca güncelle içinde kullanılabilir")
                    }
                    "hız" => {
                        format!("{obj}.Set(\"Position\",{obj}.Get<Vector3>(\"Position\")+{v}*dt);")
                    }
                    "boyut" => format!("{obj}.Set(\"Size\",{v});"),
                    _ => format!("{obj}.Set(\"Position\",{v});"),
                }
            }
            ["renk", name, r, g, b] => {
                let channel = |s: &str| {
                    s.parse::<u8>()
                        .map_err(|_| "Renk kanalı 0 ile 255 arasında olmalı")
                };
                format!(
                    "{}.Set(\"Color\",Color3::FromRGB({},{},{}));",
                    self.part(name)?,
                    channel(r)?,
                    channel(g)?,
                    channel(b)?
                )
            }
            ["sabitle", name, "evet" | "hayır"] => format!(
                "{}.Set(\"Anchored\",{});",
                self.part(name)?,
                tokens[2] == "evet"
            ),
            ["basılı" | "basınca", key] if self.in_update => {
                if self.blocks.len() >= 16 {
                    return Err("Koşullar çok fazla iç içe");
                }
                if !(key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric())
                    && !matches!(
                        *key,
                        "Space"
                            | "Left"
                            | "Right"
                            | "Down"
                            | "Up"
                            | "Enter"
                            | "Tab"
                            | "Backspace"
                            | "LeftShift"
                            | "LeftControl"
                    )
                {
                    return Err("Tuş adı tanınmadı");
                }
                let key = if key.len() == 1 {
                    key.to_ascii_uppercase()
                } else {
                    key.to_string()
                };
                let method = if tokens[0] == "basılı" {
                    "IsKeyDown"
                } else {
                    "WasKeyPressed"
                };
                self.blocks.push(n);
                format!("if(purna::{method}({})){{", literal(&key))
            }
            ["yaz", ..] => {
                let text = serde_json::from_str::<String>(line["yaz".len()..].trim())
                    .map_err(|_| "Metni çift tırnak içine al")?;
                if text.contains('\0') {
                    return Err("Metin sıfır baytı içeremez");
                }
                format!("purna::Print({});", literal(&text))
            }
            _ => return Err("Komut veya parametreleri geçersiz"),
        };
        writeln!(self.code, "#line {n}\n{statement}").unwrap();
        Ok(())
    }
}

pub(super) fn translate(source: &str) -> Result<String, String> {
    let mut program = Program::default();
    let mut lines = source
        .lines()
        .enumerate()
        .skip_while(|(_, l)| l.trim().is_empty());
    lines.next();
    for (i, line) in lines {
        if line.len() > 8192 || program.code.len() > 4 << 20 {
            return Err(format!("{}: Kaynak çok uzun", i + 1));
        }
        program
            .line(line.trim(), i + 1)
            .map_err(|e| format!("{}: {e}", i + 1))?;
    }
    if let Some(n) = program.blocks.last() {
        return Err(format!("{n}: Bu blok için son eksik"));
    }
    if !program.start && !program.update {
        return Err("1: başla veya güncelle gerekli".into());
    }
    Ok(format!(
        "#include <Purna.hpp>\n{}{}",
        program.declarations, program.code
    ))
}

#[test]
fn rejects_bad_blocks_and_raw_cpp() {
    for (line, body) in [
        (3, "başla\nparça x;"),
        (3, "başla\nkonum yok 0 1 2"),
        (2, "başla\nparça x"),
        (4, "başla\nparça x\nrenk x 400 0 0"),
        (4, "başla\nparça x\nkonum x NaN 1 2"),
        (3, "başla\nyaz \"hi\"; kill()"),
    ] {
        assert!(translate(&format!("#!purna\n{body}"))
            .unwrap_err()
            .starts_with(&format!("{line}:")));
    }
}
