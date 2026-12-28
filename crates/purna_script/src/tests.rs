// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
mod session {
    use super::*;
    #[test]
    fn typed_cpp_and_update() {
        let mut vm = Runtime::new().unwrap();
        let mut d = DataModel::new();
        let out = vm.run(
            &mut d,
            None,
            r#"#include <Purna.hpp>
void Start() {
    int n = 4;
    std::cout << ++n << std::endl;
}
void Update(float dt) {
    purna::workspace().FindFirstChild("Baseplate")["Position"] = Vector3(dt,2,3);
}"#,
        );
        assert_eq!(out, vec![Message::Print("5".into())]);
        assert!(vm.tick(&mut d, 0.5).is_empty());
        let id = d.children(d.service(C::Workspace))[3];
        assert_eq!(
            d.property(id, "Position"),
            Some(&Value::Vector3([0.5, 2., 3.]))
        );
    }
    #[test]
    fn interrupts_loop() {
        let mut vm = Runtime::new().unwrap();
        assert!(matches!(
            vm.run(
                &mut DataModel::new(),
                None,
                cpp!(
                    r#"
    volatile int n = 0;
    while (true) {
        n = n + 1;
    }
"#
                )
            )
            .first(),
            Some(Message::Error(_))
        ));
    }
}

#[test]
fn examples_respond_to_player() {
    for (index, pos, expected) in [
        (0, [0., 12.5, -60.], "Finish"),
        (1, [-5., 2., -7.], "1 / 5"),
        (2, [-8., 2., -8.], "Gate open"),
        (3, [-6., 2., -8.], "2 / 4"),
        (4, [0., 2., -26.], "Safe!"),
        (5, [0., 2., -10.], "1 / 4"),
    ] {
        let mut d = purna_core::games::example(index).unwrap();
        let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
        d.set_name(id, "Player").unwrap();
        d.set_property(id, "Position", Value::Vector3(pos)).unwrap();
        let mut vm = Runtime::new().unwrap();
        let mut logs = vm.start(&mut d);
        logs.extend(vm.tick(&mut d, 0.016));
        let hud = d.children(d.service(C::StarterGui))[0];
        assert!(
            matches!(d.property(hud,"Text"),Some(Value::Text(t)) if t.contains(expected)),
            "{logs:?}"
        );
    }
}

#[test]
fn creates_and_respects_locks() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let lines = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = make("Part", service("Workspace"));
    p["Name"] = "CppBlock";
    p["Anchored"] = true;
    Warn(p.Name());
"#
        ),
    );
    assert_eq!(lines, vec![Message::Warn("CppBlock".into())]);
    let id = *d.children(d.service(C::Workspace)).last().unwrap();
    d.set_property(id, "Locked", Value::Bool(true)).unwrap();
    assert!(matches!(
        vm.run(
            &mut d,
            None,
            cpp!(
                r#"
    w("CppBlock")["Name"] = "changed";
"#
            )
        )
        .first(),
        Some(Message::Error(_))
    ));
    assert_eq!(d.name(id), Some("CppBlock"));
}
#[test]
fn syntax_check() {
    let mut d = DataModel::new();
    let id = d.children(d.service(C::ServerScriptService))[0];
    d.set_property(id, "Source", Value::Text("int =".into()))
        .unwrap();
    assert!(validate(&d).is_err());
    d.set_property(id, "Disabled", Value::Bool(true)).unwrap();
    validate(&d).unwrap();
}

#[test]
fn workspace_queries_observe_script_writes() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto hit = ws().Call("Raycast", {V(20, 10, 0), V(0, -15, 0)}).As<I>();
    check(ref(hit, "Instance") == w("Baseplate") && std::abs(num(hit, "Distance") - 10) < .01);
    check(ws().Call("Raycast", {V(20, 10, 0), V(0, -1, 0)}).IsNil());
    check(ws().Call("GetPartBoundsInBox", {V(0, 1, 0), V(1, 1, 1)}).items.size() == 1);
    w("SpawnLocation")["Position"] = V(0, -2, 0);
    check(ws().Call("GetPartsInPart", {w("SpawnLocation")}).items.at(0).As<I>() == w("Baseplate"));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
}

#[test]
fn contact_connections() {
    use purna_physics::Touch;
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = w("SpawnLocation");
    p.Once("Touched", [](I o) { P(o.Name()); });
    auto c = p.Connect("Touched", [] { __builtin_trap(); });
    c.Disconnect();
    p.Connect("TouchEnded", [] { P("end"); });
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    let ws = d.service(C::Workspace);
    let child = |c| {
        *d.children(ws)
            .iter()
            .find(|&&id| d.class(id) == Some(c))
            .unwrap()
    };
    let pair = (child(C::Part), child(C::SpawnLocation));
    let logs = vm.contacts(
        &mut d,
        &[
            Touch::Touched(pair),
            Touch::TouchEnded(pair),
            Touch::Touched(pair),
        ],
    );
    assert_eq!(
        logs,
        [
            Message::Print("Baseplate".into()),
            Message::Print("end".into())
        ]
    );
}
#[test]
fn humanoid_death_and_respawn() {
    let mut d = DataModel::new();
    let player = purna_physics::spawn(&mut d);
    let mut w = purna_physics::World::default();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto h = child(w("Player"), "Humanoid");
    h["WalkSpeed"] = 8;
    h.Connect("Died", [] { P("Died"); });
    h["Health"] = 0;
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    let mut events = vec![];
    for _ in 0..70 {
        w.advance(&mut d, Some(player), 1. / 60., [0., 0.], false);
        events.extend(vm.contacts(&mut d, w.events()));
    }
    assert_eq!(events, [Message::Print("Died".into())]);
    let h = d.children(player)[0];
    assert_eq!(d.property(h, "Health"), Some(&Value::Number(100.)));
    for _ in 0..10 {
        w.advance(&mut d, Some(player), 1. / 60., [1., 0.], false);
    }
    let Some(Value::Vector3(pos)) = d.property(player, "Position") else {
        panic!()
    };
    assert!((pos[0] - 8. / 6.).abs() < 0.05, "{pos:?}");
}

#[test]
fn services_advance_on_simulation_time() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let init = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto r = service("RunService");
    static int n = 0;
    static auto c = r.Connect("Heartbeat", [] { ++n; });
    r.Once("Heartbeat", [] { c.Disconnect(); });
    auto skip = task::delay(0, [] { __builtin_trap(); });
    task::cancel(skip);
    auto tween = service("TweenService")
                     .Call("Create", {service("Lighting"), TweenInfo{1},
                                      Value::Dictionary({{"ClockTime", 18}})})
                     .As<I>();
    tween.Once("Completed", [](const Args &a) { P(a[0].str); });
    tween.Call("Play");
    task::delay(1, [] { P(n); });
    co_await task::wait(.5);
    P("awake");
"#
        ),
    );
    assert_eq!(init, vec![]);
    assert_eq!(vm.tick(&mut d, 0.5), vec![Message::Print("awake".into())]);
    assert_eq!(
        d.property(d.service(C::Lighting), "ClockTime"),
        Some(&Value::Number(16.))
    );
    assert_eq!(
        vm.tick(&mut d, 0.5),
        vec![
            Message::Print("1".into()),
            Message::Print("Completed".into())
        ]
    );
}

#[test]
fn module_cache_and_cycles() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let id = d.create(C::ModuleScript, d.service(C::Workspace)).unwrap();
    d.set_property(
        id,
        "Source",
        Value::Text("#include \"Workspace.ModuleScript\"".into()),
    )
    .unwrap();
    let logs = vm.run(&mut d, None, "#include \"Workspace.ModuleScript\"");
    assert!(matches!(logs.first(),Some(Message::Error(e)) if e.contains("circular require")));
    d.set_property(id, "Source", Value::Text("inline int shared=0;".into()))
        .unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            "#include <Purna.hpp>\n#include \"Workspace.ModuleScript\"\n#include \"Workspace.ModuleScript\"\nvoid Start(){auto* a=&shared; ++shared;if(&shared!=a||*a!=1)__builtin_trap();}"
        ),
        vec![]
    );
}

#[test]
fn players_follow_the_session_character() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            cpp!(
                r#"
    check(game().Get<I>("Players").Call("GetPlayers").items.empty());
"#
            )
        ),
        vec![]
    );
    vm.set_character(purna_physics::spawn(&mut d)).unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            cpp!(
                r#"
    auto p = service("Players");
    check(ref(ref(p, "LocalPlayer"), "Character") == w("Player") &&
          p.Call("GetPlayerFromCharacter", {w("Player")}).As<I>() ==
              p.Call("GetPlayers").items.at(0).As<I>());
"#
            )
        ),
        vec![]
    );
}

#[test]
fn starter_round_trip_and_controls() {
    let mut d = DataModel::from_purna(&DataModel::new().to_purna().unwrap()).unwrap();
    validate(&d).unwrap();
    let mut vm = Runtime::new().unwrap();
    let (body, logs) = vm.start_player(&mut d, None);
    assert!(logs.is_empty(), "{logs:?}");
    let body = body.unwrap();
    assert_eq!(vm.started, 1);
    let root = d.child(body, "HumanoidRootPart").unwrap();
    let h = d.child(body, "Humanoid").unwrap();
    assert_eq!(
        d.property(root, "Position"),
        Some(&Value::Vector3([0., 3.15, 0.]))
    );
    assert!(d.child(body, "LeftFoot").is_some());
    assert!(d.child(body, "Animate").is_some());
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto h = child(w("Player"), "Humanoid");
    h.Connect("Running", [](double n) {
        if (n > 0)
            P("moving");
    });
    h.Connect("Jumping", [](const Args &a) {
        if (a[0].b)
            P("jump");
    });
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    vm.input(&["W", "Space"], [0., 0.]).unwrap();
    let logs = vm.tick(&mut d, 0.016);
    assert_eq!(
        logs,
        vec![
            Message::Print("moving".into()),
            Message::Print("jump".into())
        ]
    );
    assert_eq!(
        d.property(h, "MoveDirection"),
        Some(&Value::Vector3([0., 0., -1.]))
    );
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto c = w("Camera");
    check(ref(c, "CameraSubject") == child(w("Player"), "HumanoidRootPart") &&
          c.Get<CFrame>("CFrame").Position().z > 0);
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    vm.input(&["Right"], [10., 2.]).unwrap();
    assert!(vm.tick(&mut d, 0.016).is_empty());
    assert!(
        matches!(d.property(h,"MoveDirection"),Some(Value::Vector3([x,_,z])) if *x>0.9 && *z!=0.)
    );
    d.set_property(h, "Health", Value::Number(0.)).unwrap();
    assert!(vm.tick(&mut d, 0.016).is_empty());
    assert_eq!(
        d.property(h, "MoveDirection"),
        Some(&Value::Vector3([0.; 3]))
    );
}
#[test]
fn broken_avatar_has_no_fallback() {
    let mut d = DataModel::new();
    let starter = d.service(C::StarterPlayer);
    let modules = d.child(starter, "StarterPlayerScripts").unwrap();
    let avatar = d.child(modules, "Avatar").unwrap();
    d.set_property(avatar, "Source", Value::Text("#error broken avatar".into()))
        .unwrap();
    let mut vm = Runtime::new().unwrap();
    let (body, logs) = vm.start_player(&mut d, None);
    assert!(body.is_none());
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("broken avatar")));
    assert_eq!(vm.started, 0);
}
#[test]
fn clone_parent_destroy_and_wait() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto a = make("Folder"), b = make("Part", a);
    b["Name"] = "Box";
    auto c = a.Clone();
    check(!ref(c, "Parent") && c.GetChildren().size() == 1 && child(c, "Box") != b);
    c.SetParent(ws());
    c.Destroy();
    check(!ref(c, "Parent"));
    task::delay(.01, [b] { b["Name"] = "Ready"; });
    auto ready = co_await WaitForChild(a, "Ready", 1);
    check(ready == b);
    P("ready");
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(vm.tick(&mut d, 0.02), vec![Message::Print("ready".into())]);
}

#[test]
fn clone_limit_follows_subtree_not_whole_model() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    // Well past the old whole-model clone limit of 5,000, still far below the script cap.
    for _ in 0..6000 {
        d.create(C::Part, ws).unwrap();
    }
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto f = make("Folder");
    make("Part", f);
    auto c = f.Clone();
    check(c.GetChildren().size() == 1);
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
}

#[test]
fn script_instance_cap_blocks_new_and_clone() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let folder = d.create(C::Folder, ws).unwrap();
    while d.len() < purna_core::MAX_SCRIPT_INSTANCES {
        d.create(C::Part, ws).unwrap();
    }
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    check(!test(ws(), "new", {"Part", ws()}));
    check(!test(w("Folder"), "Clone"));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(d.subtree_len(folder), 1);
}

#[test]
fn diagnostic_line() {
    assert_eq!(syntax_error("Broken", "int a=2;\nint = 1;").unwrap().0, 2);
    assert!(syntax_error("Ok", "#include <Purna.hpp>\nint f(){return 2;}").is_none());
}
#[test]
fn cpp_drives_rapier_and_animation() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let mut world = purna_physics::World::default();
    let (body, logs) = vm.start_player(&mut d, Some([3., 3.15, 0.]));
    assert!(logs.is_empty(), "{logs:?}");
    let body = body.unwrap();
    let root = d.child(body, "HumanoidRootPart").unwrap();
    let h = d.child(body, "Humanoid").unwrap();
    let arm = d.child(body, "LeftUpperArm").unwrap();
    d.set_property(h, "WalkSpeed", Value::Number(6.)).unwrap();
    for i in 0..32 {
        let keys: &[&str] = if i < 10 {
            &[]
        } else if i == 26 {
            &["W", "Space"]
        } else {
            &["W"]
        };
        vm.input(keys, [0.; 2]).unwrap();
        let logs = vm.tick(&mut d, 1. / 60.);
        assert!(logs.is_empty(), "{logs:?}");
        let Some(Value::Vector3([x, _, z])) = d.property(h, "MoveDirection").cloned() else {
            panic!()
        };
        let jump = d.property(h, "Jump") == Some(&Value::Bool(true));
        world.advance(&mut d, Some(root), 1. / 60., [x, z], jump);
    }
    let pos = d.property(root, "Position");
    assert!(
        matches!(pos,Some(Value::Vector3([x,y,z])) if (*x-3.).abs()<0.1 && *y>4. && (*z+2.2).abs()<0.2),
        "{pos:?}"
    );
    assert_ne!(d.property(arm, "Rotation"), Some(&Value::Vector3([0.; 3])));
}

#[test]
fn failed_build_rolls_back_partial_objects() {
    let mut d = DataModel::new();
    let folder = d
        .child(d.service(C::StarterPlayer), "StarterPlayerScripts")
        .unwrap();
    let avatar = d.child(folder, "Avatar").unwrap();
    d.set_property(
        avatar,
        "Source",
        Value::Text(
            r#"void Pose(Instance,float,float){Instance::New("Model",purna::workspace());purna::workspace().Call("partial");}"#.into(),
        ),
    )
    .unwrap();
    let before = d.to_purna().unwrap();
    let mut client = Runtime::new().unwrap();
    let (body, logs) = client.start_player(&mut d, None);
    assert_eq!(body, None);
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("partial")));
    assert_eq!(d.to_purna().unwrap(), before);
}
#[test]
fn client_and_server_only_count_live_entry_points() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let sss = d.service(C::ServerScriptService);
    let default = d.children(sss)[0];
    d.set_property(default, "Disabled", Value::Bool(true))
        .unwrap();
    for (kind, text) in [(C::Script, "server"), (C::LocalScript, "client")] {
        let id = d.create(kind, ws).unwrap();
        d.set_property(
            id,
            "Source",
            Value::Text(format!(
                "#include <Purna.hpp>\nvoid Start(){{purna::Print(\"{text}\");}}"
            )),
        )
        .unwrap();
    }
    let mut server = Runtime::new().unwrap();
    let mut client = Runtime::new().unwrap();
    let (_, messages) = client.start_player(&mut d, None);
    assert_eq!(messages, vec![Message::Print("client".into())]);
    assert_eq!(client.started, 2);
    assert_eq!(server.start(&mut d), vec![Message::Print("server".into())]);
    assert_eq!(server.started, 1);
    let logs = server.run(
        &mut d,
        None,
        cpp!(
            r#"
    task::spawn([] { ws().Call("async error"); });
"#
        ),
    );
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("async error")));
}
#[test]
fn reflected_base_and_invalid_member() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    check(w("Baseplate").IsA("BasePart") && !w("Baseplate").IsA("Folder"));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    P(str(w("Baseplate"), "NoSuchProperty"));
"#
        ),
    );
    assert!(
        matches!(&logs[..],[Message::Error(text)] if text.contains("is not a valid member of Part")&&!text.contains("stack traceback")),
        "{logs:?}"
    );
}
#[test]
fn property_signals_are_deferred_and_once() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = w("Baseplate");
    auto s = p.Call("GetPropertyChangedSignal", {"Transparency"}).As<I>();
    check(s == p.Call("GetPropertyChangedSignal", {"Transparency"}).As<I>());
    s.Once("Changed", [] { P("once"); });
    s.Connect("Changed", [] { P("changed"); });
    p["Transparency"] = .5;
    p["Transparency"] = .5;
    p["Transparency"] = .8;
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(
        vm.tick(&mut d, 0.01),
        ["once", "changed", "changed"].map(|m| Message::Print(m.into()))
    );
}
#[test]
fn supported_constructors_and_material_ids() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = make("Part");
    p["Material"] = int(Material::Wood);
    check(num(p, "Material") == 1);
    auto v = make("StringValue", p);
    v["Value"] = "ok";
    check(str(v, "Value") == "ok");
    check(!test(ws(), "new", {"Animator", p}));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
}

#[test]
fn lookup_input_and_tween_controls() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    vm.input(&["W"], [3., -2.]).unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    check(w("Baseplate") && !w("Missing"));
    auto input = service("UserInputService");
    check(input.Call("IsKeyDown", {"W"}).b && !input.Call("IsKeyDown", {"S"}).b);
    auto d = input.Call("GetMouseDelta").As<V>();
    check(d.x == 3 && d.y == -2);
    auto t = service("TweenService")
                 .Call("Create",
                       {service("Lighting"), TweenInfo{1}, Value::Dictionary({{"ClockTime", 18}})})
                 .As<I>();
    t.Call("Play");
    t.Call("Pause");
    check(str(t, "PlaybackState") == "Paused");
    t.Call("Play");
    t.Call("Cancel");
    check(str(t, "PlaybackState") == "Cancelled");
"#
        ),
    );
    assert_eq!(logs, vec![]);
    assert_eq!(vm.tick(&mut d, 0.5), vec![]);
    assert_eq!(
        d.property(d.service(C::Lighting), "ClockTime"),
        Some(&Value::Number(14.))
    );
}

#[test]
fn simulation_signal_order() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    assert!(vm
        .run(
            &mut d,
            None,
            cpp!(
                r#"
    auto r = service("RunService");
    static int n = 0;
    r.Once("Stepped", [](const Args &a) {
        check(a[0].num == a[1].num && a[1].num == .25);
        ++n;
    });
    r.Once("PreSimulation", [](double dt) {
        check(n == 1 && dt == .25);
        ++n;
    });
    r.Once("PostSimulation", [](double dt) {
        check(n == 2 && dt == .25);
        ++n;
    });
    r.Once("Heartbeat", [] {
        check(n == 3);
        P("done");
    });
"#
            )
        )
        .is_empty());
    assert!(vm.pre_simulation(&mut d, 0.25).is_empty());
    assert_eq!(
        vm.post_simulation(&mut d, 0.25),
        vec![Message::Print("done".into())]
    );
}

#[test]
fn shape_queries_and_part_data() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    V pos(20, 10, 0), dir(0, -15, 0);
    auto base = w("Baseplate");
    auto hit = ws().Call("Spherecast", {pos, 1, dir}).As<I>();
    check(ref(hit, "Instance") == base && std::abs(num(hit, "Distance") - 9) < .02 &&
          vec(hit, "Normal").y > .99);
    check(num(hit, "Material") == num(base, "Material") && std::abs(vec(hit, "Position").y) < .02);
    auto box = ws().Call("Blockcast", {CFrame(pos), V(2, 2, 2), dir}).As<I>();
    check(ref(box, "Instance") == base && std::abs(num(box, "Distance") - 9) < .02);
    auto m = make("Model"), a = make("Part", m);
    a["Size"] = V(2, 2, 2);
    a["Position"] = pos;
    a["Anchored"] = false;
    check(a.Call("GetMass").num > 0);
    a["AssemblyLinearVelocity"] = V(2, 0, 0);
    a["AssemblyAngularVelocity"] = V(0, 1, 0);
    check(std::abs(a.Call("GetVelocityAtPosition", {pos + V(0, 0, 1)}).As<V>().x - 3) < .001);
    check(ref(ws().Call("Shapecast", {a, dir}).As<I>(), "Instance") == base);
    RaycastParams p;
    p.AddToFilter(m);
    auto ray = [&] {
        return ref(ws().Call("Raycast", {pos + V(0, 3, 0), dir, p}).As<I>(), "Instance");
    };
    check(ray() == base);
    p.FilterType = 1;
    check(ray() == a);
    OverlapParams o;
    o.FilterType = 1;
    check(ws().Call("GetPartBoundsInRadius", {pos, 2, o}).items.empty());
    o.AddToFilter(m);
    o.AddToFilter(base);
    o.MaxParts = 1;
    check(ws().Call("GetPartBoundsInRadius", {pos, 15, o}).items.size() == 1);
    check(ws().Call("GetPartBoundsInBox", {CFrame(pos), V(1, 1, 1), o}).items.at(0).As<I>() == a);
    a["CanCollide"] = false;
    o.RespectCanCollide = true;
    check(ws().Call("GetPartBoundsInRadius", {pos, 1, o}).items.empty());
    check(!test(ws(), "GetMass") && !test(a, "Spherecast", {pos, 1, dir}));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
}
#[test]
fn impulses_and_hierarchy() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto m = make("Model"), p = make("Part", m);
    m["Name"] = "Lab";
    p["Name"] = "Box";
    p["Anchored"] = false;
    check(ws().Call("FindFirstChild", {"Box", true}).As<I>() == p && !w("Box"));
    check(m.GetDescendants().at(0) == p && m.FindFirstChildOfClass("Part") == p);
    check(m.Call("FindFirstChildWhichIsA", {"BasePart"}).As<I>() == p &&
          p.Call("GetFullName").str == "Workspace.Lab.Box");
    check(p.Call("FindFirstAncestor", {"Lab"}).As<I>() == m &&
          p.Call("FindFirstAncestorOfClass", {"Model"}).As<I>() == m);
    check(p.Call("FindFirstAncestorWhichIsA", {"Instance"}).As<I>() == m);
    check(p.Call("IsDescendantOf", {ws()}).b && m.Call("IsAncestorOf", {p}).b &&
          !p.Call("IsAncestorOf", {p}).b);
    V j(p.Call("GetMass").num, 0, 0);
    p.Call("ApplyImpulse", {j});
    p.Call("ApplyImpulse", {j});
    check(std::abs(vec(p, "AssemblyLinearVelocity").x - 2) < .001);
    p.Call("ApplyAngularImpulse", {V(0, 1, 0)});
    check(vec(p, "AssemblyAngularVelocity").y > 0);
    p.Call("ApplyImpulseAtPosition", {j, vec(p, "Position") + V(0, 1, 0)});
    check(vec(p, "AssemblyAngularVelocity").z < 0);
    p["Anchored"] = true;
    auto old = vec(p, "AssemblyLinearVelocity");
    p.Call("ApplyImpulse", {j});
    check(vec(p, "AssemblyLinearVelocity") == old);
    check(!test(m, "ApplyImpulse", {j}));
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
}
#[test]
fn metadata_and_vm_context() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = make("Part"), c = service("CollectionService");
    p.Call("AddTag", {"Ladder"});
    c.Call("AddTag", {p, "Ladder"});
    check(c.Call("HasTag", {p, "Ladder"}).b && p.Call("HasTag", {"Ladder"}).b);
    check(c.Call("GetTags", {p}).items.size() == 1 &&
          p.Call("GetTags").items.at(0).str == "Ladder" &&
          c.Call("GetTagged", {"Ladder"}).items.at(0).As<I>() == p);
    c.Call("RemoveTag", {p, "Ladder"});
    p.Call("RemoveTag", {"Ladder"});
    check(c.Call("GetTagged", {"Ladder"}).items.empty());
    p.Call("SetAttribute", {"a", false});
    p.Call("SetAttribute", {"b", V(1, 0, 0)});
    p.Call("SetAttribute", {"c", 42});
    p.Call("SetAttribute", {"d", "test"});
    auto v = p.Call("GetAttributes").As<I>();
    check(vec(v, "b") == V(1, 0, 0) && num(v, "c") == 42 && str(v, "d") == "test" && !flag(v, "a"));
    p.Call("SetAttribute", {"a", nullptr});
    check(p.Call("GetAttribute", {"a"}).IsNil());
    check(!test(p, "SetAttribute", {"d", Value::Dictionary({})}) &&
          p.Call("GetAttribute", {"d"}).str == "test");
    check(!test(p, "SetAttribute", {"e", NAN}));
    check(service("RunService").Call("IsEdit").b);
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    d.set_property(
        d.child(d.service(C::Workspace), "Baseplate").unwrap(),
        "Locked",
        Value::Bool(true),
    )
    .unwrap();
    assert!(vm
        .run(
            &mut d,
            None,
            cpp!(
                r#"
    check(!test(w("Baseplate"), "AddTag", {"locked"}));
"#
            )
        )
        .is_empty());
    let mut d = DataModel::new();
    vm.start(&mut d);
    assert!(vm
        .run(
            &mut d,
            None,
            cpp!(
                r#"
    auto r = service("RunService");
    check(r.Call("IsServer").b && r.Call("IsRunning").b && !r.Call("IsClient").b);
"#
            )
        )
        .is_empty());
    let mut client = Runtime::new().unwrap();
    assert!(client.start_player(&mut d, None).0.is_some());
    assert!(client
        .run(
            &mut d,
            None,
            cpp!(
                r#"
    auto r = service("RunService");
    check(r.Call("IsClient").b && !r.Call("IsServer").b && !r.Call("IsEdit").b);
"#
            )
        )
        .is_empty());
}

#[test]
fn value_objects_fire_changed_and_round() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto n = make("IntValue");
    n["Value"] = 2.6;
    check(num(n, "Value") == 3);
    n.Connect("Changed", [](double v) {
        ws().Call("SetAttribute", {"seen", v});
        ws().Call("SetAttribute", {"count", ws().Call("GetAttribute", {"count"}).As<int>() + 1});
    });
    n["Value"] = 7;
    n["Value"] = 7;
    auto s = make("StringValue");
    s["Value"] = "hi";
    check(str(s, "Value") == "hi");
    auto target = make("Part"), o = make("ObjectValue");
    check(!ref(o, "Value"));
    o.Connect("Changed", [] {
        ws().Call("SetAttribute", {"hits", ws().Call("GetAttribute", {"hits"}).As<int>() + 1});
    });
    o["Value"] = target;
    check(ref(o, "Value") == ref(o, "Value") && ref(o, "Value") == target);
    target.Destroy();
    check(!ref(o, "Value"));
    auto c = make("CFrameValue");
    check(c.Get<CFrame>("Value").p == V());
    c["Value"] = CFrame(1, 2, 3);
    check(c.Get<CFrame>("Value").p == V(1, 2, 3));
    P("ok");
"#
        ),
    );
    assert_eq!(out, vec![Message::Print("ok".into())], "{out:?}");
    assert!(vm.tick(&mut d, 0.1).is_empty());
    assert!(vm.tick(&mut d, 0.1).is_empty());
    let attrs = d.attributes(d.service(C::Workspace)).unwrap();
    assert_eq!(attrs.get("seen"), Some(&Value::Number(7.)));
    assert_eq!(attrs.get("count"), Some(&Value::Number(1.)));
    assert_eq!(attrs.get("hits"), Some(&Value::Number(1.)));
}

#[test]
fn bindables_connect_fire_and_invoke() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto e = make("BindableEvent");
    static int got = 0;
    e.Connect("Event", [](const Args &a) { got = a[0].num + a[1].num; });
    e.Call("Fire", {2, 5});
    auto bell = make("BindableEvent");
    task::spawn([bell]() -> Task {
        auto args = co_await NextEvent(bell, "Event");
        P(args.at(0).str);
    });
    bell.Call("Fire", {"waited"});
    auto f = make("BindableFunction");
    f.OnInvoke("OnInvoke", [](const Args &a) { return Args{a[0].num * 2, "done"}; });
    auto result = co_await Invoke(f, "Invoke", {21});
    check(got == 7 && result[0].num == 42 && result[1].str == "done");
    check(!test(make("BindableFunction"), "Invoke") && !test(e, "Invoke"));
    P("ok");
"#
        ),
    );
    assert_eq!(
        out,
        vec![Message::Print("waited".into()), Message::Print("ok".into())],
        "{out:?}"
    );
}

#[test]
fn debris_removes_items_after_their_lifetime() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = make("Part");
    p["Name"] = "Brief";
    service("Debris").Call("AddItem", {p, .5});
    check(w("Brief"));
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    vm.tick(&mut d, 0.25);
    assert!(d.child(d.service(C::Workspace), "Brief").is_some());
    vm.tick(&mut d, 0.5);
    assert!(d.child(d.service(C::Workspace), "Brief").is_none());
}

#[test]
fn weld_parts_read_back_as_instances_and_survive_renames() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto a = make("Part"), b = make("Part");
    a["Name"] = "Base";
    b["Name"] = "Arm";
    auto joint = make("WeldConstraint", a);
    check(!ref(joint, "Part0") && !ref(joint, "Part1"));
    joint["Part0"] = a;
    joint["Part1"] = b;
    check(ref(joint, "Part0") == a && ref(joint, "Part1") == b && flag(joint, "Enabled"));
    static int seen = 0;
    joint.Call("GetPropertyChangedSignal", {"Part1"}).As<I>().Connect("Changed", [] { ++seen; });
    joint.Set("Part1", nullptr);
    co_await task::wait();
    check(!ref(joint, "Part1") && seen == 1);
    check(!test(joint, "set", {"Part0", ws()}) && !test(joint, "set", {"Part0", 5}));
    auto weld = make("Weld", a);
    weld["Part0"] = b;
    check(ref(weld, "Part0") == b);
    b.Destroy();
    check(!ref(weld, "Part0"));
    P("ok");
"#
        ),
    );
    let mut out = out;
    for _ in 0..3 {
        out.extend(vm.tick(&mut d, 0.01));
    }
    assert_eq!(out, vec![Message::Print("ok".into())], "{out:?}");
}

#[test]
fn remote_events_loop_back_in_one_vm() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    vm.set_character(d.service(C::Workspace)).unwrap();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto r = make("RemoteEvent");
    static int heard = 0;
    r.Connect("OnServerEvent", [](const Args &a) {
        check(a[0].As<I>().Name() == "Player" && a[1].str == "x" && a[2].num == 2);
        ++heard;
    });
    r.Call("FireServer", {"x", 2});
    r.Connect("OnClientEvent", [](const Args &a) {
        check(a[0].str == (heard == 1 ? "all" : "one") &&
              str(a[1].As<I>(), "k") == (heard == 1 ? "v" : "w"));
        ++heard;
    });
    r.Call("FireAllClients", {"all", Value::Dictionary({{"k", "v"}})});
    auto player = ref(service("Players"), "LocalPlayer");
    r.Call("FireClient", {player, "one", Value::Dictionary({{"k", "w"}})});
    check(!test(r, "FireClient", {nullptr}) && !test(make("RemoteFunction"), "FireServer"));
    auto f = make("RemoteFunction");
    auto c = f.OnInvoke("OnServerInvoke",
                        [](const Args &a) { return Args{a[1].num + 1, a[0].As<I>().Name()}; });
    auto ans = co_await Invoke(f, "InvokeServer", {41});
    check(heard == 3 && ans[0].num == 42 && ans[1].str == "Player");
    c.Disconnect();
    check(!test(make("RemoteFunction"), "InvokeServer"));
    f.OnInvoke("OnClientInvoke", [](const Args &) { return InvokeError{"boom"}; });
    auto err = co_await TryInvoke(f, "InvokeClient", {player, 1});
    check(!err.ok && err.error == "boom");
    f.Connect("OnServerInvoke", [f](const Args &a) {
        task::delay(.1, [f, id = a[0]] { f.Call("Respond", {id, "late"}); });
    });
    auto request = f.Call("InvokeServer").As<I>();
    static bool late = false;
    request.Once("Result", [](const Args &a) {
        check(a[0].b && a[1].str == "late");
        late = true;
        P("late");
    });
    check(!late);
    P("ok");
"#
        ),
    );
    assert_eq!(out, vec![Message::Print("ok".into())], "{out:?}");
    assert_eq!(vm.tick(&mut d, 0.2), vec![Message::Print("late".into())]);
    assert!(vm.tick(&mut d, 0.2).is_empty());
}

#[test]
fn remote_events_cross_between_bridged_vms() {
    let mut server = Runtime::new().unwrap();
    let mut client = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let r = d.create(C::RemoteEvent, ws).unwrap();
    d.set_name(r, "Ping").unwrap();
    let f = d.create(C::RemoteFunction, ws).unwrap();
    d.set_name(f, "Ask").unwrap();
    for vm in [&mut server, &mut client] {
        vm.set_character(ws).unwrap();
        vm.bridge().unwrap();
    }
    let out = server.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto r = w("Ping");
    r.Connect("OnServerEvent", [r](const Args &a) {
        P("server got", a[1].str, "from", a[0].As<I>().Name(), "at", a[2].As<V>().x);
        r.Call("FireAllClients", {"pong", r});
    });
    w("Ask").OnInvoke("OnServerInvoke", [](const Args &a) { return Args{a[1].num * 2}; });
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    let out = client.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto r = w("Ping");
    r.Connect("OnClientEvent",
              [](const Args &a) { P("client got", a[0].str, a[1].As<I>().Name()); });
    r.Call("FireServer", {"ping", V(7, 0, 0)});
    auto a = co_await Invoke(w("Ask"), "InvokeServer", {21});
    P("answer", a[0].num);
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    let mut seen = vec![];
    for _ in 0..4 {
        for packet in client.take_outbox() {
            seen.extend(server.deliver(&mut d, &[packet]));
        }
        for packet in server.take_outbox() {
            seen.extend(client.deliver(&mut d, &[packet]));
        }
        seen.extend(server.tick(&mut d, 0.01));
        seen.extend(client.tick(&mut d, 0.01));
    }
    let texts: Vec<_> = seen
        .iter()
        .map(|m| match m {
            Message::Print(t) => t.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert!(
        texts.contains(&"server got ping from Player at 7"),
        "{texts:?}"
    );
    assert!(texts.contains(&"client got pong Ping"), "{texts:?}");
    assert!(texts.contains(&"answer 42"), "{texts:?}");
}

#[test]
fn proximity_prompts_trigger_after_their_hold_duration() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = make("ProximityPrompt", make("Part"));
    check(str(p, "ActionText") == "Interact" && num(p, "HoldDuration") == 0);
    static S log;
    p.Connect("Triggered", [] { log += "T"; });
    p.Connect("TriggerEnded", [] { log += "E"; });
    p.Connect("PromptButtonHoldBegan", [] { log += "B"; });
    p.Call("InputHoldBegin");
    p.Call("InputHoldEnd");
    co_await task::wait();
    check(log == "BTE");
    log.clear();
    p["HoldDuration"] = .3;
    p.Call("InputHoldBegin");
    co_await task::wait(.1);
    check(log == "B");
    co_await task::wait(.3);
    check(log == "BT");
    p.Call("InputHoldEnd");
    co_await task::wait();
    check(log == "BTE");
    log.clear();
    p["Enabled"] = false;
    p.Call("InputHoldBegin");
    co_await task::wait();
    check(log.empty() && !test(ref(p, "Parent"), "InputHoldBegin"));
    P("ok");
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    let mut completions = 0;
    for _ in 0..20 {
        let logs = vm.tick(&mut d, 0.05);
        completions += usize::from(!logs.is_empty());
        assert!(
            logs.is_empty() || logs == vec![Message::Print("ok".into())],
            "{logs:?}"
        );
    }
    assert_eq!(completions, 1);
}

#[test]
fn proximity_prompts_follow_the_player_and_the_key() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let player = d.create(C::Part, ws).unwrap();
    d.set_name(player, "Hero").unwrap();
    vm.set_character(player).unwrap();
    let door = d.create(C::Part, ws).unwrap();
    d.set_name(door, "Door").unwrap();
    d.set_property(door, "Position", Value::Vector3([0., 0., 30.]))
        .unwrap();
    let prompt = d.create(C::ProximityPrompt, door).unwrap();
    d.set_property(prompt, "MaxActivationDistance", Value::Number(10.))
        .unwrap();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto p = child(w("Door"), "ProximityPrompt");
    p.Connect("PromptShown", [] { P("shown"); });
    p.Connect("PromptHidden", [] { P("hidden"); });
    p.Connect("Triggered", [](I who) { P("triggered", who.Name()); });
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    let step = |vm: &mut Runtime, d: &mut DataModel, keys: &[&str]| {
        vm.input(keys, [0.; 2]).unwrap();
        let mut logs = vec![];
        for _ in 0..3 {
            logs.extend(vm.tick(d, 0.05));
        }
        logs
    };
    let mut seen = step(&mut vm, &mut d, &["E"]);
    assert!(seen.is_empty(), "too far away: {seen:?}");
    d.set_property(player, "Position", Value::Vector3([0., 0., 25.]))
        .unwrap();
    seen.extend(step(&mut vm, &mut d, &[]));
    seen.extend(step(&mut vm, &mut d, &["E"]));
    seen.extend(step(&mut vm, &mut d, &[]));
    d.set_property(player, "Position", Value::Vector3([0., 0., 0.]))
        .unwrap();
    seen.extend(step(&mut vm, &mut d, &[]));
    assert_eq!(
        seen,
        vec![
            Message::Print("shown".into()),
            Message::Print("triggered Player".into()),
            Message::Print("hidden".into()),
        ]
    );
}

#[test]
fn click_detectors_fire_for_a_player_in_range() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let player = d.create(C::Part, ws).unwrap();
    vm.set_character(player).unwrap();
    let button = d.create(C::Part, ws).unwrap();
    d.set_name(button, "Button").unwrap();
    d.set_property(button, "Position", Value::Vector3([0., 0., 20.]))
        .unwrap();
    let click = d.create(C::ClickDetector, button).unwrap();
    assert_eq!(
        d.property(click, "MaxActivationDistance"),
        Some(&Value::Number(32.))
    );
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto c = child(w("Button"), "ClickDetector");
    c.Connect("MouseClick", [](I who) { P("click", who.Name()); });
    c.Connect("RightMouseClick", [] { P("right"); });
    c.Connect("MouseHoverEnter", [] { P("enter"); });
    c.Connect("MouseHoverLeave", [] { P("leave"); });
"#
        ),
    );
    assert!(out.is_empty(), "{out:?}");
    let mut seen = vm.hover(&mut d, Some(button));
    seen.extend(vm.hover(&mut d, Some(button)));
    seen.extend(vm.click(&mut d, button, false));
    seen.extend(vm.click(&mut d, button, true));
    seen.extend(vm.hover(&mut d, None));
    d.set_property(click, "MaxActivationDistance", Value::Number(5.))
        .unwrap();
    seen.extend(vm.click(&mut d, button, false));
    seen.extend(vm.hover(&mut d, Some(button)));
    seen.extend(vm.tick(&mut d, 0.01));
    seen.extend(vm.tick(&mut d, 0.01));
    let texts: Vec<_> = seen
        .iter()
        .map(|m| match m {
            Message::Print(t) => t.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(texts, ["enter", "click Player", "right", "leave"]);
}

fn hero(d: &mut DataModel, vm: &mut Runtime, at: [f32; 3]) -> (InstanceId, InstanceId, InstanceId) {
    let ws = d.service(C::Workspace);
    let model = d.create(C::Model, ws).unwrap();
    d.set_name(model, "Hero").unwrap();
    let root = d.create(C::Part, model).unwrap();
    d.set_name(root, "HumanoidRootPart").unwrap();
    d.set_property(root, "Position", Value::Vector3(at))
        .unwrap();
    d.set_property(root, "Size", Value::Vector3([2., 4., 2.]))
        .unwrap();
    let humanoid = d.create(C::Humanoid, model).unwrap();
    vm.set_character(model).unwrap();
    (model, root, humanoid)
}
fn run_to_ok(vm: &mut Runtime, d: &mut DataModel, source: &str, ticks: usize) {
    let out = vm.run(d, None, source);
    let mut seen = out.contains(&Message::Print("ok".into()));
    assert!(
        out.iter().all(|m| !matches!(m, Message::Error(_))),
        "{out:?}"
    );
    for _ in 0..ticks {
        for log in vm.tick(d, 0.05) {
            match log {
                Message::Print(t) if t == "ok" => seen = true,
                other => panic!("{other:?}"),
            }
        }
    }
    assert!(seen, "script never reached its final print");
}

#[test]
fn tools_equip_activate_and_unequip() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    hero(&mut d, &mut vm, [0., 3., 0.]);
    run_to_ok(
        &mut vm,
        &mut d,
        cpp!(
            r#"
    auto hero = w("Hero"), h = child(hero, "Humanoid"), pack = make("Folder", hero);
    pack["Name"] = "Backpack";
    auto tool = make("Tool", pack);
    tool["Name"] = "Sword";
    check(flag(tool, "Enabled") && flag(tool, "CanBeDropped") && flag(tool, "RequiresHandle") &&
          str(tool, "ToolTip").empty());
    auto handle = make("Part", tool);
    handle["Name"] = "Handle";
    handle["Position"] = V(80, 1, 80);
    static S log;
    tool.Connect("Equipped", [](I mouse) { log += "equipped:" + mouse.Name(); });
    tool.Connect("Unequipped", [] { log += ",unequipped"; });
    tool.Connect("Activated", [] { log += ",activated"; });
    tool.Call("Activate");
    co_await task::wait();
    check(log.empty());
    h.Call("EquipTool", {tool});
    check(ref(tool, "Parent") == hero && flag(handle, "Anchored") && !flag(handle, "CanCollide"));
    tool.Call("Activate");
    tool["Enabled"] = false;
    tool.Call("Activate");
    tool["Enabled"] = true;
    co_await task::wait();
    check(log == "equipped:Mouse,activated");
    static int released = 0;
    tool.Connect("Deactivated", [] { ++released; });
    tool.Call("Deactivate");
    tool.Call("Deactivate");
    co_await task::wait();
    check(released == 1 && !test(h, "Deactivate"));
    h.Call("UnequipTools");
    co_await task::wait();
    check(ref(tool, "Parent") == pack && !flag(handle, "Anchored") && flag(handle, "CanCollide") &&
          log == "equipped:Mouse,activated,unequipped");
    check(!test(tool, "get", {"Nope"}));
    P("ok");
"#
        ),
        10,
    );
}

#[test]
fn tools_are_picked_up_hotbar_equipped_and_dropped() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let (model, _, _) = hero(&mut d, &mut vm, [0., 3., 0.]);
    let pack = d.create(C::Folder, model).unwrap();
    d.set_name(pack, "Backpack").unwrap();
    run_to_ok(
        &mut vm,
        &mut d,
        cpp!(
            r#"
    auto tool = make("Tool"), h = make("Part", tool);
    h["Name"] = "Handle";
    h["Position"] = V(2, 1, 0);
    co_await task::wait(.3);
    check(ref(tool, "Parent") == child(w("Hero"), "Backpack"));
    P("ok");
"#
        ),
        8,
    );
    let tool = d.child(pack, "Tool").expect("tool is in the backpack");
    let hold = |vm: &mut Runtime, d: &mut DataModel, keys: &[&str]| {
        vm.input(keys, [0.; 2]).unwrap();
        for _ in 0..2 {
            assert!(vm.tick(d, 0.05).is_empty());
        }
    };
    hold(&mut vm, &mut d, &["1"]);
    assert_eq!(d.parent(tool), Some(model), "key 1 equips the first tool");
    hold(&mut vm, &mut d, &[]);
    hold(&mut vm, &mut d, &["1"]);
    assert_eq!(d.parent(tool), Some(pack), "key 1 again puts it away");
    hold(&mut vm, &mut d, &[]);
    hold(&mut vm, &mut d, &["1"]);
    hold(&mut vm, &mut d, &[]);
    hold(&mut vm, &mut d, &["Backspace"]);
    assert_eq!(d.parent(tool), Some(d.service(C::Workspace)), "dropped");
}

#[test]
fn accessories_follow_the_head() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let (model, _, _) = hero(&mut d, &mut vm, [0., 3., 0.]);
    let head = d.create(C::Part, model).unwrap();
    d.set_name(head, "Head").unwrap();
    d.set_property(head, "Position", Value::Vector3([0., 6., 0.]))
        .unwrap();
    d.set_property(head, "Size", Value::Vector3([1., 1., 1.]))
        .unwrap();
    run_to_ok(
        &mut vm,
        &mut d,
        cpp!(
            r#"
    auto hero = w("Hero"), hat = make("Accessory"), h = make("Part", hat),
         hum = child(hero, "Humanoid");
    h["Name"] = "Handle";
    h["Size"] = V(1, 1, 1);
    check(num(hat, "AccessoryType") == 1);
    hum.Call("AddAccessory", {hat});
    co_await task::wait(.2);
    check(hum.Call("GetAccessories").items.size() == 1 && std::abs(vec(h, "Position").y - 7) < .1);
    child(hero, "Head")["Position"] = V(0, 10, 0);
    co_await task::wait(.2);
    check(std::abs(vec(h, "Position").y - 11) < .1);
    hum.Call("RemoveAccessories");
    check(hum.Call("GetAccessories").items.empty());
    P("ok");
"#
        ),
        10,
    );
}

#[test]
fn seats_seat_the_player_and_release_on_jump() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let (_, root, humanoid) = hero(&mut d, &mut vm, [0., 3., 0.]);
    let seat = d.create(C::Seat, ws).unwrap();
    d.set_property(seat, "Position", Value::Vector3([30., 0.5, 0.]))
        .unwrap();
    run_to_ok(
        &mut vm,
        &mut d,
        cpp!(
            r#"
    auto seat = w("Seat"), hero = w("Hero"), h = child(hero, "Humanoid");
    check(!ref(seat, "Occupant") && !flag(seat, "Disabled") && !ref(h, "SeatPart"));
    static S log;
    h.Connect("Seated", [seat](const Args &a) {
        log += (a[0].b ? "true:" : "false:");
        log += a[1].As<I>() == seat ? "true" : "false";
    });
    seat["Disabled"] = true;
    check(!seat.Call("Sit", {h}).b);
    seat["Disabled"] = false;
    check(seat.Call("Sit", {h}).b);
    co_await task::wait(.1);
    check(ref(seat, "Occupant") == h && ref(h, "SeatPart") == seat && flag(h, "Sit"));
    auto r = child(hero, "HumanoidRootPart");
    check(flag(r, "Anchored") && std::abs(vec(r, "Position").x - 30) < .01 &&
          std::abs(vec(r, "Position").y - 2.6) < .01);
    h["Sit"] = false;
    co_await task::wait(.1);
    check(!ref(seat, "Occupant") && !ref(h, "SeatPart") && !flag(r, "Anchored") &&
          log == "true:truefalse:false");
    P("ok");
"#
        ),
        10,
    );
    // Standing next to the seat again sits down once the exit cool-down is over;
    // standing up needs a fresh jump press.
    let tick = |vm: &mut Runtime, d: &mut DataModel, keys: &[&str], n: usize| {
        vm.input(keys, [0.; 2]).unwrap();
        for _ in 0..n {
            assert!(vm.tick(d, 0.05).is_empty());
        }
    };
    d.set_property(root, "Position", Value::Vector3([30., 3., 0.]))
        .unwrap();
    tick(&mut vm, &mut d, &[], 4);
    assert_eq!(
        d.property(humanoid, "Sit"),
        Some(&Value::Bool(false)),
        "the exit cool-down stops an instant re-seat"
    );
    tick(&mut vm, &mut d, &[], 40);
    assert_eq!(d.property(humanoid, "Sit"), Some(&Value::Bool(true)));
    tick(&mut vm, &mut d, &["Space"], 2);
    assert_eq!(d.property(humanoid, "Sit"), Some(&Value::Bool(false)));
}

#[test]
fn vehicle_seats_report_throttle_and_steer() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let (_, root, humanoid) = hero(&mut d, &mut vm, [0., 3., 0.]);
    let seat = d.create(C::VehicleSeat, ws).unwrap();
    d.set_property(seat, "Position", Value::Vector3([20., 0.5, 0.]))
        .unwrap();
    assert_eq!(d.property(seat, "MaxSpeed"), Some(&Value::Number(25.)));
    d.set_property(root, "Position", Value::Vector3([20., 3., 0.]))
        .unwrap();
    for _ in 0..4 {
        assert!(vm.tick(&mut d, 0.05).is_empty());
    }
    assert_eq!(d.property(humanoid, "Sit"), Some(&Value::Bool(true)));
    vm.input(&["W", "D"], [0.; 2]).unwrap();
    assert!(vm.tick(&mut d, 0.05).is_empty());
    assert_eq!(d.property(seat, "Throttle"), Some(&Value::Number(1.)));
    assert_eq!(d.property(seat, "Steer"), Some(&Value::Number(1.)));
    vm.input(&["S", "A"], [0.; 2]).unwrap();
    assert!(vm.tick(&mut d, 0.05).is_empty());
    assert_eq!(d.property(seat, "Throttle"), Some(&Value::Number(-1.)));
    assert_eq!(d.property(seat, "Steer"), Some(&Value::Number(-1.)));
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    auto s = w("VehicleSeat");
    check(num(s, "ThrottleFloat") == -1 && ref(s, "Occupant"));
    P("ok");
"#
        ),
    );
    assert_eq!(out, vec![Message::Print("ok".into())]);
    vm.input(&["Space"], [0.; 2]).unwrap();
    assert!(vm.tick(&mut d, 0.05).is_empty());
    assert_eq!(d.property(seat, "Throttle"), Some(&Value::Number(0.)));
    assert_eq!(d.property(seat, "Steer"), Some(&Value::Number(0.)));
}

#[test]
fn native_part_joint_and_mover_classes_work_from_scripts() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    for (auto name : {"WedgePart", "CornerWedgePart", "TrussPart"}) {
        auto p = make(name);
        check(str(p, "ClassName") == name && p.IsA("BasePart"));
        p["Anchored"] = true;
    }
    auto a = make("Attachment", w("WedgePart"));
    for (auto name : {"HingeConstraint", "BallSocketConstraint", "PrismaticConstraint",
                      "SpringConstraint", "RopeConstraint", "RodConstraint"}) {
        auto j = make(name, w("WedgePart"));
        j["Attachment0"] = a;
        check(ref(j, "Attachment0") == a && !test(j, "set", {"Attachment1", w("TrussPart")}));
    }
    for (auto name : {"LinearVelocity", "AngularVelocity", "VectorForce", "Torque"}) {
        auto m = make(name, w("TrussPart"));
        m["Vector"] = V(1, 2, 3);
        check(vec(m, "Vector").y == 2);
    }
    make("AlignPosition", w("TrussPart"))["Position"] = V(0, 9, 0);
    make("AlignOrientation", w("TrussPart"))["Rotation"] = V(0, 90, 0);
"#
        ),
    );
    assert_eq!(out, vec![], "{out:?}");
}

#[test]
fn transforms_round_trip() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            cpp!(
                r#"
    auto p = make("Part");
    p["CFrame"] = CFrame(1, 2, 3) * CFrame::Angles(0, 1.57079633f, 0);
    auto cf = p.Get<CFrame>("CFrame");
    check(vec(p, "Position") == V(1, 2, 3));
    check((cf.LookVector() + V(1, 0, 0)).Magnitude() < .001);
    V one(1, 1, 1);
    check((cf.Inverse() * (cf * one) - one).Magnitude() < .001);
"#
            )
        ),
        vec![]
    );
}

#[test]
fn canvas_and_key_edges_work_from_cpp() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    vm.input(&["E"], [0.; 2]).unwrap();
    let logs = vm.run(
        &mut d,
        None,
        cpp!(
            r#"
    check(purna::WasKeyPressed("E") && purna::IsKeyDown("E"));
    purna::Canvas2D canvas(160,90);
    canvas.follow(90,50);
    canvas.begin(0,0);
    canvas.drawRect(10,5,8,8,0xff);
    canvas.drawSprite("hero.png",10,5,8,8,8,0,8,8);
    canvas.drawTilemap("level.csv","tiles.png",8);
    canvas.drawText("Çığ",1,2);
    canvas.present();
    auto music=purna::PlayMusic("loop.ogg",0.25f);
    check(music.Get<bool>("Looped"));
    purna::FadeVolume(music,0.5f,1);
"#
        ),
    );
    assert!(logs.is_empty(), "{logs:?}");
    let frame = vm.canvas().unwrap();
    assert!(frame.starts_with("B160 90 0 \nR0 0 8 8 255 \nS0 0 8 8 8 0 8 8 hero.png\n"));
    assert!(frame.contains("level.csv\ttiles.png"));
    assert!(frame.contains("Çığ"));
    vm.input(&["E"], [0.; 2]).unwrap();
    assert!(vm.api.lock().unwrap().pressed.is_empty());
    vm.input(&[], [0.; 2]).unwrap();
    vm.input(&["E"], [0.; 2]).unwrap();
    assert!(vm.api.lock().unwrap().pressed.contains("E"));
}

#[test]
fn press_between_ticks_lasts_for_one_update() {
    let vm = Runtime::new().unwrap();
    vm.sample_keys(&["E"]);
    vm.sample_keys(&[]);
    vm.input(&[], [0.; 2]).unwrap();
    assert!(vm.api.lock().unwrap().pressed.contains("E"));
    assert!(vm.api.lock().unwrap().keys.is_empty());
    vm.input(&[], [0.; 2]).unwrap();
    assert!(vm.api.lock().unwrap().pressed.is_empty());
}

#[test]
fn purna_source_round_trips_and_uses_the_cpp_runtime() {
    let mut d =
        purna_core::games::from_cpp_sources(&[("Move.server.cpp", crate::language::TEMPLATE)])
            .unwrap();
    d = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    assert!(crate::cpp_sources(&d)
        .unwrap()
        .iter()
        .any(|(name, src)| name == "Move" && src.contains("void Update(")));
    let mut vm = Runtime::new().unwrap();
    let logs = vm.start(&mut d);
    assert!(logs.is_empty(), "{logs:?}");
    let part = d.child(d.service(C::Workspace), "kutu").unwrap();
    assert_eq!(d.property(part, "Anchored"), Some(&Value::Bool(true)));
    vm.input(&["D"], [0.; 2]).unwrap();
    assert!(vm.tick(&mut d, 0.5).is_empty());
    assert_eq!(
        d.property(part, "Position"),
        Some(&Value::Vector3([11., 4., 0.]))
    );
    vm.input(&["E"], [0.; 2]).unwrap();
    assert_eq!(
        vm.tick(&mut d, 0.01),
        vec![Message::Print("Kutu başlangıca döndü".into())]
    );
    assert_eq!(
        d.property(part, "Position"),
        Some(&Value::Vector3([8., 4., 0.]))
    );
}
