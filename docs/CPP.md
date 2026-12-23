# C++ game scripting

Scripts in Purna are written in C++. The engine parses a practical C++17 subset (lexer, recursive-descent parser, type-aware code generator in `crates/purna_script/src/cpp/`) and lowers it to Luau, which the existing VM runs with every Purna binding (`Instance`, services, physics, signals). It is **not** a C++ compiler and does not link against libstdc++. Luau scripts still run unchanged.

A script is C++ when it has a preprocessor line (`#include`, `#pragma`, `#define`) or starts with `// C++`. New scripts start from:

```cpp
#include <Purna.hpp>

int main() {
    std::cout << "Hello, Purna!" << std::endl;
    return 0;
}
```

`main()` runs once; `void Start()` runs after it; `void Update(float dt)` is connected to `RunService.Heartbeat`. Errors and runtime errors report C++ line numbers (statements stay on their source line).

## Supported

- Types: `int float double bool char std::string auto`, `std::vector`, `std::map/unordered_map`, `std::pair`, `std::function`, `Vector3`, `Color3`, `CFrame`, `Instance*`, `const`, `&`, `*`, `using`/`typedef` aliases.
- Statements: `if/else`, `for` (with `continue`), range-`for` (`for (auto& [k, v] : map)`), `while`, `do/while`, `switch` (cases end with `break`/`return`), `try/catch/throw`, lambdas (`[&](auto x) {}`), function-local `static`.
- Functions with default arguments and recursion; `struct`/`class` with fields, constructors (init lists, overloads by argument count), methods, `static` members, single inheritance and `virtual`/`override`, aggregate init (`P{1, 2}`), `new`, `enum`/`enum class`, namespaces, `#define NAME value`.
- Integer division and `%` follow C++ (truncation), `(int)x` / `static_cast<int>`; `std::cout`/`cerr`/`printf`; `std::to_string`, `std::sqrt/abs/min/max/pow/floor...`, string `size/substr/find/+=`, vector `push_back/size/back/erase/clear`, `std::sort`.
- The Purna API is the same names as Luau with `::` for statics and `->`/`.` for members: `Instance::new("Part")`, `part->Position = Vector3(0, 5, 0)`, `game->GetService("Players")`, `workspace->FindFirstChild("X")`, `ev->Event.Connect([&](int n) {...})`, `task::wait(1)`, `Enum::Material::Neon`.

## Limits (reported as `C++ error` with a line)

Templates, operator overloading, multiple inheritance, `goto`, function-like macros, `#if` blocks, multi-dimensional arrays and `sizeof` are rejected. Details worth knowing:

- Everything is a reference: `int&` parameters do not write back, class values are shared on assignment (copy on declaration only).
- Arrays and `std::vector` are 0-based in C++ code and converted to Luau tables. `char` is a one-character string.
- `std::to_string(1.5)` gives `1.5` (not `1.500000`); booleans print as `true/false`.
- Indexing a value of unknown type picks 0-based array access for numbers and plain keys for strings.
- Overloading functions by parameter type is not supported (one function per name).
- `break` inside a nested block of a `switch` case, and `return`/`break` inside `try`, are rejected.
- `Purna.hpp` (in `crates/purna_script/include`) is IDE help only.
