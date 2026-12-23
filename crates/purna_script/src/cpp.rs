//! C++ game scripting. Scripts written in C++ are parsed (lexer + recursive-descent parser over a
//! practical C++17 subset) and lowered to Luau, which the engine VM then runs with every Purna
//! binding. Luau sources keep working: a script is treated as C++ when it has a C preprocessor
//! line (`#include`, `#pragma`, `#define`) or a first-line `// C++` marker.
mod gen;
mod parse;

use std::borrow::Cow;

/// Marker accepted on the first line of a script to force C++ mode.
pub const MARKER: &str = "// C++";

/// Default source of a new Script (see `purna_core::classes`).
pub const TEMPLATE: &str = "#include <Purna.hpp>\n\nint main() {\n    std::cout << \"Hello, Purna!\" << std::endl;\n    return 0;\n}\n";

/// True when `source` is C++ rather than Luau. `#` is only the length operator in Luau, so a line
/// that starts with a preprocessor directive can never be valid Luau.
pub fn is_cpp(source: &str) -> bool {
    let first = source.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let first = first.trim();
    if first.starts_with(MARKER)
        || first.eq_ignore_ascii_case("// cpp")
        || first.eq_ignore_ascii_case("// @cpp")
    {
        return true;
    }
    source.lines().any(|l| {
        let l = l.trim_start();
        [
            "#include", "#pragma", "#define", "#ifndef", "#ifdef", "#endif",
        ]
        .iter()
        .any(|d| l.starts_with(d))
    })
}

/// Lower C++ source to Luau. Errors carry a 1-based line.
pub fn transpile(source: &str) -> Result<String, (usize, String)> {
    let tokens = parse::lex(source)?;
    let unit = parse::parse(tokens)?;
    gen::generate(&unit)
}

/// Luau text for `source`: unchanged for Luau, lowered for C++.
pub fn prepare<'a>(name: &str, source: &'a str) -> Result<Cow<'a, str>, String> {
    if !is_cpp(source) {
        return Ok(Cow::Borrowed(source));
    }
    transpile(source)
        .map(Cow::Owned)
        .map_err(|(line, msg)| format!("{name}:{line}: C++ error: {msg}"))
}
#[cfg(test)]
mod tests;
