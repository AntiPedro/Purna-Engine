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
#[test]
fn syntax_only_never_executes_runtime_errors() {
    assert!(syntax_error(
        "Check",
        "#include <Purna.hpp>\nvoid Start(){__builtin_trap();}"
    )
    .is_none());
}
