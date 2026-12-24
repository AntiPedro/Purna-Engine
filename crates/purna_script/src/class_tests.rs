//! Behaviour tests for the Roblox classes added with the C++ scripting milestone: Sound, SoundGroup,
//! Animation, Animator (+ AnimationTrack), ParticleEmitter, Fire, Smoke, Sparkles, Beam, Trail,
//! Decal, Texture, Configuration and HttpService. Every script runs in the real Luau VM.
use super::*;

const P: &str = "local function P(...) local t={} for _,v in ipairs({...}) do table.insert(t,tostring(v)) end print(table.concat(t,' ')) end\n";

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
    let src = format!(
        "{P}{}",
        r#"
local s=Instance.new('Sound',workspace)
s.TimeLength=1
s.SoundId='rbxassetid://12345'
local ev={}
for _,name in ipairs({'Played','Paused','Resumed','Stopped','Ended','DidLoop'}) do
 s[name]:Connect(function() table.insert(ev,name) end)
end
s:Play()
P(s.IsPlaying,s.Playing,s.SoundId)
task.wait(0.3)
P(s.TimePosition>0.25 and s.TimePosition<0.45)
s:Pause()
P(s.IsPlaying,s.IsPaused,s.Playing)
local frozen=s.TimePosition
task.wait(0.3)
P(s.TimePosition==frozen)
s:Resume()
task.wait(1.0)
P(s.IsPlaying,s.TimePosition,table.concat(ev,','))
s.Looped=true
s:Play()
task.wait(1.25)
P(s.IsPlaying,s.TimePosition>0.1 and s.TimePosition<0.4,table.concat(ev,','))
s:Stop()
P(s.IsPlaying,s.TimePosition,ev[#ev])
"#
    );
    assert_eq!(
        play(&src, 4.5),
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
fn playing_property_and_sound_service_drive_a_sound() {
    let src = format!(
        "{P}{}",
        r#"
local s=Instance.new('Sound',workspace)
s.TimeLength=5
local played=0
s.Played:Connect(function() played+=1 end)
s.Playing=true
task.wait(0.4)
P(s.IsPlaying,played)
s.Playing=false
task.wait(0.2)
P(s.IsPaused)
local seek=Instance.new('Sound',workspace)
seek.TimeLength=10
game:GetService('SoundService'):PlayLocalSound(seek)
seek.TimePosition=4
task.wait(0.3)
P(seek.IsPlaying,seek.TimePosition>4.2)
"#
    );
    assert_eq!(play(&src, 1.5), ["true 1", "true", "true true"]);
}

#[test]
fn animator_loads_tracks_that_play_loop_and_end() {
    let src = format!(
        "{P}{}",
        r#"
local m=Instance.new('Model',workspace)
local h=Instance.new('Humanoid',m)
local a=Instance.new('Animation',m)
a.Length=0.5
local tr=h:LoadAnimation(a)
local an=h:FindFirstChild('Animator')
P(an~=nil,an.ClassName,tr.Length,tr.IsPlaying)
local ev={}
an.AnimationPlayed:Connect(function() table.insert(ev,'played') end)
tr.Stopped:Connect(function() table.insert(ev,'stopped') end)
tr.Ended:Connect(function() table.insert(ev,'ended') end)
tr:Play(0)
P(tr.IsPlaying,#an:GetPlayingAnimationTracks(),tr.WeightCurrent)
task.wait(0.3)
P(tr.IsPlaying,tr.TimePosition>0.2)
task.wait(0.4)
P(tr.IsPlaying,table.concat(ev,','))
a.Looped=true
local loops=0
local t2=an:LoadAnimation(a)
t2.DidLoop:Connect(function() loops+=1 end)
t2:Play(0)
task.wait(1.3)
P(loops>=2,t2.IsPlaying)
t2:AdjustSpeed(2)
t2:Stop(0)
P(t2.IsPlaying,t2.Speed,Enum.AnimationPriority.Action)
local fade=an:LoadAnimation(a)
fade:Play(0.2)
task.wait(0.1)
P(fade.WeightCurrent>0 and fade.WeightCurrent<1)
task.wait(0.3)
P(fade.WeightCurrent)
print((pcall(function() an:LoadAnimation(m) end)))
"#
    );
    assert_eq!(
        play(&src, 3.5),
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
    let src = format!(
        "{P}{}",
        r#"
local part=Instance.new('Part',workspace)
local e=Instance.new('ParticleEmitter',part)
e.Enabled=false
e.Lifetime=0.4
e:Emit(5)
P(e:GetParticleCount())
task.wait(0.2)
P(e:GetParticleCount())
task.wait(0.4)
P(e:GetParticleCount())
e.Enabled=true
e.Rate=20
e.Lifetime=5
task.wait(1)
P(e:GetParticleCount()>=15)
e:Clear()
P(e:GetParticleCount())
"#
    );
    assert_eq!(play(&src, 2.5), ["5", "5", "0", "true", "0"]);
}

#[test]
fn effect_and_decal_classes_hold_roblox_properties_and_references() {
    let src = format!(
        "{P}{}",
        r#"
local part=Instance.new('Part',workspace)
local att=Instance.new('Attachment',part)
local att2=Instance.new('Attachment',part) att2.Name='Second'
local f=Instance.new('Fire',part) f.Heat=12
local sm=Instance.new('Smoke',att) sm.Opacity=0.25
local sp=Instance.new('Sparkles',part)
P(f.Heat,sm.Opacity,sp.Enabled,f.Size)
local d=Instance.new('Decal',part) d.Texture='rbxassetid://9' d.Face=Enum.NormalId.Top
P(d.Texture,d.Face,d.ZIndex)
local t=Instance.new('Texture',part) t.StudsPerTileU=4
P(t.StudsPerTileU,t.StudsPerTileV)
local b=Instance.new('Beam',part) b.Attachment0=att b.Attachment1=att2
P(b.Attachment0==att,b.Attachment1==att2,b.Width0,b.Segments)
print((pcall(function() b.Attachment0=part end)))
print((pcall(function() f.Source='x' end)))
local tr=Instance.new('Trail',part) tr.Attachment0=att
P(tr.Attachment0==att,tr.Attachment1==nil,tr.Lifetime)
local g=Instance.new('SoundGroup',game:GetService('SoundService')) g.Volume=0.3
local s=Instance.new('Sound',g) s.SoundGroup=g
P(s.SoundGroup==g,g.Volume,s.Volume)
local cfg=Instance.new('Configuration',workspace)
Instance.new('IntValue',cfg).Name='Lives'
cfg.Lives.Value=3
P(cfg.ClassName,cfg:FindFirstChild('Lives').Value)
print((pcall(Instance.new,'Fire',workspace)))
print((pcall(Instance.new,'Sound',nil)))
"#
    );
    assert_eq!(
        play(&src, 0.1),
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
    let src = format!(
        "{P}{}",
        r#"
local http=game:GetService('HttpService')
local json=http:JSONEncode({name='Purna',tags={'a','b'},n=2.5,ok=true})
print(json)
local back=http:JSONDecode(json)
P(back.name,back.tags[2],back.n,back.ok)
P(#http:GenerateGUID(false),string.sub(http:GenerateGUID(),1,1))
print(http:UrlEncode('a b&c/é'))
print((pcall(function() return http:GetAsync('http://x') end)))
print((pcall(function() return http:JSONDecode('{bad') end)))
P(http:JSONEncode({}),http:JSONEncode({1,2,{x=1}}))
P(http:JSONDecode('"\\u0041\\n"')=='A\n',http:JSONDecode(' [1, 2.5e1, null, true] ')[2])
P(http.HttpEnabled)
"#
    );
    assert_eq!(
        play(&src, 0.1),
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
