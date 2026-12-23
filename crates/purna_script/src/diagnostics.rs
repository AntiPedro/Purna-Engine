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
            let text = super::cpp::prepare(name, text).map_err(Error::runtime)?;
            lua.load(&*text).set_name(name).into_function()?;
        }
    }
    Ok(())
}
/// Return a 1-based Luau syntax diagnostic without running the source.
pub fn syntax_error(name: &str, source: &str) -> Option<(usize, String)> {
    let source = if super::cpp::is_cpp(source) {
        match super::cpp::transpile(source) {
            Ok(lowered) => std::borrow::Cow::Owned(lowered),
            Err((line, msg)) => return Some((line, format!("{name}:{line}  C++ error: {msg}"))),
        }
    } else {
        std::borrow::Cow::Borrowed(source)
    };
    let error = Lua::new()
        .load(&*source)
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
}
