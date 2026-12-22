// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
/// Syntax check enabled scripts without running project code.
pub fn validate(d: &DataModel) -> Result<()> {
    let lua = Lua::new();
    let mut stack = vec![d.root()];
    while let Some(id) = stack.pop() {
        stack.extend(d.children(id));
        if d.property(id, "Disabled") == Some(&Value::Bool(true)) {
            continue;
        }
        if let Some(Value::Text(text)) = d.property(id, "Source") {
            let name = d.name(id).unwrap_or("Script");
            let lowered = if cpp::is_cpp(text) {
                cpp::transpile(text).map_err(Error::runtime)?
            } else {
                text.clone()
            };
            lua.load(lowered).set_name(name).into_function()?;
        }
    }
    Ok(())
}
/// Return a 1-based C++ (or legacy Luau) syntax diagnostic without running the source.
pub fn syntax_error(name: &str, source: &str) -> Option<(usize, String)> {
    if cpp::is_cpp(source) {
        if let Some(err) = cpp::syntax_error(name, source) {
            return Some(err);
        }
        let lowered = match cpp::transpile(source) {
            Ok(s) => s,
            Err(e) => return Some((1, format!("{name}:1  {e}"))),
        };
        let error = Lua::new()
            .load(lowered)
            .set_name(name)
            .into_function()
            .err()?
            .to_string();
        let line = error
            .split(':')
            .find_map(|n| n.trim().parse::<usize>().ok())
            .unwrap_or(1);
        return Some((line, format!("{name}:{line}  {error}")));
    }
    let error = Lua::new()
        .load(source)
        .set_name(name)
        .into_function()
        .err()?
        .to_string();
    let line = error
        .split(':')
        .find_map(|n| n.trim().parse::<usize>().ok())
        .unwrap_or(1);
    Some((line, format!("{name}:{line}  {error}")))
}

#[test]
fn syntax_only_never_executes_runtime_errors() {
    assert!(syntax_error("Check", "error('not executed')").is_none());
    assert!(syntax_error("CppCheck", "void OnStart() { print("ok"); }").is_none());
    assert!(syntax_error("CppBad", "void OnStart() { print("oops); }").is_some());
}
