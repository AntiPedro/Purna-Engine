//! C++ scripting tests. Tests that compile C++ need wasi-sdk; without it they print a notice and
//! pass vacuously unless `PURNA_REQUIRE_WASI=1` (set it in CI) turns that into a failure.
use super::*;

fn compile(name: &str, src: &str) -> Option<Vec<u8>> {
    if cpp::find_sdk().is_none() {
        assert!(
            std::env::var_os("PURNA_REQUIRE_WASI").is_none(),
            "PURNA_REQUIRE_WASI is set but wasi-sdk was not found"
        );
        eprintln!("SKIPPED {name}: wasi-sdk not found (set WASI_SDK_PATH)");
        return None;
    }
    Some(cpp::compile(name, src).unwrap_or_else(|e| panic!("{e}")))
}
fn prints(logs: &[Message]) -> Vec<String> {
    logs.iter()
        .map(|m| match m {
            Message::Print(s) => s.clone(),
            Message::Warn(s) => format!("warn: {s}"),
            Message::Error(s) => format!("error: {s}"),
        })
        .collect()
}

#[test]
fn detects_cpp_sources() {
    assert!(cpp::is_cpp("#include <Purna.hpp>\nvoid Start() {}"));
    assert!(cpp::is_cpp("// C++\nint x;"));
    assert!(cpp::is_cpp("  //cpp\n"));
    assert!(!cpp::is_cpp("print('hi')"));
    assert!(!cpp::is_cpp(
        "-- #include is only a comment mention\nprint(1)"
    ));
    assert!(syntax_error("Cpp", "#include <Purna.hpp>\nthis is invalid C++").is_some());
    let mut d = DataModel::new();
    let s = d
        .create(C::Script, d.service(C::ServerScriptService))
        .unwrap();
    d.set_property(s, "Source", Value::Text("#include <Purna.hpp>\n{".into()))
        .unwrap();
    assert!(validate(&d).is_err());
    d.set_property(s, "Source", Value::Text(cpp::TEMPLATE.into()))
        .unwrap();
    validate(&d).unwrap();
}

/// Hand-written WebAssembly: exercises the host ABI without needing wasi-sdk.
#[test]
fn host_abi_from_raw_wasm() {
    let wasm = wat::parse_str(
        r#"(module
  (import "purna" "log" (func $log (param i32 i32 i32)))
  (import "purna" "global" (func $global (param i32 i32 i32)))
  (import "purna" "get" (func $get (param i32 i32 i32 i32)))
  (memory (export "memory") 1)
  (global $brk (mut i32) (i32.const 4096))
  (data (i32.const 16) "hello wasm")
  (data (i32.const 32) "Name")
  (data (i32.const 48) "workspace")
  (func (export "malloc") (param i32) (result i32) (local $p i32)
    global.get $brk local.set $p
    global.get $brk local.get 0 i32.add global.set $brk
    local.get $p)
  (func (export "purna_start")
    (call $log (i32.const 0) (i32.const 16) (i32.const 10))
    (call $global (i32.const 48) (i32.const 9) (i32.const 256))
    (call $get (i32.load offset=4 (i32.const 256)) (i32.const 32) (i32.const 4) (i32.const 320))
    (call $log (i32.const 1) (i32.load offset=8 (i32.const 320)) (i32.load offset=4 (i32.const 320))))
  (func (export "purna_update") (param f32) (unreachable))
)"#,
    )
    .unwrap();
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run_wasm(&mut d, None, "Raw", &wasm);
    assert_eq!(prints(&logs), ["hello wasm", "warn: Workspace"]);
    // A trap in update is reported once and the module is dropped.
    let logs = vm.tick(&mut d, 0.1);
    assert!(
        matches!(&logs[..], [Message::Error(e)] if e.starts_with("Raw: ")),
        "{logs:?}"
    );
    assert!(vm.tick(&mut d, 0.1).is_empty());
}

#[test]
fn bad_wasm_is_an_error_not_a_panic() {
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run_wasm(&mut DataModel::new(), None, "Junk", b"not wasm");
    assert!(matches!(&logs[..], [Message::Error(_)]), "{logs:?}");
}

const GAME: &str = r#"
#include <Purna.hpp>
static Instance coin;
void Start() {
    Instance ws = purna::workspace();
    coin = Instance::New("Part", ws);
    coin["Name"] = "Coin";
    coin["Position"] = Vector3(1, 2, 3);
    coin["Anchored"] = true;
    coin["Color"] = Color3(1, 0, 0);
    Vector3 p = coin["Position"];
    std::cout << "start " << p.x << "," << p.y << "," << p.z << std::endl;
    bool anchored = coin["Anchored"];
    printf("anchored=%d name=%s\n", anchored, coin.Name().c_str());
    coin.Connect("Touched", [](Instance other) {
        std::cout << "touched by " << other.Name() << std::endl;
    });
    purna::game().GetService("RunService").Connect("Heartbeat", [](double dt) {
        purna::Print("heartbeat");
    });
    std::vector<Instance> kids = ws.GetChildren();
    std::cout << "has children " << (kids.size() > 1) << std::endl;
    CFrame cf = CFrame(1, 2, 3) * CFrame::Angles(0, 1.5707964f, 0);
    std::cout << "cf " << cf.Position().x << " " << std::lround(cf.LookVector().x) << std::endl;
}
void Update(float dt) {
    Vector3 p = coin["Position"];
    coin["Position"] = p + Vector3(dt, 0, 0);
}
"#;

#[test]
fn cpp_script_drives_the_scene() {
    let Some(wasm) = compile("Game", GAME) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run_wasm(&mut d, None, "Game", &wasm);
    assert_eq!(
        prints(&logs),
        [
            "start 1,2,3",
            "anchored=1 name=Coin",
            "has children 1",
            "cf 1 -1"
        ]
    );
    let ws = d.service(C::Workspace);
    let coin = d.child(ws, "Coin").expect("C++ created a Part");
    assert_eq!(
        d.property(coin, "Position"),
        Some(&Value::Vector3([1., 2., 3.]))
    );
    assert_eq!(
        d.property(coin, "Color"),
        Some(&Value::Color3([1., 0., 0.]))
    );
    let logs = vm.tick(&mut d, 0.5);
    assert_eq!(prints(&logs), ["heartbeat"]);
    assert_eq!(
        d.property(coin, "Position"),
        Some(&Value::Vector3([1.5, 2., 3.]))
    );
    let base = d.child(ws, "Baseplate").unwrap();
    let logs = vm.contacts(&mut d, &[purna_physics::Touch::Touched((coin, base))]);
    assert_eq!(prints(&logs), ["touched by Baseplate"]);
}

#[test]
fn script_instance_runs_through_start_and_survives_save() {
    let src = "#include <Purna.hpp>\nvoid Start() { purna::Print(\"saved C++ ran \" + purna::script().Name()); }\n";
    let Some(_) = compile("Saved", src) else {
        return;
    };
    let mut d = DataModel::new();
    let s = d
        .create(C::Script, d.service(C::ServerScriptService))
        .unwrap();
    d.set_property(s, "Source", Value::Text(src.into()))
        .unwrap();
    d.set_name(s, "CppGame").unwrap();
    let d2 = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let s2 = d2
        .child(d2.service(C::ServerScriptService), "CppGame")
        .expect("script survives save and load");
    assert_eq!(d2.property(s2, "Source"), Some(&Value::Text(src.into())));
    let (mut d2, mut vm) = (d2, Runtime::new().unwrap());
    let logs = vm.start(&mut d2);
    let text = prints(&logs);
    assert!(
        text.contains(&"saved C++ ran CppGame".to_string()),
        "{text:?}"
    );
    assert!(!text.iter().any(|t| t.starts_with("error")), "{text:?}");
}

#[test]
fn compile_errors_runtime_errors_and_limits_are_reported() {
    if cpp::find_sdk().is_none() {
        assert!(std::env::var_os("PURNA_REQUIRE_WASI").is_none());
        eprintln!("SKIPPED errors test: wasi-sdk not found");
        return;
    }
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        "#include <Purna.hpp>\nvoid Start() { int x = ; }\n",
    );
    assert!(
        matches!(&logs[..], [Message::Error(e)] if e.contains("error:")),
        "{logs:?}"
    );
    let logs = vm.run(
        &mut d,
        None,
        "#include <Purna.hpp>\nvoid Start() { while (true) {} }\n",
    );
    assert!(
        matches!(&logs[..], [Message::Error(e)] if e.contains("execution time exceeded")),
        "{logs:?}"
    );
    let logs = vm.run(
        &mut d,
        None,
        "#include <Purna.hpp>\nvoid Start() { purna::workspace()[\"NoSuchThing\"] = 1; }\n",
    );
    assert!(
        matches!(&logs[..], [Message::Error(e)] if e.contains("NoSuchThing")),
        "{logs:?}"
    );
    // The VM still runs a valid program after trapping, and rejects legacy code.
    assert_eq!(
        prints(&vm.run(
            &mut d,
            None,
            r#"#include <Purna.hpp>
void Start(){purna::Print("recovered");}"#
        )),
        ["recovered"]
    );
    assert!(matches!(
        &vm.run(&mut d, None, "print('legacy')")[..],
        [Message::Error(_)]
    ));
}

/// `cargo test --release -p purna_script interpreter_speed -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn interpreter_speed() {
    use std::time::Instant;
    fn native(n: u32) -> f32 {
        (0..n).fold(0.0f32, |acc, i| {
            let x = std::hint::black_box(i as f32 * 0.001);
            acc + x * x - x * 0.5
        })
    }
    let cases = [
        (
            "200k float loop iterations",
            "void Update(float) { float acc = 0; for (unsigned i = 0; i < 200000; ++i) { volatile float x = i * 0.001f; acc += x * x - x * 0.5f; } volatile float keep = acc; }",
        ),
        (
            "1000 property get+set",
            "Instance p; void Start() { p = Instance::New(\"Part\", purna::workspace()); } void Update(float) { for (int i = 0; i < 1000; ++i) { Vector3 v = p[\"Position\"]; p[\"Position\"] = v + Vector3(0, 0.001f, 0); } }",
        ),
        (
            "1000 property gets",
            "Instance p; void Start() { p = Instance::New(\"Part\", purna::workspace()); } void Update(float) { float acc = 0; for (int i = 0; i < 1000; ++i) { Vector3 v = p[\"Position\"]; acc += v.y; } volatile float keep = acc; }",
        ),
        (
            "1000 FindFirstChild",
            "void Start() { Instance::New(\"Part\", purna::workspace()); } void Update(float) { for (int i = 0; i < 1000; ++i) { auto p = purna::workspace().FindFirstChild(\"Part\"); } }",
        ),
    ];
    for (label, body) in cases {
        let source = format!("#include <Purna.hpp>\n{body}\n");
        let Some(wasm) = compile("Bench", &source) else {
            return;
        };
        let mut vm = Runtime::new().unwrap();
        let mut d = DataModel::new();
        let logs = vm.run_wasm(&mut d, None, "Bench", &wasm);
        assert!(logs.is_empty(), "{logs:?}");
        let start = Instant::now();
        for _ in 0..20 {
            let logs = vm.tick(&mut d, 1. / 60.);
            assert!(logs.is_empty(), "{logs:?}");
        }
        println!(
            "| {label} | wasm {:.2} ms |",
            start.elapsed().as_secs_f64() * 50.
        );
    }
    let start = Instant::now();
    for _ in 0..20 {
        std::hint::black_box(native(200_000));
    }
    println!(
        "| 200k float loop iterations | native Rust {:.2} ms |",
        start.elapsed().as_secs_f64() * 50.
    );
}

/// New Scripts are C++ by default, and that default must compile.
#[test]
fn default_script_source_is_compilable_cpp() {
    let mut d = DataModel::new();
    let id = d
        .create(C::Script, d.service(C::ServerScriptService))
        .unwrap();
    let Some(purna_core::Value::Text(source)) = d.property(id, "Source").cloned() else {
        panic!("Source");
    };
    assert!(cpp::is_cpp(&source));
    let module = d
        .create(C::ModuleScript, d.service(C::ReplicatedStorage))
        .unwrap();
    let Some(purna_core::Value::Text(body)) = d.property(module, "Source") else {
        panic!("Source");
    };
    assert!(cpp::is_cpp(body));
    compile("WithModule", &format!("{source}\n{body}"));
    compile("DefaultScript", &source);
}

fn run_frames(source: &str, name: &str, frames: u32) -> Option<Vec<String>> {
    let wasm = compile(name, source)?;
    let mut d = DataModel::new();
    let mut runtime = Runtime::new().unwrap();
    let mut logs = runtime.run_wasm(&mut d, None, name, &wasm);
    for _ in 0..frames {
        logs.extend(runtime.tick(&mut d, 0.1));
    }
    Some(prints(&logs))
}

#[test]
fn task_wait_delay_cancel_and_events() {
    let source = r#"#include <Purna.hpp>
using purna::task::wait;
static Instance bell;
purna::Task sequence() {
    std::cout << "a" << std::endl;
    double waited = co_await wait(0.35);
    std::cout << "b " << (waited > 0.34 && waited < 0.45) << std::endl;
    Args args = co_await purna::NextEvent(bell, "Event");
    std::cout << "rang " << args[0].As<std::string>() << std::endl;
}
void Start() {
    bell = Instance::New("BindableEvent", purna::workspace());
    purna::task::delay(0.2, [] { std::cout << "second" << std::endl; });
    purna::task::delay(0.1, [] { std::cout << "first" << std::endl; });
    uint32_t never = purna::task::delay(0.1, [] { std::cout << "never" << std::endl; });
    std::cout << purna::task::cancel(never) << std::endl;
    purna::task::delay(0.8, [] { bell.Call("Fire", {"one"}); });
    purna::task::delay(0.9, [] { bell.Call("Fire", {"two"}); });
    sequence();
}
"#;
    let Some(out) = run_frames(source, "Tasks", 12) else {
        return;
    };
    assert_eq!(out, ["1", "a", "first", "second", "b 1", "rang one"]);
}

/// More one-shot waits than the live connection limit: slots are released on disconnect.
#[test]
fn disconnected_slots_are_reused() {
    let source = r#"#include <Purna.hpp>
static int heard = 0, total = 0;
static Instance bell;
void Start() { bell = Instance::New("BindableEvent", purna::workspace()); }
void Update(float) {
    if (total >= 4500) return;
    for (int i = 0; i < 100; ++i, ++total) {
        Connection c = bell.Connect("Event", [] { ++heard; });
        c.Disconnect();
        c.Disconnect();
    }
    if (total < 4500) return;
    bell.Once("Event", [] { std::cout << "once " << heard << std::endl; });
    bell.Call("Fire", {});
    bell.Call("Fire", {});
}
"#;
    let Some(out) = run_frames(source, "Slots", 47) else {
        return;
    };
    assert_eq!(out, ["once 0"]);
}

/// RemoteEvent from a C++ LocalScript to a C++ Script across the two Play VMs.
#[test]
fn cpp_remote_event_crosses_server_and_client() {
    let server = r#"#include <Purna.hpp>
void Start() {
    purna::workspace().FindFirstChild("Hello").Connect("OnServerEvent", [](const Args& a) {
        std::cout << "heard " << a[1].As<std::string>() << std::endl;
    });
}
"#;
    let client = r#"#include <Purna.hpp>
void Start() { purna::workspace().FindFirstChild("Hello").Call("FireServer", {"hi"}); }
"#;
    let (Some(server), Some(client)) = (
        compile("RemoteServer", server),
        compile("RemoteClient", client),
    ) else {
        return;
    };
    let mut d = DataModel::new();
    let remote = d.create(C::RemoteEvent, d.service(C::Workspace)).unwrap();
    d.set_name(remote, "Hello").unwrap();
    let (mut sv, mut cl) = (Runtime::new().unwrap(), Runtime::new().unwrap());
    sv.bridge().unwrap();
    cl.bridge().unwrap();
    let mut logs = sv.run_wasm(&mut d, None, "Server", &server);
    logs.extend(cl.run_wasm(&mut d, None, "Client", &client));
    let packets = cl.take_outbox();
    logs.extend(sv.deliver(&mut d, &packets));
    logs.extend(sv.tick(&mut d, 0.1));
    assert_eq!(prints(&logs), ["heard hi"]);
}

#[test]
fn animator_step_and_fade_are_owned_by_the_animator() {
    let src = cpp!(
        r#"
    auto m = make("Model"), h = make("Humanoid", m), a = make("Animation", m);
    a["Length"] = 10;
    auto t = h.Call("LoadAnimation", {a}).As<I>(), an = h.FindFirstChildOfClass("Animator");
    t.Call("Play", {0});
    t.Call("AdjustWeight", {.5, .2});
    an.Call("StepAnimations", {.1});
    check(std::abs(num(t, "WeightCurrent") - .75) < .001 && num(t, "TimePosition") == .1);
    check(!test(h, "StepAnimations", {.1}));
    t.Call("Stop", {.2});
    check(flag(t, "IsPlaying"));
    an.Call("StepAnimations", {.1});
    check(flag(t, "IsPlaying") && num(t, "WeightCurrent") > 0);
    an.Call("StepAnimations", {.1});
    check(!flag(t, "IsPlaying") && num(t, "WeightCurrent") == 0);
    t.Destroy();
    check(!test(t, "Play"));
    P("done");
"#
    );
    assert_eq!(run_frames(src, "Tracks", 1).unwrap(), ["done"]);
}

/// Engine work of one fixed step in a large place without any script.
#[test]
#[ignore = "benchmark"]
fn tick_cost() {
    for count in [1000, 10000] {
        let mut d = DataModel::new();
        let ws = d.service(C::Workspace);
        for _ in 0..count {
            d.create(C::Part, ws).unwrap();
        }
        let mut vm = Runtime::new().unwrap();
        let start = std::time::Instant::now();
        for _ in 0..240 {
            vm.pre_simulation(&mut d, 1. / 120.);
            vm.post_simulation(&mut d, 1. / 120.);
        }
        println!(
            "script step: {count} parts = {:.3} ms",
            start.elapsed().as_secs_f64() * 1000. / 240.
        );
    }
}

#[test]
fn play_build_skips_disabled_scripts_and_respects_run_context() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let inactive = d.create(C::Script, ws).unwrap();
    d.set_name(inactive, "Broken").unwrap();
    d.set_property(inactive, "Disabled", Value::Bool(true))
        .unwrap();
    d.set_property(inactive, "Source", Value::Text("#error disabled".into()))
        .unwrap();
    let client = d.create(C::Script, ws).unwrap();
    d.set_name(client, "ClientOnly").unwrap();
    d.set_property(client, "RunContext", Value::Enum(2))
        .unwrap();
    d.set_property(client, "Source", Value::Text("#error client".into()))
        .unwrap();
    let has = |sources: &[(String, String)], name: &str| sources.iter().any(|(n, _)| n == name);
    let play = Runtime::play_sources(&d, false).unwrap();
    assert!(!has(&play, "Broken"));
    assert!(has(&play, "ClientOnly"));
    assert!(!has(
        &Runtime::play_sources(&d, true).unwrap(),
        "ClientOnly"
    ));
    assert!(has(&cpp_sources(&d).unwrap(), "Broken"));
    d.set_property(client, "RunContext", Value::Enum(1))
        .unwrap();
    assert!(has(&Runtime::play_sources(&d, true).unwrap(), "ClientOnly"));
}

#[test]
fn ragdoll_example_builds_a_limited_door_and_toggles_the_player() {
    let source = include_str!("../../../examples/cpp/ragdoll.cpp");
    let Some(wasm) = compile("Ragdoll", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let body = d.create(C::Model, ws).unwrap();
    d.set_name(body, "Player").unwrap();
    let humanoid = d.create(C::Humanoid, body).unwrap();
    let logs = vm.run_wasm(&mut d, None, "Ragdoll", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    let post = d.child(ws, "Post").expect("post");
    let hinge = d.child(post, "DoorHinge").expect("hinge");
    assert_eq!(d.property(hinge, "UpperAngle"), Some(&Value::Number(90.)));
    assert_eq!(
        d.property(hinge, "CollideConnected"),
        Some(&Value::Bool(false))
    );
    for (held, ragdoll) in [(true, true), (false, true), (true, false)] {
        let keys: &[&str] = if held { &["R"] } else { &[] };
        vm.input(keys, [0.; 2]).unwrap();
        vm.tick(&mut d, 0.1);
        assert_eq!(d.property(humanoid, "Ragdoll"), Some(&Value::Bool(ragdoll)));
    }
}

#[test]
fn car_example_builds_a_drivable_vehicle() {
    let source = include_str!("../../../examples/cpp/car.cpp");
    let Some(wasm) = compile("Car", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let logs = vm.run_wasm(&mut d, None, "Car", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    let chassis = d.child(ws, "Car").expect("chassis");
    let vehicle = d.child(chassis, "Vehicle").expect("vehicle");
    vm.input(&["I", "L", "Space"], [0.; 2]).unwrap();
    vm.tick(&mut d, 0.1);
    for (key, value) in [("Throttle", 1.), ("Steering", 1.)] {
        assert_eq!(d.property(vehicle, key), Some(&Value::Number(value)));
    }
    assert_eq!(d.property(vehicle, "HandBrake"), Some(&Value::Bool(true)));
}

#[test]
fn chaser_example_walks_around_the_wall_to_the_player() {
    let source = include_str!("../../../examples/cpp/chaser.cpp");
    let Some(wasm) = compile("Chaser", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let player = d.create(C::Part, ws).unwrap();
    d.set_name(player, "Target").unwrap();
    d.set_property(player, "Position", Value::Vector3([30., 2., 12.]))
        .unwrap();
    d.set_property(player, "Anchored", Value::Bool(false))
        .unwrap();
    let logs = vm.run_wasm(&mut d, None, "Chaser", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    let enemy = d.child(ws, "Enemy").expect("enemy");
    let at = |d: &DataModel| match d.property(enemy, "Position") {
        Some(Value::Vector3(p)) => *p,
        _ => [0.; 3],
    };
    let mut widest = 0f32;
    for _ in 0..160 {
        let logs = vm.tick(&mut d, 0.05);
        assert!(logs.is_empty(), "{:?}", prints(&logs));
        widest = widest.max((at(&d)[0] - 30.).abs());
    }
    assert!(widest > 7., "never went around: {widest}");
    let end = at(&d);
    assert!(end[2] > 8., "did not arrive: {end:?}");
}

#[test]
fn particle_example_creates_the_four_effects() {
    let source = include_str!("../../../examples/cpp/particles.cpp");
    let Some(wasm) = compile("Particles", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let logs = vm.run_wasm(&mut d, None, "Particles", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    for name in ["Fire", "Smoke", "Sparks", "Pickup"] {
        let base = d.child(ws, &format!("{name}Base")).expect("base");
        let emitter = d.child(base, name).expect("emitter");
        let Some(Value::Text(curve)) = d.property(emitter, "SizeCurve") else {
            panic!("{name} has no curve")
        };
        assert!(purna_core::anim::sample_curve::<1>(curve, 0.5).is_some());
    }
}

#[test]
fn npc_example_move_to_jumps_the_wall() {
    let source = include_str!("../../../examples/cpp/npc.cpp");
    let Some(wasm) = compile("Npc", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let logs = vm.run_wasm(&mut d, None, "Npc", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    let guard = d.child(ws, "Guard").expect("guard");
    let root = d.child(guard, "HumanoidRootPart").expect("root");
    let humanoid = d.child(guard, "Humanoid").expect("humanoid");
    assert_eq!(d.property(humanoid, "Moving"), Some(&Value::Bool(true)));
    let mut world = purna_physics::World::default();
    for _ in 0..300 {
        world.advance(&mut d, None, 1. / 60., [0.; 2], false);
    }
    let Some(Value::Vector3(end)) = d.property(root, "Position") else {
        panic!("no position")
    };
    assert!((end[2] + 20.).abs() < 0.5, "{end:?}");
    assert_eq!(d.property(humanoid, "Moving"), Some(&Value::Bool(false)));
}

#[test]
fn graphics_example_switches_lighting_options() {
    let source = include_str!("../../../examples/cpp/graphics.cpp");
    let Some(wasm) = compile("Graphics", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let lighting = d.service(C::Lighting);
    let logs = vm.run_wasm(&mut d, None, "Graphics", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    assert_eq!(d.property(lighting, "ShadowQuality"), Some(&Value::Enum(1)));
    assert_eq!(
        d.property(lighting, "AmbientOcclusion"),
        Some(&Value::Bool(true))
    );
    vm.input(&["3"], [0.; 2]).unwrap();
    vm.tick(&mut d, 0.1);
    assert_eq!(
        d.property(lighting, "FogEnabled"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn big_world_example_builds_the_field_and_toggles_streaming() {
    let source = include_str!("../../../examples/cpp/big_world.cpp");
    let Some(wasm) = compile("BigWorld", source) else {
        return;
    };
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let logs = vm.run_wasm(&mut d, None, "BigWorld", &wasm);
    assert!(logs.is_empty(), "{:?}", prints(&logs));
    assert!(d.children(ws).len() >= 1600);
    assert_eq!(d.property(ws, "StreamingEnabled"), Some(&Value::Bool(true)));
    assert_eq!(
        d.property(ws, "StreamingTargetRadius"),
        Some(&Value::Number(200.))
    );
    vm.input(&["G"], [0.; 2]).unwrap();
    vm.tick(&mut d, 0.1);
    assert_eq!(
        d.property(ws, "StreamingEnabled"),
        Some(&Value::Bool(false))
    );
}
