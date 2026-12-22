// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
mod session {
    use super::*;
    #[test]
    fn typed_luau_and_update() {
        let mut vm = Runtime::new().unwrap();
        let mut d = DataModel::new();
        let out=vm.run(&mut d,None,"local n: number = 4; n += 1; print(n); return function(dt) workspace.Baseplate.Position = Vector3.new(dt,2,3) end");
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
            vm.run(&mut DataModel::new(), None, "while true do end")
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
    let lines=vm.run(&mut d,None,r#"local p=Instance.new("Part",game:GetService("Workspace"));p.Name="LuauBlock";p.Anchored=true;warn(p.Name)"#);
    assert_eq!(lines, vec![Message::Warn("LuauBlock".into())]);
    let id = *d.children(d.service(C::Workspace)).last().unwrap();
    d.set_property(id, "Locked", Value::Bool(true)).unwrap();
    assert!(matches!(
        vm.run(&mut d, None, "workspace.LuauBlock.Name='changed'")
            .first(),
        Some(Message::Error(_))
    ));
    assert_eq!(d.name(id), Some("LuauBlock"));
}
#[test]
fn syntax_check() {
    let mut d = DataModel::new();
    let id = d.children(d.service(C::ServerScriptService))[0];
    d.set_property(id, "Source", Value::Text("local =".into()))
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
        r#"
local v=Vector3.new
local hit=workspace:Raycast(v(20,10,0),v(0,-15,0))
assert(hit.Instance==workspace.Baseplate and math.abs(hit.Distance-10)<0.01)
assert(workspace:Raycast(v(20,10,0),v(0,-1,0))==nil)
assert(#workspace:GetPartBoundsInBox(v(0,1,0),v(1,1,1))==1)
workspace.SpawnLocation.Position=v(0,-2,0)
assert(workspace:GetPartsInPart(workspace.SpawnLocation)[1]==workspace.Baseplate)
"#,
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
        r#"
local p=workspace.SpawnLocation
p.Touched:Once(function(other) print(other.Name) end)
local c=p.Touched:Connect(function() error("disconnected") end)
c:Disconnect()
p.TouchEnded:Connect(function() print("end") end)
"#,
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
        r#"
local h=workspace.Player.Humanoid
h.WalkSpeed=8
h.Died:Connect(function() print("Died") end)
h.Health=0
"#,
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
        r#"
        local h=game:GetService('RunService').Heartbeat
        local n=0
        local c=h:Connect(function() n+=1 end)
        h:Once(function() c:Disconnect() end)
        local skip=task.delay(0,function() error('cancel failed') end)
        task.cancel(skip)
        local light=game:GetService('Lighting')
        local t=game:GetService('TweenService'):Create(light,TweenInfo.new(1),{ClockTime=18})
        t.Completed:Once(function(state) print(state) end)
        t:Play()
        task.delay(1,function() print(n) end)
        task.wait(0.5)
        print('awake')
    "#,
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
    d.set_property(id, "Source", Value::Text("return require(script)".into()))
        .unwrap();
    let logs = vm.run(&mut d, None, "require(workspace.ModuleScript)");
    assert!(matches!(logs.first(),Some(Message::Error(e)) if e.contains("circular require")));
    d.set_property(id, "Source", Value::Text("return {}".into()))
        .unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            "assert(require(workspace.ModuleScript)==require(workspace.ModuleScript))"
        ),
        vec![]
    );
}

#[test]
fn players_follow_the_session_character() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    assert_eq!(
        vm.run(&mut d, None, "assert(#game.Players:GetPlayers()==0)"),
        vec![]
    );
    vm.set_character(purna_physics::spawn(&mut d)).unwrap();
    assert_eq!(vm.run(&mut d,None,"local p=game:GetService('Players');assert(p.LocalPlayer.Character==workspace.Player and p:GetPlayerFromCharacter(workspace.Player)==p:GetPlayers()[1])"),vec![]);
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
        r#"local h=workspace.Player.Humanoid
 h.Running:Connect(function(n) if n>0 then print('moving') end end)
 h.Jumping:Connect(function(b) if b then print('jump') end end)"#,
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
    let logs=vm.run(&mut d,None,"assert(workspace.Camera.CameraSubject==workspace.Player.HumanoidRootPart and workspace.Camera.CFrame.Position.Z>0)");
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
    d.set_property(
        avatar,
        "Source",
        Value::Text("error('broken avatar')".into()),
    )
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
        r#"
 local a=Instance.new('Folder',workspace)
 local b=Instance.new('Part',a)
 b.Name='Box'
 local c=a:Clone()
 assert(c.Parent==nil and #c:GetChildren()==1 and c.Box~=b)
 c.Parent=workspace
 c:Destroy()
 assert(not c.Parent)
 task.delay(.01,function() b.Name='Ready' end)
 assert(a:WaitForChild('Ready',1)==b)
 print('ready')"#,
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
        r#"
 local f=Instance.new('Folder',workspace)
 Instance.new('Part',f)
 local c=f:Clone()
 assert(#c:GetChildren()==1)"#,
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
        r#"
 assert(not pcall(function() Instance.new('Part',workspace) end))
 local f=workspace:FindFirstChild('Folder')
 assert(not pcall(function() return f:Clone() end))"#,
    );
    assert!(logs.is_empty(), "{logs:?}");
    assert_eq!(d.subtree_len(folder), 1);
}

#[test]
fn diagnostic_line() {
    assert_eq!(syntax_error("Broken", "local a=2\nlocal = 1").unwrap().0, 2);
    assert!(syntax_error("Ok", "return 2").is_none());
}
#[test]
fn luau_drives_rapier_and_animation() {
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
            "return {build=function() Instance.new('Model',workspace);error('partial') end}".into(),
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
        d.set_property(id, "Source", Value::Text(format!("print('{text}')")))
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
        "task.spawn(function() error('async error') end)",
    );
    assert!(matches!(&logs[..],[Message::Error(t)] if t.contains("async error")));
}
#[test]
fn reflected_base_and_invalid_member() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs=vm.run(&mut d,None,"assert(workspace.Baseplate:IsA('BasePart')); assert(not workspace.Baseplate:IsA('Folder'))");
    assert!(logs.is_empty(), "{logs:?}");
    let logs = vm.run(&mut d, None, "print(workspace.Baseplate.NoSuchProperty)");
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
        r#"local p=workspace.Baseplate
 local s=p:GetPropertyChangedSignal('Transparency')
 assert(s==p:GetPropertyChangedSignal('Transparency'))
 s:Once(function() print('once') end)
 s:Connect(function() print('changed') end)
 p.Transparency=0.5;p.Transparency=0.5;p.Transparency=0.8"#,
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
        r#"
local p=Instance.new('Part',workspace)
p.Material=Enum.Material.Wood
assert(p.Material==1)
local value=Instance.new('StringValue',p)
value.Value='ok'
assert(value.Value=='ok')
assert(not pcall(function() Instance.new('Animator',p) end))
"#,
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
        r#"
        assert(workspace:FindFirstChild('Baseplate') ~= nil)
        assert(workspace:FindFirstChild('Missing') == nil)
        local input=game:GetService('UserInputService')
        assert(input:IsKeyDown('W') and not input:IsKeyDown('S'))
        local delta=input:GetMouseDelta()
        assert(delta.X==3 and delta.Y==-2)
        local light=game:GetService('Lighting')
        local t=game:GetService('TweenService'):Create(light,TweenInfo.new(1),{ClockTime=18})
        t:Play()
        t:Pause()
        assert(t.PlaybackState=='Paused')
        t:Play()
        t:Cancel()
        assert(t.PlaybackState=='Cancelled')
    "#,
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
            r#"
 local r=game:GetService('RunService')
 local n=0
 r.Stepped:Once(function(t,dt) assert(t==dt and dt==0.25); n+=1 end)
 r.PreSimulation:Once(function(dt) assert(n==1 and dt==0.25); n+=1 end)
 r.PostSimulation:Once(function(dt) assert(n==2 and dt==0.25); n+=1 end)
 r.Heartbeat:Once(function() assert(n==3); print('done') end)
 "#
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
        r#"
 local v=Vector3.new
 local pos,dir=v(20,10,0),v(0,-15,0)
 local base=workspace.Baseplate
 local hit=workspace:Spherecast(pos,1,dir)
 assert(hit.Instance==base and math.abs(hit.Distance-9)<0.02 and hit.Normal.Y>0.99)
 assert(hit.Material==base.Material and math.abs(hit.Position.Y)<0.02)
 local box=workspace:Blockcast(CFrame.new(20,10,0),v(2,2,2),dir)
 assert(box.Instance==base and math.abs(box.Distance-9)<0.02)
 local model=Instance.new('Model',workspace)
 local a=Instance.new('Part',model)
 a.Size=v(2,2,2);a.Position=pos;a.Anchored=false
 assert(a:GetMass()>0)
 a.AssemblyLinearVelocity=v(2,0,0)
 a.AssemblyAngularVelocity=v(0,1,0)
 assert(math.abs(a:GetVelocityAtPosition(pos+v(0,0,1)).X-3)<0.001)
 assert(workspace:Shapecast(a,dir).Instance==base)
 local p=RaycastParams.new()
 p:AddToFilter(model)
 assert(workspace:Raycast(pos+v(0,3,0),dir,p).Instance==base)
 p.FilterType=Enum.RaycastFilterType.Include
 assert(workspace:Raycast(pos+v(0,3,0),dir,p).Instance==a)
 local o=OverlapParams.new()
 o.FilterType=Enum.RaycastFilterType.Include
 assert(#workspace:GetPartBoundsInRadius(pos,2,o)==0)
 o:AddToFilter({model,base}); o.MaxParts=1
 assert(#workspace:GetPartBoundsInRadius(pos,15,o)==1)
 assert(workspace:GetPartBoundsInBox(CFrame.new(20,10,0),v(1,1,1),o)[1]==a)
 a.CanCollide=false;o.RespectCanCollide=true
 assert(#workspace:GetPartBoundsInRadius(pos,1,o)==0)
 assert(not pcall(function() workspace:GetMass() end))
 assert(not pcall(function() a:Spherecast(pos,1,dir) end))
 "#,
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
        r#"
 local m=Instance.new('Model',workspace);m.Name='Lab'
 local p=Instance.new('Part',m);p.Name='Box';p.Anchored=false
 assert(workspace:FindFirstChild('Box',true)==p and workspace:FindFirstChild('Box')==nil)
 assert(m:GetDescendants()[1]==p and m:FindFirstChildOfClass('Part')==p)
 assert(m:FindFirstChildWhichIsA('BasePart')==p and p:GetFullName()=='Workspace.Lab.Box')
 assert(p:FindFirstAncestor('Lab')==m and p:FindFirstAncestorOfClass('Model')==m)
 assert(p:FindFirstAncestorWhichIsA('Instance')==m)
 assert(p:IsDescendantOf(workspace) and m:IsAncestorOf(p) and not p:IsAncestorOf(p))
 local j=Vector3.xAxis*p:GetMass()
 p:ApplyImpulse(j);p:ApplyImpulse(j)
 assert(math.abs(p.AssemblyLinearVelocity.X-2)<0.001)
 p:ApplyAngularImpulse(Vector3.yAxis)
 assert(p.AssemblyAngularVelocity.Y>0)
 p:ApplyImpulseAtPosition(j,p.Position+Vector3.yAxis)
 assert(p.AssemblyAngularVelocity.Z<0)
 p.Anchored=true
 local old=p.AssemblyLinearVelocity;p:ApplyImpulse(j);assert(p.AssemblyLinearVelocity==old)
 assert(not pcall(function() m:ApplyImpulse(j) end))
 "#,
    );
    assert!(logs.is_empty(), "{logs:?}");
}
#[test]
fn metadata_and_vm_context() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let logs=vm.run(&mut d,None,r#"
 local p=Instance.new('Part',workspace)
 local c=game:GetService('CollectionService')
 p:AddTag('Ladder'); c:AddTag(p,'Ladder')
 assert(c:HasTag(p,'Ladder') and p:HasTag('Ladder'))
 assert(#c:GetTags(p)==1 and p:GetTags()[1]=='Ladder' and c:GetTagged('Ladder')[1]==p)
 c:RemoveTag(p,'Ladder'); p:RemoveTag('Ladder');assert(#c:GetTagged('Ladder')==0)
 p:SetAttribute('a',false);p:SetAttribute('b',Vector3.xAxis);p:SetAttribute('c',42);p:SetAttribute('d','test')
 local values=p:GetAttributes(); assert(values.b==Vector3.xAxis and values.c==42 and values.d=='test' and values.a==false)
 p:SetAttribute('a',nil);assert(p:GetAttribute('a')==nil)
 assert(not pcall(function() p:SetAttribute('d',{}) end) and p:GetAttribute('d')=='test')
 assert(not pcall(function() p:SetAttribute('e',0/0) end))
 assert(game:GetService('RunService'):IsEdit())
 "#);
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
            "assert(not pcall(function() workspace.Baseplate:AddTag('locked') end))"
        )
        .is_empty());
    let mut d = DataModel::new();
    vm.start(&mut d);
    assert!(vm.run(&mut d,None,"local r=game:GetService('RunService');assert(r:IsServer() and r:IsRunning() and not r:IsClient())").is_empty());
    let mut client = Runtime::new().unwrap();
    assert!(client.start_player(&mut d, None).0.is_some());
    assert!(client.run(&mut d,None,"local r=game:GetService('RunService');assert(r:IsClient() and not r:IsServer() and not r:IsEdit())").is_empty());
}

#[test]
fn value_objects_fire_changed_and_round() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        r#"
        local n = Instance.new('IntValue', workspace)
        n.Value = 2.6
        assert(n.Value == 3)
        n.Changed:Connect(function(v)
            workspace:SetAttribute('seen', v)
            workspace:SetAttribute('count', (workspace:GetAttribute('count') or 0) + 1)
        end)
        n.Value = 7
        n.Value = 7
        local s = Instance.new('StringValue', workspace)
        s.Value = 'hi'
        assert(s.Value == 'hi')
        local target = Instance.new('Part', workspace)
        local o = Instance.new('ObjectValue', workspace)
        assert(o.Value == nil)
        o.Changed:Connect(function() workspace:SetAttribute('hits', (workspace:GetAttribute('hits') or 0) + 1) end)
        o.Value = target
        assert(o.Value == o.Value, 'an instance equals itself')
        assert(o.Value == target)
        target:Destroy()
        assert(o.Value == nil, 'destroyed targets read as nil')
        local c = Instance.new('CFrameValue', workspace)
        assert(c.Value.Position == Vector3.zero)
        c.Value = CFrame.new(1, 2, 3)
        assert(c.Value.Position == Vector3.new(1, 2, 3))
        print('ok')
    "#,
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
        r#"
        local e = Instance.new('BindableEvent', workspace)
        local got
        e.Event:Connect(function(a, b) got = a + b end)
        e:Fire(2, 5)
        assert(got == 7)
        local w = Instance.new('BindableEvent', workspace)
        task.spawn(function() print(w.Event:Wait()) end)
        w:Fire('waited')
        local f = Instance.new('BindableFunction', workspace)
        f.OnInvoke = function(x) return x * 2, 'done' end
        local a, b = f:Invoke(21)
        assert(a == 42 and b == 'done')
        assert(not pcall(function() Instance.new('BindableFunction', workspace):Invoke() end))
        assert(not pcall(function() e:Invoke() end))
        print('ok')
    "#,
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
        r#"
        local p = Instance.new('Part', workspace)
        p.Name = 'Brief'
        game:GetService('Debris'):AddItem(p, 0.5)
        assert(workspace:FindFirstChild('Brief'))
    "#,
    );
    assert!(out.is_empty(), "{out:?}");
    vm.tick(&mut d, 0.25);
    assert!(d.child(d.service(C::Workspace), "Brief").is_some());
    vm.tick(&mut d, 0.5);
    assert!(d.child(d.service(C::Workspace), "Brief").is_none());
}
