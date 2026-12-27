//! Behaviour tests for the Roblox classes added with the C++ scripting milestone: Sound, SoundGroup,
//! Animation, Animator (+ AnimationTrack), ParticleEmitter, Fire, Smoke, Sparkles, Beam, Trail,
//! Decal, Texture, Configuration and HttpService. Every script runs in the C++ WebAssembly runtime.
use super::*;

fn play(src: &str, seconds: f32) -> Vec<String> {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let mut out = vm.run(&mut d, None, src);
    let mut t = 0.0;
    while t < seconds {
        out.extend(vm.tick(&mut d, 0.05));
        t += 0.05;
    }
    out.into_iter()
        .map(|m| match m {
            Message::Print(t) => t,
            Message::Warn(t) => format!("warn:{t}"),
            Message::Error(t) => format!("error:{t}"),
        })
        .collect()
}

#[test]
fn sound_plays_pauses_resumes_loops_and_ends() {
    let src = cpp!(
        r#"
    auto s = make("Sound");
    s["TimeLength"] = 1;
    s["SoundId"] = "rbxassetid://12345";
    static S events;
    for (S k : {"Played", "Paused", "Resumed", "Stopped", "Ended", "DidLoop"})
        s.Connect(k, [k] {
            if (!events.empty())
                events += ",";
            events += k;
        });
    s.Call("Play");
    P(flag(s, "IsPlaying"), flag(s, "Playing"), str(s, "SoundId"));
    co_await task::wait(.3);
    auto frozen = num(s, "TimePosition");
    P(frozen > .25 && frozen < .45);
    s.Call("Pause");
    P(flag(s, "IsPlaying"), flag(s, "IsPaused"), flag(s, "Playing"));
    co_await task::wait(.3);
    P(num(s, "TimePosition") == frozen);
    s.Call("Resume");
    co_await task::wait(1);
    P(flag(s, "IsPlaying"), num(s, "TimePosition"), events);
    s["Looped"] = true;
    s.Call("Play");
    co_await task::wait(1.25);
    P(flag(s, "IsPlaying"), num(s, "TimePosition") > .1 && num(s, "TimePosition") < .4, events);
    s.Call("Stop");
    check(!flag(s, "IsPlaying") && num(s, "TimePosition") == 0);
    co_await task::wait();
    P(flag(s, "IsPlaying"), num(s, "TimePosition"), events.substr(events.rfind(',') + 1));
"#
    );
    assert_eq!(
        play(src, 4.5),
        [
            "true true rbxassetid://12345",
            "true",
            "false true false",
            "true",
            "false 0 Played,Paused,Resumed,Ended",
            "true true Played,Paused,Resumed,Ended,Played,DidLoop",
            "false 0 Stopped",
        ]
    );
}

#[test]
fn play_restarts_a_playing_sound() {
    let src = cpp!(
        r#"
    auto s = make("Sound");
    s["TimeLength"] = 1;
    s.Call("Play");
    co_await task::wait(.6);
    s.Call("Play");
    P(flag(s, "IsPlaying"), num(s, "TimePosition") < .1);
    co_await task::wait(.6);
    P(flag(s, "IsPlaying"));
"#
    );
    assert_eq!(play(src, 2.), ["true true", "true"]);
}

#[test]
fn playing_property_and_sound_service_drive_a_sound() {
    let src = cpp!(
        r#"
    auto s = make("Sound");
    s["TimeLength"] = 5;
    static int played = 0;
    s.Connect("Played", [] { ++played; });
    s["Playing"] = true;
    co_await task::wait(.4);
    P(flag(s, "IsPlaying"), played);
    s["Playing"] = false;
    co_await task::wait(.2);
    P(flag(s, "IsPaused"));
    auto seek = make("Sound");
    seek["TimeLength"] = 10;
    service("SoundService").Call("PlayLocalSound", {seek});
    seek["TimePosition"] = 4;
    co_await task::wait(.3);
    P(flag(seek, "IsPlaying"), num(seek, "TimePosition") > 4.2);
"#
    );
    assert_eq!(play(src, 1.5), ["true 1", "true", "true true"]);
}

#[test]
fn animator_loads_tracks_that_play_loop_and_end() {
    let src = cpp!(
        r#"
    auto m = make("Model"), h = make("Humanoid", m), a = make("Animation", m);
    a["Length"] = .5;
    auto tr = h.Call("LoadAnimation", {a}).As<I>(), an = h.FindFirstChildOfClass("Animator");
    P(bool(an), str(an, "ClassName"), num(tr, "Length"), flag(tr, "IsPlaying"));
    static S ev;
    an.Connect("AnimationPlayed", [] { ev += "played"; });
    tr.Connect("Stopped", [] { ev += ",stopped"; });
    tr.Connect("Ended", [] { ev += ",ended"; });
    tr.Call("Play", {0});
    P(flag(tr, "IsPlaying"), an.Call("GetPlayingAnimationTracks").items.size(),
      num(tr, "WeightCurrent"));
    co_await task::wait(.3);
    P(flag(tr, "IsPlaying"), num(tr, "TimePosition") > .2);
    co_await task::wait(.4);
    P(flag(tr, "IsPlaying"), ev);
    a["Looped"] = true;
    static int loops = 0;
    auto t = an.Call("LoadAnimation", {a}).As<I>();
    t.Connect("DidLoop", [] { ++loops; });
    t.Call("Play", {0});
    co_await task::wait(1.3);
    P(loops >= 2, flag(t, "IsPlaying"));
    t.Call("AdjustSpeed", {2});
    t.Call("Stop", {0});
    P(flag(t, "IsPlaying"), num(t, "Speed"), int(AnimationPriority::Action));
    auto fade = an.Call("LoadAnimation", {a}).As<I>();
    fade.Call("Play", {.2});
    co_await task::wait(.1);
    P(num(fade, "WeightCurrent") > 0 && num(fade, "WeightCurrent") < 1);
    co_await task::wait(.3);
    P(num(fade, "WeightCurrent"));
    P(test(an, "LoadAnimation", {m}));
"#
    );
    assert_eq!(
        play(src, 3.5),
        [
            "true Animator 0.5 false",
            "true 1 1",
            "true true",
            "false played,stopped,ended",
            "true true",
            "false 2 2",
            "true",
            "1",
            "false",
        ]
    );
}

#[test]
fn particle_emitter_counts_emitted_and_rated_particles() {
    let src = cpp!(
        r#"
    auto e = make("ParticleEmitter", make("Part"));
    e["Enabled"] = false;
    e["Lifetime"] = .4;
    e.Call("Emit", {5});
    auto count = [e] { return e.Call("GetParticleCount").num; };
    P(count());
    co_await task::wait(.2);
    P(count());
    co_await task::wait(.4);
    P(count());
    e["Enabled"] = true;
    e["Rate"] = 20;
    e["Lifetime"] = 5;
    co_await task::wait(1);
    P(count() >= 15);
    e.Call("Clear");
    P(count());
"#
    );
    assert_eq!(play(src, 2.5), ["5", "5", "0", "true", "0"]);
}

#[test]
fn effect_and_decal_classes_hold_roblox_properties_and_references() {
    let src = cpp!(
        r#"
    auto p = make("Part"), a = make("Attachment", p), a2 = make("Attachment", p);
    a2["Name"] = "Second";
    auto f = make("Fire", p), sm = make("Smoke", a), sp = make("Sparkles", p);
    f["Heat"] = 12;
    sm["Opacity"] = .25;
    P(num(f, "Heat"), num(sm, "Opacity"), flag(sp, "Enabled"), num(f, "Size"));
    auto d = make("Decal", p);
    d["Texture"] = "rbxassetid://9";
    d["Face"] = int(NormalId::Top);
    P(str(d, "Texture"), num(d, "Face"), num(d, "ZIndex"));
    auto t = make("Texture", p);
    t["StudsPerTileU"] = 4;
    P(num(t, "StudsPerTileU"), num(t, "StudsPerTileV"));
    auto b = make("Beam", p);
    b["Attachment0"] = a;
    b["Attachment1"] = a2;
    P(ref(b, "Attachment0") == a, ref(b, "Attachment1") == a2, num(b, "Width0"),
      num(b, "Segments"));
    P(test(b, "set", {"Attachment0", p}));
    P(test(f, "set", {"Source", "x"}));
    auto tr = make("Trail", p);
    tr["Attachment0"] = a;
    P(ref(tr, "Attachment0") == a, !ref(tr, "Attachment1"), num(tr, "Lifetime"));
    auto g = make("SoundGroup", service("SoundService"));
    g["Volume"] = .3;
    auto s = make("Sound", g);
    s["SoundGroup"] = g;
    P(ref(s, "SoundGroup") == g, num(g, "Volume"), num(s, "Volume"));
    auto cfg = make("Configuration");
    make("IntValue", cfg)["Name"] = "Lives";
    ref(cfg, "Lives")["Value"] = 3;
    P(str(cfg, "ClassName"), num(child(cfg, "Lives"), "Value"));
    P(test(ws(), "new", {"Fire", ws()}));
    P(test(ws(), "new", {"Sound", nullptr}));
"#
    );
    assert_eq!(
        play(src, 0.1),
        [
            "12 0.25 true 5",
            "rbxassetid://9 1 1",
            "4 2",
            "true true 1 10",
            "false",
            "false",
            "true true 2",
            "true 0.3 0.5",
            "Configuration 3",
            "false",
            "true",
        ]
    );
}

#[test]
fn http_service_json_guid_and_url_encoding() {
    let src = cpp!(
        r#"
    auto http = service("HttpService");
    auto json =
        http.Call("JSONEncode",
                  {Value::Dictionary(
                      {{"name", "Purna"}, {"tags", Args{"a", "b"}}, {"n", 2.5}, {"ok", true}})})
            .str;
    P(json);
    auto back = http.Call("JSONDecode", {json}).As<I>();
    P(str(back, "name"), back.Get<Value>("tags").items.at(1).str, num(back, "n"), flag(back, "ok"));
    P(http.Call("GenerateGUID", {false}).str.size(), http.Call("GenerateGUID").str[0]);
    P(http.Call("UrlEncode", {"a b&c/é"}).str);
    P(test(http, "GetAsync", {"http://x"}));
    P(test(http, "JSONDecode", {"{bad"}));
    P(http.Call("JSONEncode", {Value(Args{})}).str,
      http.Call("JSONEncode", {Value(Args{1, 2, Value::Dictionary({{"x", 1}})})}).str);
    P(http.Call("JSONDecode", {"\"\\u0041\\n\""}).str == "A\n",
      http.Call("JSONDecode", {" [1, 2.5e1, null, true] "}).items.at(1).num);
    P(flag(http, "HttpEnabled"));
"#
    );
    assert_eq!(
        play(src, 0.1),
        [
            r#"{"n":2.5,"name":"Purna","ok":true,"tags":["a","b"]}"#,
            "Purna b 2.5 true",
            "36 {",
            "a%20b%26c%2F%C3%A9",
            "false",
            "false",
            "[] [1,2,{\"x\":1}]",
            "true 25",
            "false",
        ]
    );
}

#[test]
fn new_classes_work_from_cpp_scripts() {
    if cpp::find_sdk().is_none() {
        assert!(std::env::var_os("PURNA_REQUIRE_WASI").is_none());
        eprintln!("SKIPPED C++ class test: wasi-sdk not found");
        return;
    }
    let src = r#"#include <Purna.hpp>
void Start() {
    Instance s = Instance::New("Sound", purna::workspace());
    s["TimeLength"] = 1;
    s.Call("Play");
    bool playing = s["IsPlaying"];
    std::cout << playing << std::endl;
    s.Call("Stop");
    playing = s["IsPlaying"];
    std::cout << playing << std::endl;

    Instance part = Instance::New("Part", purna::workspace());
    Instance emitter = Instance::New("ParticleEmitter", part);
    emitter["Enabled"] = false;
    emitter.Call("Emit", {7});
    int count = static_cast<int>(emitter.Call("GetParticleCount").num);
    std::cout << count << std::endl;
}"#;
    assert_eq!(play(src, 0.2), ["1", "0", "7"]);
    assert_eq!(
        play(
            r#"#include <Purna.hpp>
void Start(){
    auto w=purna::workspace();
    w.Set("PhysicsHz",120);
    std::cout<<w.Get<float>("PhysicsHz")<<std::endl;
}"#,
            0.2
        ),
        ["120"]
    );
}

#[test]
fn class_rules_and_persistence() {
    use purna_core::ClassName as K;
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let part = d.create(K::Part, ws).unwrap();
    assert!(
        d.create(K::Fire, ws).is_err(),
        "Fire needs a part or attachment"
    );
    let fire = d.create(K::Fire, part).unwrap();
    let sound = d.create(K::Sound, part).unwrap();
    let emitter = d.create(K::ParticleEmitter, part).unwrap();
    let cfg = d.create(K::Configuration, ws).unwrap();
    d.create(K::IntValue, cfg).unwrap();
    d.set_property(fire, "Heat", Value::Number(3.)).unwrap();
    d.set_property(sound, "Volume", Value::Number(0.9)).unwrap();
    d.set_property(emitter, "Rate", Value::Number(40.)).unwrap();
    let back = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let kids = back.children(back.service(C::Workspace)).to_vec();
    let find = |class: K| {
        let mut stack = kids.clone();
        while let Some(i) = stack.pop() {
            stack.extend(back.children(i));
            if back.class(i) == Some(class) {
                return i;
            }
        }
        panic!("{class:?} lost in save/load");
    };
    assert_eq!(
        back.property(find(K::Fire), "Heat"),
        Some(&Value::Number(3.))
    );
    assert_eq!(
        back.property(find(K::Sound), "Volume"),
        Some(&Value::Number(0.9))
    );
    assert_eq!(
        back.property(find(K::ParticleEmitter), "Rate"),
        Some(&Value::Number(40.))
    );
    assert_eq!(back.children(find(K::Configuration)).len(), 1);
    for name in [
        "Sound",
        "SoundGroup",
        "Animation",
        "Animator",
        "ParticleEmitter",
        "Fire",
        "Smoke",
        "Sparkles",
        "Beam",
        "Trail",
        "Decal",
        "Texture",
        "Configuration",
    ] {
        assert_ne!(
            purna_core::schema::support(name),
            purna_core::schema::Support::Placeholder,
            "{name}"
        );
        assert!(K::INSERTABLE.iter().any(|c| c.name() == name), "{name}");
    }
}

#[test]
fn cpp_scripts_control_fog_and_atmosphere() {
    if cpp::find_sdk().is_none() {
        assert!(std::env::var_os("PURNA_REQUIRE_WASI").is_none());
        eprintln!("SKIPPED C++ fog test: wasi-sdk not found");
        return;
    }
    let src = r#"#include <Purna.hpp>
void Start() {
    Instance lighting = purna::game().FindFirstChild("Lighting");
    lighting["FogColor"] = Color3(1, 0, 0);
    lighting["FogStart"] = 5;
    lighting["FogEnd"] = 80;
    Instance air = Instance::New("Atmosphere", lighting);
    air["Density"] = 0.5;
    float end = lighting["FogEnd"];
    float density = air["Density"];
    std::cout << end << " " << density << std::endl;
}"#;
    assert_eq!(play(src, 0.1), ["80 0.5"]);
}

#[test]
fn effects_surface_light_and_animation_controller_are_scriptable() {
    let src = cpp!(
        r#"
    auto lighting = service("Lighting");
    auto bloom = make("BloomEffect", lighting), grade = make("ColorCorrectionEffect", lighting);
    auto blur = make("BlurEffect", lighting), rays = make("SunRaysEffect", lighting);
    bloom["Threshold"] = 1.5;
    grade["Saturation"] = -1;
    blur["Size"] = 8;
    rays["Spread"] = .5;
    P(num(bloom, "Threshold"), num(grade, "Saturation"), num(blur, "Size"), num(rays, "Spread"));
    auto lamp = make("SurfaceLight", make("Part"));
    lamp["Face"] = 1;
    lamp["Range"] = 24;
    P(num(lamp, "Face"), num(lamp, "Range"), flag(lamp, "Enabled"));
    auto rig = make("Model");
    auto control = make("AnimationController", rig), anim = make("Animation", rig);
    anim["Length"] = .5;
    auto track = control.Call("LoadAnimation", {anim}).As<I>();
    track.Call("Play");
    P(bool(control.FindFirstChildOfClass("Animator")), flag(track, "IsPlaying"));
"#
    );
    assert_eq!(play(src, 0.2), ["1.5 -1 8 0.5", "1 24 true", "true true"]);
}

#[test]
fn gui_classes_are_scriptable_and_report_absolute_geometry() {
    use purna_core::ClassName as K;
    for name in [
        "TextBox",
        "ImageButton",
        "ScrollingFrame",
        "UIListLayout",
        "UIGridLayout",
        "UICorner",
        "UIStroke",
        "UIPadding",
        "UIScale",
        "UIAspectRatioConstraint",
    ] {
        assert_ne!(
            purna_core::schema::support(name),
            purna_core::schema::Support::Placeholder,
            "{name}"
        );
        assert!(K::INSERTABLE.iter().any(|c| c.name() == name), "{name}");
    }
    let src = cpp!(
        r#"
    auto screen = make("ScreenGui", service("StarterGui"));
    auto box = make("TextBox", screen), image = make("ImageButton", screen);
    auto scroll = make("ScrollingFrame", screen);
    box["Size"] = UDim2::fromOffset(100, 40);
    box["Position"] = UDim2(.5f, 0, 0, 10);
    box["AnchorPoint"] = Vector2(.5f, 0);
    UDim2 size = box["Size"];
    Vector3 at = box["AbsolutePosition"], extent = box["AbsoluteSize"];
    P(size.X.Offset, size.Y.Offset, at.x, at.y, extent.x, extent.y);
    scroll["CanvasSize"] = UDim2::fromScale(0, 4);
    image["Image"] = "icons/play.png";
    P(num(scroll, "ScrollBarThickness"), str(image, "Image"));
    auto corner = make("UICorner", box);
    corner["CornerRadius"] = UDim(.5f, 2);
    UDim radius = corner["CornerRadius"];
    auto stroke = make("UIStroke", box), scale = make("UIScale", box);
    auto aspect = make("UIAspectRatioConstraint", box), pad = make("UIPadding", scroll);
    auto list = make("UIListLayout", scroll), grid = make("UIGridLayout", screen);
    stroke["Thickness"] = 3;
    scale["Scale"] = 2;
    aspect["AspectRatio"] = 4;
    pad["PaddingLeft"] = UDim(0, 7);
    list["Padding"] = UDim(0, 5);
    grid["CellSize"] = UDim2::fromOffset(20, 20);
    P(radius.Scale, radius.Offset, num(stroke, "Thickness"), num(scale, "Scale"), num(aspect, "AspectRatio"));
    box.Connect("Focused", [] { std::cout << "focused" << std::endl; });
    box.Connect("FocusLost", [] { std::cout << "lost" << std::endl; });
    box.Call("CaptureFocus");
    P(box.Call("IsFocused").As<bool>());
    box.Call("ReleaseFocus");
    P(box.Call("IsFocused").As<bool>());
"#
    );
    let output = play(src, 0.2);
    assert_eq!(
        output[..4],
        [
            "100 40 590 10 100 40",
            "12 icons/play.png",
            "0.5 2 3 2 4",
            "true"
        ]
    );
    for line in ["focused", "lost", "false"] {
        assert!(output.iter().any(|l| l == line), "{line}: {output:?}");
    }
}

#[test]
fn host_gui_signals_reach_cpp_listeners() {
    use purna_core::ClassName as K;
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let screen = d.create(K::ScreenGui, d.service(K::StarterGui)).unwrap();
    let button = d.create(K::TextButton, screen).unwrap();
    let src = cpp!(
        r#"
    auto button = service("StarterGui").FindFirstChild("ScreenGui").FindFirstChild("TextButton");
    button.Connect("MouseButton1Click", [] { std::cout << "clicked" << std::endl; });
"#
    );
    let mut out = vm.run(&mut d, None, src);
    out.extend(vm.gui(&mut d, button, "MouseButton1Click", None));
    assert!(out.contains(&Message::Print("clicked".into())), "{out:?}");
}

#[test]
fn gradient_and_world_guis_are_scriptable() {
    use purna_core::ClassName as K;
    for name in ["UIGradient", "BillboardGui", "SurfaceGui"] {
        assert_ne!(
            purna_core::schema::support(name),
            purna_core::schema::Support::Placeholder,
            "{name}"
        );
        assert!(K::INSERTABLE.iter().any(|c| c.name() == name), "{name}");
    }
    let src = cpp!(
        r#"
    auto part = make("Part");
    auto board = make("BillboardGui", part), surface = make("SurfaceGui", part);
    auto label = make("TextLabel", board);
    auto gradient = make("UIGradient", label);
    gradient["Color0"] = Color3(1, 0, 0);
    gradient["Rotation"] = 90;
    board["StudsOffset"] = V(0, 3, 0);
    board["AlwaysOnTop"] = true;
    surface["Face"] = 1;
    surface["PixelsPerStud"] = 25;
    board["Adornee"] = part;
    P(num(gradient, "Rotation"), vec(board, "StudsOffset").y, flag(board, "AlwaysOnTop"));
    P(num(surface, "Face"), num(surface, "PixelsPerStud"), ref(board, "Adornee") == part);
"#
    );
    assert_eq!(play(src, 0.1), ["90 3 true", "1 25 true"]);
}

#[test]
fn sky_appearance_team_and_sound_service_are_scriptable() {
    use purna_core::ClassName as K;
    for name in [
        "Sky",
        "Clouds",
        "DepthOfFieldEffect",
        "HumanoidDescription",
        "SurfaceAppearance",
        "Team",
    ] {
        assert_ne!(
            purna_core::schema::support(name),
            purna_core::schema::Support::Placeholder,
            "{name}"
        );
        assert!(K::INSERTABLE.iter().any(|c| c.name() == name), "{name}");
    }
    let src = cpp!(
        r#"
    auto lighting = service("Lighting");
    auto sky = make("Sky", lighting), clouds = make("Clouds", lighting);
    auto dof = make("DepthOfFieldEffect", lighting);
    sky["StarCount"] = 100;
    clouds["Cover"] = .25;
    dof["FocusDistance"] = 40;
    P(num(sky, "StarCount"), num(clouds, "Cover"), num(dof, "FocusDistance"));
    auto surface = make("SurfaceAppearance", make("Part"));
    surface["ColorMap"] = "textures/brick.png";
    P(str(surface, "ColorMap"));
    auto teams = service("Teams");
    auto red = make("Team", teams);
    red["TeamColor"] = Color3(1, 0, 0);
    P(teams.Call("GetTeams").items.size(), red.Call("GetPlayers").items.size());
    auto sound = service("SoundService");
    sound["RolloffScale"] = 2;
    sound.Call("SetListener", {1, V(1, 2, 3)});
    P(num(sound, "RolloffScale"), sound.Call("GetListener").items.size());
    auto rig = make("Model");
    auto head = make("Part", rig);
    head["Name"] = "Head";
    head["Size"] = V(1, 1, 1);
    auto human = make("Humanoid", rig), look = make("HumanoidDescription", rig);
    look["HeadScale"] = 2;
    look["HeadColor"] = Color3(0, 1, 0);
    human.Call("ApplyDescription", {look});
    human.Call("ApplyDescription", {look});
    P(vec(head, "Size").x, head.Get<Color3>("Color").g);
    P(bool(human.Call("GetAppliedDescription").As<I>()));
"#
    );
    assert_eq!(
        play(src, 0.1),
        [
            "100 0.25 40",
            "textures/brick.png",
            "1 0",
            "2 2",
            "2 1",
            "true"
        ]
    );
}

#[test]
fn terrain_is_filled_and_read_from_cpp() {
    use purna_core::ClassName as K;
    assert_ne!(
        purna_core::schema::support("Terrain"),
        purna_core::schema::Support::Placeholder
    );
    assert!(K::INSERTABLE.contains(&K::Terrain));
    let src = cpp!(
        r#"
    auto terrain = w("Terrain");
    terrain.Call("FillBlock", {CFrame(4, 2, 2), V(8, 4, 4), "Grass"});
    P(terrain.Call("CountCells").As<int>(), terrain.Call("ReadVoxel", {V(1, 1, 1)}).As<S>());
    terrain.Call("FillBall", {V(2, 2, 2), 1, "Air"});
    P(terrain.Call("CountCells").As<int>(), terrain.Call("ReadVoxel", {V(1, 1, 1)}).As<S>());
    terrain.Call("FillCylinder", {CFrame(2, 2, 2), 4, 1, "Sand"});
    P(terrain.Call("CountCells").As<int>());
    terrain.Call("Clear");
    P(terrain.Call("CountCells").As<int>());
"#
    );
    assert_eq!(play(src, 0.1), ["2 Grass", "1 Air", "2", "0"]);
}

#[test]
fn animation_tracks_pose_an_imported_rig() {
    use purna_core::asset::{
        Channel, Clip, Influence, Interpolation, Joint, MeshAsset, Path, Rig, RigNode,
    };
    use purna_core::ClassName as K;
    let identity = [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ];
    let mut d = DataModel::new();
    let part = d.create(K::MeshPart, d.service(K::Workspace)).unwrap();
    d.set_geometry(part, vec![[0.; 3], [0.5, 0., 0.], [0., 0.5, 0.]].into())
        .unwrap();
    let corner = |p: [f32; 3]| Influence {
        position: p,
        joints: [0; 4],
        weights: [1., 0., 0., 0.],
    };
    let rig = Rig {
        morphs: vec![],
        nodes: vec![RigNode {
            name: String::new(),
            parent: None,
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: [1.; 3],
        }],
        joints: vec![Joint {
            node: 0,
            inverse_bind: identity,
        }],
        clips: vec![Clip {
            name: "Wave".into(),
            duration: 2.,
            channels: vec![Channel {
                node: 0,
                path: Path::Translation,
                interpolation: Interpolation::Linear,
                times: vec![0., 2.],
                values: vec![[0.; 4], [1., 0., 0., 0.]],
            }],
        }],
        corners: vec![
            corner([0.; 3]),
            corner([0.5, 0., 0.]),
            corner([0., 0.5, 0.]),
        ],
        normalize: identity,
    };
    d.set_asset(
        part,
        MeshAsset {
            rig: Some(rig),
            ..Default::default()
        },
    )
    .unwrap();
    let src = cpp!(
        r#"
    auto mesh = w("MeshPart");
    auto control = make("AnimationController", mesh), anim = make("Animation", mesh);
    anim["AnimationId"] = "Wave";
    auto track = control.Call("LoadAnimation", {anim}).As<I>();
    P(num(track, "Length"));
    track.Call("Play");
"#
    );
    let mut vm = Runtime::new().unwrap();
    let mut out = vm.run(&mut d, None, src);
    for _ in 0..10 {
        out.extend(vm.tick(&mut d, 0.05));
    }
    assert_eq!(out, [Message::Print("2".into())]);
    assert_eq!(
        d.property(part, "AnimationClip"),
        Some(&Value::Text("Wave".into()))
    );
    assert!(matches!(
        d.property(part, "AnimationTime"),
        Some(Value::Number(t)) if *t > 0.3
    ));
    // A second, half-weight track turns on layered blending; SetIK writes the goal list.
    let layered = cpp!(
        r#"
    auto mesh = w("MeshPart");
    auto control = mesh.FindFirstChild("AnimationController");
    auto anim = mesh.FindFirstChild("Animation");
    auto track = control.Call("LoadAnimation", {anim}).As<I>();
    track.Call("Play", {0.0});
    track.Call("AdjustWeight", {0.5, 0.0});
    purna::SetIK(mesh, {{"Foot", Vector3(1, 2, 3), 0.5f}});
"#
    );
    let mut out = vm.run(&mut d, None, layered);
    out.extend(vm.tick(&mut d, 0.05));
    assert!(out.is_empty(), "{out:?}");
    let Some(Value::Text(layers)) = d.property(part, "AnimationLayers") else {
        panic!("no layers")
    };
    assert_eq!(
        purna_core::anim::parse_layers(layers).len(),
        2,
        "{layers:?}"
    );
    let Some(Value::Text(ik)) = d.property(part, "AnimationIK") else {
        panic!("no goals")
    };
    let goals = purna_core::anim::parse_ik(ik);
    assert_eq!(goals[0].target, [1., 2., 3.]);
}

#[test]
fn cpp_controls_responsive_hud_limits() {
    let src = cpp!(
        r#"
 auto root=make("ScreenGui",service("StarterGui"));
 auto label=make("TextLabel",root);
 label["Size"]=UDim2::fromOffset(600,10);
 auto size=make("UISizeConstraint",label);
 size["MinSize"]=Vector2(80,30);
 size["MaxSize"]=Vector2(320,100);
 auto font=make("UITextSizeConstraint",label);
 label["TextScaled"]=true;
 font["MinTextSize"]=12;
 font["MaxTextSize"]=24;
 Vector3 extent=label["AbsoluteSize"];
 P(extent.x,extent.y,num(font,"MinTextSize"),num(font,"MaxTextSize"));
 size["MaxSize"]=Vector2(160,90);
 Vector3 reduced=label["AbsoluteSize"];
 P(reduced.x,reduced.y);
 "#
    );
    assert_eq!(play(src, 0.2), ["320 30 12 24", "160 30"]);
}

#[test]
fn cpp_body_movers_roundtrip() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let src = cpp!(
        r#"
 auto p=make("Part");
 auto force=make("BodyForce",p),vel=make("BodyVelocity",p);
 auto spin=make("BodyAngularVelocity",p),target=make("BodyPosition",p);
 force["Force"]=V(4,5,6);
 vel["Velocity"]=V(7,8,9);
 spin["AngularVelocity"]=V(1,2,3);
 target["Position"]=V(10,11,12);
 P(vec(force,"Force").y,vec(vel,"Velocity").z,vec(spin,"AngularVelocity").x,vec(target,"Position").x);
 "#
    );
    assert_eq!(
        vm.run(&mut d, None, src),
        [Message::Print("5 9 1 10".into())]
    );
    let saved = d.to_purna().unwrap();
    assert_eq!(
        DataModel::from_purna(&saved).unwrap().to_purna().unwrap(),
        saved
    );
}

#[test]
fn bursts_keep_their_origin_until_their_lifetime_expires() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let src = cpp!(
        r#"
 auto p=make("Part");
 p["Position"]=V(0,5,0);
 auto e=make("ParticleEmitter",p);
 e["Enabled"]=false;
 e["Lifetime"]=0.5;
 e.Call("Emit",{3});
 p["Position"]=V(20,5,0);
 "#
    );
    assert!(vm.run(&mut d, None, src).is_empty());
    let mut batches = vec![];
    vm.particle_batches(&d, true, &mut batches);
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].count, 3);
    assert_eq!(batches[0].origin, [0., 5., 0.]);
    for _ in 0..12 {
        assert!(vm.tick(&mut d, 0.05).is_empty());
    }
    batches.clear();
    vm.particle_batches(&d, true, &mut batches);
    assert!(batches.is_empty());
}

#[test]
fn reverse_animation_starts_at_end_and_stops_at_zero() {
    let src = cpp!(
        r#"
 auto p=make("MeshPart");
 p["AnimationLooped"]=false;
 p["AnimationSpeed"]=-2;
 auto control=make("AnimationController",p);
 auto anim=make("Animation",p);
 anim["Length"]=0.5;
 auto track=control.Call("LoadAnimation",{anim}).As<I>();
 track.Call("Play",{0,1,-1});
 P(num(track,"TimePosition"),num(p,"AnimationSpeed"),flag(p,"AnimationLooped"));
 co_await task::wait(.15);
 P(num(track,"TimePosition")>0 && num(track,"TimePosition")<.5);
 co_await task::wait(.5);
 P(flag(track,"IsPlaying"),num(track,"TimePosition"));
 "#
    );
    assert_eq!(play(src, 1.), ["0.5 -2 false", "true", "false 0"]);
}

#[test]
fn preview_respects_attachment_offset_and_does_not_change_project() {
    let mut d = DataModel::new();
    let part = d.create(C::Part, d.service(C::Workspace)).unwrap();
    d.set_property(part, "Position", Value::Vector3([4., 1., 0.]))
        .unwrap();
    let socket = d.create(C::Attachment, part).unwrap();
    d.set_property(socket, "Position", Value::Vector3([0., 2., 0.]))
        .unwrap();
    let emitter = d.create(C::ParticleEmitter, socket).unwrap();
    let before = d.to_purna().unwrap();
    let preview = ParticleBatch::preview(&d, emitter, 2.);
    assert_eq!(preview.len(), 20);
    assert_eq!(preview[0].origin, [4., 3., 0.]);
    assert_eq!(before, d.to_purna().unwrap());
    d.set_property(emitter, "Enabled", Value::Bool(false))
        .unwrap();
    assert!(ParticleBatch::preview(&d, emitter, 2.).is_empty());
}

#[test]
fn shields_damage_body_colors_and_highlights_are_scriptable() {
    let src = cpp!(
        r#"
 auto model=make("Model");
 auto h=make("Humanoid",model);
 auto head=make("Part",model);
 head["Name"]="Head";
 auto colors=make("BodyColors",model);
 colors["HeadColor3"]=Color3(1,0,0);
 auto field=make("ForceField",model);
 field["Visible"]=false;
 h.Call("TakeDamage",{20});
 P(num(h,"Health"));
 field.Call("Destroy");
 h.Call("TakeDamage",{20});
 auto mark=make("Highlight",head);
 mark["FillTransparency"]=0.4;
 P(num(h,"Health"),flag(mark,"Enabled"));
 co_await task::wait(.1);
 Color3 c=head["Color"];
 P(c.r,c.g,c.b);
 "#
    );
    assert_eq!(play(src, 0.3), ["100", "80 true", "1 0 0"]);
}

#[test]
fn blast_hits_once_and_thrusters_persist() {
    let src = cpp!(
        r#"
 auto part=make("Part");
 part["Position"]=V(100,10,1);
 auto thrust=make("BodyThrust",part);
 thrust["Location"]=V(2,0,0);
 thrust["Force"]=V(0,10,0);
 auto gyro=make("BodyGyro",part);
 gyro["P"]=400;
 P(vec(thrust,"Location").x,num(gyro,"P"));
 auto blast=make("Explosion");
 blast["Position"]=V(100,10,0);
 blast["BlastRadius"]=4;
 static int hits=0;
 blast.Connect("Hit",[](Instance){++hits;});
 co_await task::wait(.2);
 P(hits);
 "#
    );
    assert_eq!(play(src, 0.4), ["2 400", "1"]);
}

#[test]
fn mirror_properties_are_saved_from_cpp() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto p=make("Part");
 p["Name"]="Mirror";
 p["Reflectance"]=0.75;
 p["ReflectionRoughness"]=0.25;
 service("Lighting")["EnvironmentSpecularScale"]=0.5;
 service("Lighting")["ReflectionSamples"]=5;
 P(num(p,"Reflectance"),num(p,"ReflectionRoughness"));
 "#
    );
    assert_eq!(
        vm.run(&mut d, None, src),
        [Message::Print("0.75 0.25".into())]
    );
    let saved = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let id = saved.child(saved.service(C::Workspace), "Mirror").unwrap();
    assert_eq!(
        saved.property(id, "Reflectance"),
        Some(&Value::Number(0.75))
    );
    assert_eq!(
        saved.property(id, "ReflectionRoughness"),
        Some(&Value::Number(0.25))
    );
    assert_eq!(
        saved.property(saved.service(C::Lighting), "ReflectionSamples"),
        Some(&Value::Number(5.))
    );
    assert_eq!(
        saved.property(saved.service(C::Lighting), "EnvironmentSpecularScale"),
        Some(&Value::Number(0.5))
    );
}

#[test]
fn part_markers_persist_from_cpp() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto p=make("Part");
 p["Name"]="Targets";
 int count=0;
 const char* names[]={"SelectionBox","SelectionSphere","SurfaceSelection","BoxHandleAdornment","SphereHandleAdornment","CylinderHandleAdornment","ConeHandleAdornment","LineHandleAdornment","PyramidHandleAdornment","ParabolaAdornment","ImageHandleAdornment"};
 for(auto name:names){
 auto marker=make(name,p);
 marker["Thickness"]=4;
 if(flag(marker,"Visible") && num(marker,"Thickness")==4)++count;
 }
 P(count);
 "#
    );
    assert_eq!(vm.run(&mut d, None, src), [Message::Print("11".into())]);
    let saved = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let part = saved.child(saved.service(C::Workspace), "Targets").unwrap();
    assert_eq!(saved.children(part).len(), 11);
    for &child in saved.children(part) {
        assert_eq!(saved.property(child, "Thickness"), Some(&Value::Number(4.)));
    }
}

#[test]
fn body_controls_survive_cpp_round_trip() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto p=make("Part");
 p["Name"]="Float";
 p["GravityScale"]=0;
 p["LinearDamping"]=2;
 p["AngularDamping"]=3;
 P(num(p,"GravityScale"),num(p,"LinearDamping"),num(p,"AngularDamping"));
 "#
    );
    assert_eq!(vm.run(&mut d, None, src), [Message::Print("0 2 3".into())]);
    let saved = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let part = saved.child(saved.service(C::Workspace), "Float").unwrap();
    assert_eq!(
        saved.property(part, "GravityScale"),
        Some(&Value::Number(0.))
    );
}

#[test]
fn sound_insert_chain_round_trip() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto s=make("Sound");
 s["Name"]="FX";
 const char* names[]={"ChorusSoundEffect","AudioChorus","CompressorSoundEffect","AudioCompressor","DistortionSoundEffect","AudioDistortion","EchoSoundEffect","AudioEcho","EqualizerSoundEffect","AudioEqualizer","FlangeSoundEffect","AudioFlanger","ReverbSoundEffect","AudioReverb","TremoloSoundEffect","AudioTremolo","AudioFader","AudioLimiter","AudioFilter"};
 int count=0;
 for(auto name:names){
 auto fx=make(name,s);
 fx["Priority"]=7;
 if(num(fx,"Priority")==7)++count;
 }
 P(count);
 "#
    );
    assert_eq!(vm.run(&mut d, None, src), [Message::Print("19".into())]);
    let saved = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let sound = saved.child(saved.service(C::Workspace), "FX").unwrap();
    assert_eq!(saved.children(sound).len(), 19);
    for &effect in saved.children(sound) {
        assert_eq!(saved.property(effect, "Priority"), Some(&Value::Number(7.)));
    }
}

#[test]
fn bounded_numbers_round_clamp_and_reload() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto lives=make("IntConstrainedValue");
 lives["MinValue"]=2;
 lives["MaxValue"]=6;
 lives["Value"]=4.7;
 P(num(lives,"Value"));
 lives["MaxValue"]=3;
 auto fuel=make("DoubleConstrainedValue");
 fuel["Name"]="Tank";
 fuel["MaxValue"]=-2.5;
 fuel["MinValue"]=-12;
 fuel["Value"]=-1;
 P(num(lives,"Value"),num(fuel,"Value"));
 "#
    );
    assert_eq!(
        vm.run(&mut d, None, src),
        [Message::Print("5".into()), Message::Print("3 -2.5".into())]
    );
    let saved = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let tank = saved.child(saved.service(C::Workspace), "Tank").unwrap();
    assert_eq!(saved.property(tank, "Value"), Some(&Value::Number(-2.5)));
    assert_eq!(saved.property(tank, "MinValue"), Some(&Value::Number(-12.)));
}

#[test]
fn cpp_mounts_legacy_and_axis_joints() {
    let src = cpp!(
        r#"
 auto a=make("Part"); a["Name"]="A";
 auto b=make("Part"); b["Name"]="B";
 auto x=make("Attachment",a),y=make("Attachment",b);
 int total=0;
 for(S n:{"Snap","Glue","ManualWeld","ManualGlue"}){
 auto j=make(n,a);j["Part0"]=a;j["Part1"]=b;
 if(flag(j,"Enabled"))++total;
 }
 for(S n:{"RigidConstraint","PlaneConstraint","CylindricalConstraint"}){
 auto j=make(n,a);j["Attachment0"]=x;j["Attachment1"]=y;
 if(flag(j,"Enabled"))++total;
 }
 P(total);
 "#
    );
    assert_eq!(play(src, 0.1), ["7"]);
}

#[test]
fn visual_mesh_switches_from_cpp() {
    let src = cpp!(
        r#"
 for(S n:{"BlockMesh","CylinderMesh","SpecialMesh"}){
 auto child=make(n,make("Part"));
 child["Enabled"]=false;
 P(flag(child,"Enabled"));
 }
 "#
    );
    assert_eq!(play(src, 0.1), ["false", "false", "false"]);
}

#[test]
fn cpp_curves_animate_after_save_and_emit_markers() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let src = cpp!(
        r#"
 auto part=make("Part");part["Name"]="Motion";
 auto seq=make("KeyframeSequence",part);
 auto curves=make("CurveAnimation",part);
 auto markers=make("MarkerCurve",curves);
 auto marker=make("KeyframeMarker",markers);
 marker["Time"]=0.25;marker["Value"]="step";
 auto pos=make("Vector3Curve",curves);
 auto fade=make("FloatCurve",curves);
 auto color=make("ValueCurve",curves);
 auto rot=make("RotationCurve",curves);
 auto euler=make("EulerRotationCurve",curves);
 euler["Enabled"]=false;
 for(int i=0;i<2;i++){
 auto key=make("Keyframe",seq);key["Time"]=i;
 auto size=make("Pose",key);size["Channel"]=2;size["Vector"]=V(1+i,1+i,1+i);
 auto point=make("Pose",pos);point["Time"]=i;point["Vector"]=V(10*i,0,0);
 auto alpha=make("NumberPose",fade);alpha["Time"]=i;alpha["Value"]=i;
 auto rgb=make("Pose",color);rgb["Time"]=i;rgb["Vector"]=V(0,i,0);
 auto angle=make("Pose",rot);angle["Time"]=i;angle["Vector"]=V(0,60*i,0);
 }
 "#
    );
    assert_eq!(vm.run(&mut d, None, src), []);
    let mut d = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let part = d.child(d.service(C::Workspace), "Motion").unwrap();
    let curves = d.child(part, "CurveAnimation").unwrap();
    let mut vm = Runtime::new().unwrap();
    assert!(vm.tick(&mut d, 0.5).is_empty());
    assert_eq!(
        d.property(part, "Position"),
        Some(&Value::Vector3([5., 0., 0.]))
    );
    assert_eq!(d.property(part, "Size"), Some(&Value::Vector3([1.5; 3])));
    assert_eq!(
        d.property(part, "Color"),
        Some(&Value::Color3([0., 0.5, 0.]))
    );
    assert_eq!(d.property(part, "Transparency"), Some(&Value::Number(0.5)));
    assert_eq!(
        d.property(curves, "LastMarker"),
        Some(&Value::Text("step".into()))
    );
    let Some(Value::Vector3(angles)) = d.property(part, "Rotation") else {
        panic!()
    };
    assert!((angles[1] - 30.).abs() < 0.01);
    d.set_property(curves, "Speed", Value::Number(-1.)).unwrap();
    assert!(vm.tick(&mut d, 0.5).is_empty());
    assert_eq!(d.property(curves, "MarkerCount"), Some(&Value::Number(2.)));
}

#[test]
fn cpp_vehicle_tuning_survives_reload() {
    let mut vm = Runtime::new().unwrap();
    let mut m = DataModel::new();
    let src = cpp!(
        r#"
 auto chassis=make("Part"); chassis["Name"]="Chassis";
 auto car=make("Vehicle",chassis);
 car["SuspensionStiffness"]=110;
 car["Rebound"]=2;
 car["TireGrip"]=7;
 P(num(car,"SuspensionStiffness"),num(car,"Rebound"),num(car,"TireGrip"));
 "#
    );
    assert_eq!(
        vm.run(&mut m, None, src),
        [Message::Print("110 2 7".into())]
    );
    let saved = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    let car = saved.resolve_path("Workspace.Chassis.Vehicle").unwrap();
    assert_eq!(saved.property(car, "TireGrip"), Some(&Value::Number(7.)));
}

#[test]
fn brush_only_recolors_existing_voxels_from_cpp() {
    let src = cpp!(
        r#"
 auto t=w("Terrain");
 t.Call("FillBall",{V(2,2,2),1,"Grass"});
 t.Call("FillBall",{V(2,2,2),12,"Rock",true});
 P(t.Call("CountCells").As<int>(),t.Call("ReadVoxel",{V(2,2,2)}).As<S>());
 "#
    );
    assert_eq!(play(src, 0.1), ["1 Rock"]);
}

#[test]
fn network_controls_and_grade_round_trip_from_cpp() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    let src = cpp!(
        r#"
 auto n=make("NetworkSettings");
 n["InboundNetworkMinDelayMs"]=75;
 auto effect=make("ColorGradingEffect",service("Lighting"));
 effect["Exposure"]=2;
 effect["TonemapperPreset"]=1;
 auto event=make("UnreliableRemoteEvent");
 event.Call("FireAllClients",{"test"});
 P(num(n,"InboundNetworkMinDelayMs"),num(effect,"Exposure"));
 "#
    );
    assert_eq!(vm.run(&mut d, None, src), [Message::Print("75 2".into())]);
    let m = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    let id = m
        .child(m.service(C::Lighting), "ColorGradingEffect")
        .unwrap();
    assert_eq!(m.property(id, "TonemapperPreset"), Some(&Value::Enum(1)));
}

#[test]
fn texture_fields_from_cpp() {
    let src = cpp!(
        r#"
    auto wall=make("Part");
    wall["TextureId"]="tiles.png";
    wall["TextureRepeatU"]=4;
    wall["TextureRepeatV"]=2;
    P(str(wall,"TextureId"),num(wall,"TextureRepeatU"),num(wall,"TextureRepeatV"));
    "#
    );
    assert_eq!(play(src, 0.), ["tiles.png 4 2"]);
}

#[test]
fn tune_water_from_cpp() {
    let src = cpp!(
        r#"
 auto lake=make("Water");
 lake["WaveSpeed"]=2;
 lake["FoamAmount"]=3;
 lake["RippleSpeed"]=15;
 P(num(lake,"WaveSpeed"),num(lake,"FoamAmount"),num(lake,"RippleSpeed"));
 "#
    );
    assert_eq!(play(src, 0.), ["2 3 15"]);
}

#[test]
fn water_spread_parameters_are_scriptable() {
    let src = cpp!(
        r#"
 auto lake=make("Water");
 lake["SpreadSpeed"]=3;
 lake["SpreadDistance"]=9;
 P(num(lake,"SpreadSpeed"),num(lake,"SpreadDistance"));
 "#
    );
    assert_eq!(play(src, 0.), ["3 9"]);
}

#[test]
fn cpp_water_optics_and_direction() {
    let src = cpp!(
        r#"
 auto w=make("Water");
 w["CurrentDirection"]=90; w["CurrentSpeed"]=3;
 w["WaveDirection"]=45; w["UnderwaterVisibility"]=14;
 P(num(w,"CurrentDirection"),num(w,"CurrentSpeed"),num(w,"WaveDirection"),num(w,"UnderwaterVisibility"));
 "#
    );
    assert_eq!(play(src, 0.), ["90 3 45 14"]);
}

#[test]
fn cpp_terrain_water_switch() {
    let src = cpp!(
        r#"
 auto w=make("Water");
 check(!flag(w,"TerrainFlow"));
 w["TerrainFlow"]=true;
 w["SpreadDistance"]=40;
 check(flag(w,"TerrainFlow"));
 P(num(w,"SpreadDistance"));
 "#
    );
    assert_eq!(play(src, 0.), ["40"]);
}

#[test]
fn cpp_indirect_light_controls() {
    let src = cpp!(
        r#"
 auto l=service("Lighting");
 l["IndirectSamples"]=5;l["IndirectRadius"]=48;l["IndirectIntensity"]=2;
 P(num(l,"IndirectSamples"),num(l,"IndirectRadius"),num(l,"IndirectIntensity"));
 "#
    );
    assert_eq!(play(src, 0.), ["5 48 2"]);
}

#[test]
fn cpp_mesh_cluster_control() {
    let src = cpp!(
        r#"
 auto l=service("Lighting");
 check(flag(l,"ClusterCulling"));
 l["ClusterCulling"]=false;
 check(!flag(l,"ClusterCulling"));
 P("ok");
 "#
    );
    assert_eq!(play(src, 0.), ["ok"]);
}

#[test]
fn cpp_part_break_impulse() {
    let src = cpp!(r#"auto p=make("Part"); p["BreakImpulse"]=25; P(num(p,"BreakImpulse"));"#);
    assert_eq!(play(src, 0.), ["25"]);
}

#[test]
fn cpp_texture_mapping_controls() {
    let src = cpp!(
        r#"auto p=make("Part");p["TextureRotation"]=90;p["TextureTileSize"]=4;p["TextureOffsetU"]=1;p["TextureOffsetV"]=2;
 P(num(p,"TextureRotation"),num(p,"TextureTileSize"),num(p,"TextureOffsetU"),num(p,"TextureOffsetV"));"#
    );
    assert_eq!(play(src, 0.), ["90 4 1 2"]);
}
