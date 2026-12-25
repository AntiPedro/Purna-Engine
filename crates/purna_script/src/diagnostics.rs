// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
/// Compile enabled entry points without executing any game code.
pub fn validate(d: &DataModel) -> ApiResult<()> {
    for id in descendants(d, d.root(), true) {
        if matches!(d.class(id), Some(C::Script | C::LocalScript))
            && d.property(id, "Disabled") != Some(&Value::Bool(true))
        {
            if let Some(Value::Text(s)) = d.property(id, "Source") {
                cpp::compile(d.name(id).unwrap_or("Script"), &cpp::expand(d, s)?)?;
            }
        }
    }
    Ok(())
}
pub fn syntax_error(name: &str, source: &str) -> Option<(usize, String)> {
    let e = cpp::compile(name, source).err()?;
    let line = e
        .split(".cpp:")
        .nth(1)
        .and_then(|s| s.split(':').next()?.parse().ok())
        .unwrap_or(1);
    Some((line, format!("{name}:{line}  {e}")))
}
/// One compiler message with the script (or module path) and position it points at.
#[derive(Debug, PartialEq)]
pub struct Diagnostic {
    /// Script name as compiled (see [`script_file_name`]) or ModuleScript path.
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub warning: bool,
    pub message: String,
}
/// Picks the `file.cpp:line:column: error: text` lines out of compiler output.
pub fn diagnostics(output: &str) -> Vec<Diagnostic> {
    output
        .lines()
        .filter_map(|text| {
            let (file, rest) = text.split_once(".cpp:")?;
            let (line, rest) = rest.split_once(':')?;
            let (column, rest) = rest.split_once(':')?;
            let (kind, message) = rest.trim_start().split_once(": ")?;
            let warning = match kind {
                "error" | "fatal error" => false,
                "warning" => true,
                _ => return None,
            };
            Some(Diagnostic {
                // Drop a leading "Name: C++ error: " prefix when it shares the line.
                file: file.rsplit([' ', '/', '\\']).next()?.to_owned(),
                line: line.parse().ok()?,
                column: column.parse().ok()?,
                warning,
                message: message.to_owned(),
            })
        })
        .collect()
}
/// A plain-language explanation of common compiler messages, as (English, Turkish).
pub fn explain(message: &str) -> Option<(&'static str, &'static str)> {
    Some(if message.starts_with("expected ';'") {
        (
            "A ';' is missing at the end of this statement.",
            "Bu satırın (ya da bir öncekinin) sonunda ';' eksik.",
        )
    } else if message.contains("undeclared identifier") || message.starts_with("unknown type name")
    {
        (
            "This name is not defined. Check the spelling and upper/lower case.",
            "Bu isim tanımlı değil. Yazımı ve büyük/küçük harfi kontrol et.",
        )
    } else if message.starts_with("expected '}'") || message.starts_with("extraneous closing brace")
    {
        (
            "The '{' and '}' braces do not match.",
            "'{' ve '}' parantezleri eşleşmiyor.",
        )
    } else if message.starts_with("expected ')'") {
        ("A ')' is missing.", "Bir ')' eksik.")
    } else if message.starts_with("no member named") {
        (
            "This object has no such member. Scene properties are read as part[\"Name\"].",
            "Bu nesnede böyle bir üye yok. Sahne özellikleri parca[\"Name\"] ile okunur.",
        )
    } else if message.starts_with("no matching") || message.starts_with("too few arguments") {
        (
            "The arguments do not fit this function.",
            "Verilen değerler bu fonksiyona uymuyor.",
        )
    } else if message.contains("file not found") {
        (
            "The included file does not exist. Use the ModuleScript path.",
            "Eklenen dosya yok. ModuleScript'in proje yolunu kullan.",
        )
    } else {
        return None;
    })
}
#[test]
fn compiler_output_becomes_positions() {
    let found = diagnostics(
        "Game: C++ error:\nGame.cpp:3:12: error: expected ';' after expression\n    3 |   x\n\
         ReplicatedStorage.Settings.cpp:1:1: warning: unused",
    );
    assert_eq!(found.len(), 2);
    assert_eq!(
        (found[0].file.as_str(), found[0].line, found[0].column),
        ("Game", 3, 12)
    );
    assert_eq!(found[1].file, "ReplicatedStorage.Settings");
    assert!(found[1].warning && !found[0].warning);
    assert!(explain(&found[0].message).is_some());
    assert!(diagnostics("plain message").is_empty());
}
#[test]
fn errors_after_an_include_name_their_own_script() {
    if cpp::find_sdk().is_none() && std::env::var_os("PURNA_REQUIRE_WASI").is_none() {
        return;
    }
    let mut d = DataModel::new();
    let module = d
        .create(C::ModuleScript, d.service(C::ReplicatedStorage))
        .unwrap();
    d.set_name(module, "Settings").unwrap();
    d.set_property(
        module,
        "Source",
        purna_core::Value::Text("constexpr int score = 1;".into()),
    )
    .unwrap();
    let source = cpp::expand(
        &d,
        "#include <Purna.hpp>\n#include \"ReplicatedStorage.Settings\"\nvoid Start(){ nope(); }",
    )
    .unwrap();
    let error = cpp::compile("Game Loop", &source).unwrap_err();
    let found = diagnostics(&error);
    assert_eq!(
        (found[0].file.as_str(), found[0].line),
        ("Game_Loop", 3),
        "{error}"
    );
}
#[test]
fn syntax_only_never_executes_runtime_errors() {
    assert!(syntax_error(
        "Check",
        "#include <Purna.hpp>\nvoid Start(){__builtin_trap();}"
    )
    .is_none());
}
