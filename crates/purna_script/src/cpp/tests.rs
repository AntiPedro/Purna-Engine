//! End-to-end C++ script tests: every program is lowered and executed by the real Luau VM.
use crate::{Message, Runtime};
use purna_core::DataModel;

fn run(src: &str) -> Vec<String> {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(&mut d, None, src);
    out.into_iter()
        .map(|m| match m {
            Message::Print(t) => t,
            Message::Warn(t) => format!("warn:{t}"),
            Message::Error(t) => format!("error:{t}"),
        })
        .collect()
}

#[track_caller]
fn expect(src: &str, want: &[&str]) {
    let got = run(src);
    assert_eq!(
        got,
        want,
        "\n--- lowered Luau ---\n{}\n",
        super::transpile(src).unwrap_or_else(|e| format!("{e:?}"))
    );
}

#[test]
fn detects_cpp_but_not_luau() {
    assert!(super::is_cpp("#include <Purna.hpp>\nint main(){}"));
    assert!(super::is_cpp("// C++\nvoid Start() {}"));
    assert!(!super::is_cpp("print(#t)\nlocal x = 1"));
    assert!(!super::is_cpp("-- #include is only a comment here"));
}

#[test]
fn arithmetic_strings_and_casts() {
    expect(
        r#"#include <iostream>
#include <string>
int add(int a, int b) { return a + b; }
int main() {
    int a = 7, b = 2;
    std::cout << a / b << " " << a % b << " " << (double)a / b << std::endl;
    std::string s = "Score: " + std::to_string(add(3, 4));
    std::cout << s << std::endl;
    float f = 3.7f;
    int t = (int)f;
    std::cout << t << std::endl;
    int neg = -7 / 2;
    std::cout << neg << std::endl;
    return 0;
}"#,
        &["3 1 3.5", "Score: 7", "3", "-3"],
    );
}

#[test]
fn loops_switch_vectors_and_continue() {
    expect(
        r#"#include <vector>
#include <string>
#include <iostream>
int main() {
    std::vector<int> v = {1, 2, 3, 4, 5};
    int sum = 0;
    for (int i = 0; i < v.size(); i++) {
        if (v[i] % 2 == 0) continue;
        sum += v[i];
    }
    std::cout << sum << std::endl;
    std::string out;
    for (auto x : v) { if (x > 3) break; out += std::to_string(x); }
    std::cout << out << std::endl;
    int k = 2;
    switch (k) {
        case 1: out = "one"; break;
        case 2:
        case 3: out = "two-three"; break;
        default: out = "other";
    }
    std::cout << out << std::endl;
    v.push_back(6);
    std::cout << v.size() << " " << v[0] << " " << v.back() << std::endl;
    int n = 0;
    do { n += 3; } while (n < 10);
    std::string r = n > 10 ? "big" : "small";
    std::cout << n << " " << r << std::endl;
    int w = 0;
    while (true) { w++; if (w == 4) break; }
    std::cout << w << std::endl;
}"#,
        &["9", "123", "two-three", "6 1 6", "12 big", "4"],
    );
}

#[test]
fn classes_inheritance_and_statics() {
    expect(
        r#"#include <string>
#include <iostream>
struct Enemy {
    std::string name;
    int hp = 10;
    Enemy(std::string n, int h) : name(n), hp(h) {}
    void Hit(int d) { hp -= d; if (hp < 0) hp = 0; }
    bool Dead() const { return hp == 0; }
    std::string Describe() { return name + ":" + std::to_string(hp); }
};
class Boss : public Enemy {
public:
    int armor;
    Boss() : Enemy("Boss", 100), armor(5) {}
    void Hit(int d) { Enemy::Hit(d - armor); }
};
struct Counter {
    static int count;
    int id;
    Counter() { id = ++count; }
};
int Counter::count = 0;
struct P { int x; int y = 7; };
int main() {
    Enemy e("Orc", 10);
    e.Hit(4);
    std::cout << e.Describe() << std::endl;
    Boss b;
    b.Hit(15);
    std::cout << b.Describe() << " " << b.Dead() << std::endl;
    Counter c1; Counter c2;
    std::cout << c1.id << c2.id << Counter::count << std::endl;
    P a{4};
    P* heap = new P(8, 9);
    std::cout << a.x << a.y << " " << heap->x << heap->y << std::endl;
    return 0;
}"#,
        &["Orc:6", "Boss:90 false", "122", "47 89"],
    );
}

#[test]
fn enums_maps_try_catch_and_strings() {
    expect(
        r#"#include <map>
#include <string>
#include <iostream>
enum class State { Idle, Run = 5, Jump };
int main() {
    std::map<std::string, int> m = {{"a", 1}, {"b", 2}};
    m["c"] = 3;
    int total = 0;
    for (auto& [k, v] : m) total += v;
    std::cout << total << " " << m.count("a") << " " << m.size() << std::endl;
    State s = State::Run;
    std::cout << (int)s << " " << static_cast<int>(State::Jump) << std::endl;
    try { throw std::runtime_error("boom"); }
    catch (const std::exception& e) { std::cout << "caught " << e.what() << std::endl; }
    std::string t = "hello world";
    std::cout << t.size() << " " << t.substr(0, 5) << " " << t.find("world") << " " << t[1] << std::endl;
    printf("%d items, %s\n", 3, "ok");
    std::cout << (6 & 3) << (1 << 4) << std::endl;
}"#,
        &[
            "6 1 3",
            "5 6",
            "caught boom",
            "11 hello 6 e",
            "3 items, ok",
            "216",
        ],
    );
}

#[test]
fn recursion_defaults_lambdas_and_statics() {
    expect(
        r#"#include <functional>
#include <iostream>
int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
int scale(int v, int k = 3) { return v * k; }
auto twice = [](int x) { return x * 2; };
int next() { static int n = 0; n++; return n; }
int main() {
    std::cout << fib(10) << " " << scale(4) << " " << scale(4, 5) << " " << twice(4) << std::endl;
    next(); next();
    std::cout << next() << std::endl;
    std::function<int(int)> sq = [](int x) { return x * x; };
    std::cout << sq(6) << std::endl;
    for (int i = 0, j = 10; i < j; i += 4, j -= 1) std::cout << i << "," << j << std::endl;
}"#,
        &["55 12 20 8", "3", "36", "0,10", "4,9"],
    );
}

#[test]
fn engine_objects_and_signals() {
    expect(
        r#"#include <Purna.hpp>
int main() {
    Instance* part = Instance::new("Part");
    part->Name = "Cube";
    part->Position = Vector3(1, 2, 3);
    part->Anchored = true;
    part->Parent = workspace;
    Vector3 p = part->Position;
    std::cout << part->Name << " " << p.X << " " << p.Y + p.Z << std::endl;
    Instance* ev = Instance::new("BindableEvent");
    int total = 0;
    ev->Event.Connect([&](int n) { total += n; });
    ev->Fire(2);
    ev->Fire(5);
    std::cout << total << std::endl;
    Instance* found = workspace->FindFirstChild("Cube");
    std::cout << (found != nullptr) << " " << found->ClassName << std::endl;
    for (auto child : workspace->GetChildren()) {
        if (child->Name == "Cube") std::cout << "found child" << std::endl;
    }
    Vector3 v(3, 4, 0);
    std::cout << v.Magnitude() << " " << (v * 2).X << std::endl;
}"#,
        &["Cube 1 5", "7", "true Part", "found child", "5 6"],
    );
}

#[test]
fn start_and_update_entry_points() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        r#"#include <Purna.hpp>
int ticks = 0;
void Start() { std::cout << "start" << std::endl; }
void Update(float dt) { ticks++; if (ticks == 2) std::cout << "tick2" << std::endl; }"#,
    );
    assert_eq!(out, vec![Message::Print("start".into())]);
    let mut seen = Vec::new();
    for _ in 0..3 {
        seen.extend(vm.tick(&mut d, 0.1));
    }
    assert_eq!(seen, vec![Message::Print("tick2".into())]);
}

#[test]
fn diagnostics_point_at_the_cpp_line() {
    let (line, msg) =
        crate::syntax_error("S", "#include <x>\nint main() {\n  int x = ;\n}").unwrap();
    assert_eq!(line, 3, "{msg}");
    assert!(msg.contains("C++ error"), "{msg}");
    assert!(crate::syntax_error("S", "#include <x>\nint main() { return 0; }").is_none());
    let (line, _) =
        crate::syntax_error("S", "#include <x>\ntemplate <class T> T id(T x);").unwrap();
    assert_eq!(line, 2);
    // runtime errors keep the C++ line
    let out = run("#include <x>\n\nint main() {\n  Instance* p = nullptr;\n  p->Name = \"x\";\n}");
    assert!(
        out[0].contains("S") || out[0].starts_with("error:"),
        "{out:?}"
    );
    assert!(out[0].contains(":5:"), "{out:?}");
}

#[test]
fn template_script_runs() {
    expect(super::TEMPLATE, &["Hello, Purna!"]);
}
