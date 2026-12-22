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

#[test]
fn weld_parts_read_back_as_instances_and_survive_renames() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        r#"
        local a = Instance.new('Part', workspace)
        a.Name = 'Base'
        local b = Instance.new('Part', workspace)
        b.Name = 'Arm'
        local w = Instance.new('WeldConstraint', a)
        assert(w.Part0 == nil and w.Part1 == nil)
        w.Part0 = a
        w.Part1 = b
        assert(w.Part0 == a and w.Part1 == b)
        assert(w.Enabled == true)
        local seen = 0
        w:GetPropertyChangedSignal('Part1'):Connect(function() seen += 1 end)
        w.Part1 = nil
        task.wait()
        assert(w.Part1 == nil and seen == 1)
        assert(not pcall(function() w.Part0 = workspace end))
        assert(not pcall(function() w.Part0 = 5 end))
        local weld = Instance.new('Weld', a)
        weld.Part0 = b
        assert(weld.Part0 == b)
        b:Destroy()
        assert(weld.Part0 == nil)
        print('ok')
    "#,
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
        r#"
        local r = Instance.new('RemoteEvent', workspace)
        local got
        r.OnServerEvent:Connect(function(player, a, b) got = {player.Name, a, b} end)
        r:FireServer('x', 2)
        assert(got and got[1] == 'Player' and got[2] == 'x' and got[3] == 2)
        local client
        r.OnClientEvent:Connect(function(a, t) client = {a, t.k} end)
        r:FireAllClients('all', {k = 'v'})
        assert(client[1] == 'all' and client[2] == 'v')
        r:FireClient(game.Players.LocalPlayer, 'one', {k = 'w'})
        assert(client[1] == 'one' and client[2] == 'w')
        assert(not pcall(function() r:FireClient(nil) end))
        assert(not pcall(function() Instance.new('RemoteFunction', workspace):FireServer() end))
        local f = Instance.new('RemoteFunction', workspace)
        f.OnServerInvoke = function(player, x) return x + 1, player.Name end
        local n, name = f:InvokeServer(41)
        assert(n == 42 and name == 'Player')
        f.OnClientInvoke = function(x) error('boom') end
        assert(not pcall(function() f:InvokeClient(game.Players.LocalPlayer, 1) end))
        local g = Instance.new('RemoteFunction', workspace)
        assert(not pcall(function() g:InvokeServer() end))
        f.OnServerInvoke = function(player) task.wait(0.1) return 'late' end
        local late
        task.spawn(function() late = f:InvokeServer() end)
        assert(late == nil)
        print('ok')
    "#,
    );
    assert_eq!(out, vec![Message::Print("ok".into())], "{out:?}");
    vm.tick(&mut d, 0.2);
    vm.tick(&mut d, 0.2);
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
        r#"
        workspace.Ping.OnServerEvent:Connect(function(player, text, where)
            print('server got ' .. text .. ' from ' .. player.Name .. ' at ' .. tostring(where.X))
            workspace.Ping:FireAllClients('pong', workspace.Ping)
        end)
        workspace.Ask.OnServerInvoke = function(player, n) return n * 2 end
    "#,
    );
    assert!(out.is_empty(), "{out:?}");
    let out = client.run(
        &mut d,
        None,
        r#"
        workspace.Ping.OnClientEvent:Connect(function(text, obj) print('client got ' .. text .. ' ' .. obj.Name) end)
        workspace.Ping:FireServer('ping', Vector3.new(7, 0, 0))
        task.spawn(function() print('answer ' .. workspace.Ask:InvokeServer(21)) end)
    "#,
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
        r#"
        local p = Instance.new('Part', workspace)
        local prompt = Instance.new('ProximityPrompt', p)
        assert(prompt.ActionText == 'Interact' and prompt.HoldDuration == 0)
        local log = {}
        prompt.Triggered:Connect(function() table.insert(log, 'triggered') end)
        prompt.TriggerEnded:Connect(function() table.insert(log, 'ended') end)
        prompt.PromptButtonHoldBegan:Connect(function() table.insert(log, 'began') end)
        prompt:InputHoldBegin()
        prompt:InputHoldEnd()
        task.wait()
        assert(table.concat(log, ',') == 'began,triggered,ended', table.concat(log, ','))
        log = {}
        prompt.HoldDuration = 0.3
        prompt:InputHoldBegin()
        task.wait(0.1)
        assert(#log == 1)
        task.wait(0.3)
        assert(table.concat(log, ',') == 'began,triggered', table.concat(log, ','))
        prompt:InputHoldEnd()
        task.wait()
        assert(log[3] == 'ended')
        log = {}
        prompt.Enabled = false
        prompt:InputHoldBegin()
        assert(#log == 0)
        assert(not pcall(function() p:InputHoldBegin() end))
        print('ok')
    "#,
    );
    assert!(out.is_empty(), "{out:?}");
    for _ in 0..20 {
        let logs = vm.tick(&mut d, 0.05);
        assert!(
            logs.is_empty() || logs == vec![Message::Print("ok".into())],
            "{logs:?}"
        );
    }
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
        r#"
        local prompt = workspace.Door.ProximityPrompt
        prompt.PromptShown:Connect(function() print('shown') end)
        prompt.PromptHidden:Connect(function() print('hidden') end)
        prompt.Triggered:Connect(function(who) print('triggered ' .. who.Name) end)
    "#,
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
        r#"
        local c = workspace.Button.ClickDetector
        c.MouseClick:Connect(function(who) print('click ' .. who.Name) end)
        c.RightMouseClick:Connect(function() print('right') end)
        c.MouseHoverEnter:Connect(function() print('enter') end)
        c.MouseHoverLeave:Connect(function() print('leave') end)
    "#,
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
        r#"
        local hero = workspace.Hero
        local h = hero.Humanoid
        local pack = Instance.new('Folder', hero)
        pack.Name = 'Backpack'
        local tool = Instance.new('Tool', pack)
        tool.Name = 'Sword'
        assert(tool.Enabled and tool.CanBeDropped and tool.RequiresHandle and tool.ToolTip == '')
        local handle = Instance.new('Part', tool)
        handle.Name = 'Handle'
        handle.Position = Vector3.new(80, 1, 80)
        local log = {}
        tool.Equipped:Connect(function(mouse) table.insert(log, 'equipped:' .. mouse.Name) end)
        tool.Unequipped:Connect(function() table.insert(log, 'unequipped') end)
        tool.Activated:Connect(function() table.insert(log, 'activated') end)
        tool:Activate()
        task.wait()
        assert(#log == 0, 'not equipped yet: ' .. table.concat(log, ','))
        h:EquipTool(tool)
        assert(tool.Parent == hero, 'tool moves into the character')
        assert(handle.Anchored and not handle.CanCollide, 'handle is held')
        tool:Activate()
        tool.Enabled = false
        tool:Activate()
        tool.Enabled = true
        task.wait()
        assert(table.concat(log, ',') == 'equipped:Mouse,activated', table.concat(log, ','))
        h:UnequipTools()
        task.wait()
        assert(tool.Parent == pack, 'tool returns to the backpack')
        assert(not handle.Anchored and handle.CanCollide, 'handle is released')
        assert(log[3] == 'unequipped', table.concat(log, ','))
        assert(not pcall(function() return tool.Nope end))
        print('ok')
    "#,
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
        r#"
        local tool = Instance.new('Tool', workspace)
        local handle = Instance.new('Part', tool)
        handle.Name = 'Handle'
        handle.Position = Vector3.new(2, 1, 0)
        task.wait(0.3)
        assert(tool.Parent == workspace.Hero.Backpack, 'picked up when walked into')
        print('ok')
    "#,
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
        r#"
        local hero = workspace.Hero
        local hat = Instance.new('Accessory')
        local handle = Instance.new('Part', hat)
        handle.Name = 'Handle'
        handle.Size = Vector3.new(1, 1, 1)
        assert(hat.AccessoryType == 1, 'Hat is the default type')
        hero.Humanoid:AddAccessory(hat)
        task.wait(0.2)
        assert(#hero.Humanoid:GetAccessories() == 1)
        local y = handle.Position.Y
        assert(math.abs(y - 7) < 0.1, 'hat sits on top of the head: ' .. y)
        hero.Head.Position = Vector3.new(0, 10, 0)
        task.wait(0.2)
        assert(math.abs(handle.Position.Y - 11) < 0.1, 'hat follows the head')
        hero.Humanoid:RemoveAccessories()
        assert(#hero.Humanoid:GetAccessories() == 0)
        print('ok')
    "#,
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
        r#"
        local seat = workspace.Seat
        local h = workspace.Hero.Humanoid
        assert(seat.Occupant == nil and seat.Disabled == false and h.SeatPart == nil)
        local log = {}
        h.Seated:Connect(function(active, part) table.insert(log, tostring(active) .. ':' .. tostring(part == seat)) end)
        seat.Disabled = true
        assert(seat:Sit(h) == false, 'disabled seats refuse')
        seat.Disabled = false
        assert(seat:Sit(h) == true)
        task.wait(0.1)
        assert(seat.Occupant == h and h.SeatPart == seat and h.Sit)
        local root = workspace.Hero.HumanoidRootPart
        assert(root.Anchored and math.abs(root.Position.X - 30) < 0.01 and math.abs(root.Position.Y - 2.6) < 0.01, tostring(root.Position))
        h.Sit = false
        task.wait(0.1)
        assert(seat.Occupant == nil and h.SeatPart == nil and not root.Anchored)
        assert(table.concat(log, ',') == 'true:true,false:false', table.concat(log, ','))
        print('ok')
    "#,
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
        "local s = workspace.VehicleSeat assert(s.ThrottleFloat == -1 and s.Occupant ~= nil) print('ok')",
    );
    assert_eq!(out, vec![Message::Print("ok".into())]);
}

#[test]
fn cpp_scripts_run_on_start_update_and_modules() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let rep = d.service(C::ReplicatedStorage);
    let mod_id = d.create(C::ModuleScript, rep).unwrap();
    d.set_name(mod_id, "Config").unwrap();
    d.set_property(
        mod_id,
        "Source",
        Value::Text(
            r#"
            #include <Purna.hpp>
            using namespace Purna;
            auto Exports = Dict{ {"Boost", 5} };
            return Exports;
            "#
            .into(),
        ),
    )
    .unwrap();

    let out = vm.run(
        &mut d,
        None,
        r#"
        #include <Purna.hpp>
        using namespace Purna;

        auto cfg = require(game->ReplicatedStorage->Config);
        void OnStart() {
            auto wedge = Instance::New("WedgePart", workspace);
            wedge->Name = "Ramp";
            wedge->Color = Color3::FromRGB(90, 170, 255);
            std::cout << "Boost=" << cfg.Boost << std::endl;
        }
        void OnUpdate(float dt) {
            workspace->Ramp->Position = Vector3(dt * cfg.Boost, 2.0f, 0.0f);
        }
        "#,
    );
    assert_eq!(out, vec![Message::Print("Boost=5".into())]);
    assert!(vm.tick(&mut d, 0.5).is_empty());
    let ramp = d.child(d.service(C::Workspace), "Ramp").unwrap();
    assert_eq!(
        d.property(ramp, "Position"),
        Some(&Value::Vector3([2.5, 2., 0.]))
    );
}

#[test]
fn sound_and_sound_group_playback_advance_and_end() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ss = d.service(C::SoundService);
    let group = d.create(C::SoundGroup, ss).unwrap();
    d.set_name(group, "SFX").unwrap();
    d.set_property(group, "Volume", Value::Number(0.8)).unwrap();
    let sound = d.create(C::Sound, ss).unwrap();
    d.set_name(sound, "Ping").unwrap();
    d.set_property(sound, "TimeLength", Value::Number(0.4))
        .unwrap();

    let out = vm.run(
        &mut d,
        None,
        r#"
        #include <Purna.hpp>
        using namespace Purna;
        auto s = game->GetService("SoundService")->Ping;
        auto g = game->GetService("SoundService")->SFX;
        s->SoundGroup = g;
        int ended = 0;
        s->Ended->Connect([&](auto id) { ended += 1; print("ended"); });
        s->Play();
        assert(s->IsPlaying);
        s->Pause();
        assert(!s->IsPlaying);
        s->Resume();
        assert(s->IsPlaying);
        "#,
    );
    assert!(out.is_empty(), "{out:?}");
    let mut logs = Vec::new();
    for _ in 0..10 {
        logs.extend(vm.tick(&mut d, 0.05));
    }
    assert_eq!(logs, vec![Message::Print("ended".into())]);
    assert_eq!(d.property(sound, "Playing"), Some(&Value::Bool(false)));
    let stop_out = vm.run(
        &mut d,
        None,
        "local s = game.SoundService.Ping; s:Play(); s:Stop(); assert(not s.IsPlaying); print('ok')",
    );
    assert_eq!(stop_out, vec![Message::Print("ok".into())]);
}

#[test]
fn animator_animation_and_track_play_and_stop() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let model = d.create(C::Model, ws).unwrap();
    let ctrl = d.create(C::AnimationController, model).unwrap();
    let animator = d.create(C::Animator, ctrl).unwrap();
    let anim = d.create(C::Animation, animator).unwrap();
    d.set_name(anim, "Wave").unwrap();

    let out = vm.run(
        &mut d,
        None,
        r#"
        #include <Purna.hpp>
        using namespace Purna;
        auto animator = workspace->Model->AnimationController->Animator;
        auto anim = animator->Wave;
        auto track = animator->LoadAnimation(anim);
        track->Ended->Connect([&]() { print("track_ended"); });
        track->Play(0.1f, 1.0f, 2.0f);
        assert(track->IsPlaying);
        assert(animator->GetPlayingAnimationTracks().size() == 1);
        "#,
    );
    assert!(out.is_empty(), "{out:?}");
    let mut logs = Vec::new();
    for _ in 0..12 {
        logs.extend(vm.tick(&mut d, 0.05));
    }
    assert_eq!(logs, vec![Message::Print("track_ended".into())]);
}

#[test]
fn vfx_decals_beams_lighting_and_ui_classes_work() {
    let mut vm = Runtime::new().unwrap();
    let mut d = DataModel::new();
    let out = vm.run(
        &mut d,
        None,
        r#"
        #include <Purna.hpp>
        using namespace Purna;

        auto part = Instance::New("Part", workspace);
        auto wedge = Instance::New("WedgePart", workspace);
        auto corner = Instance::New("CornerWedgePart", workspace);
        assert(part->IsA("BasePart") && wedge->IsA("BasePart") && corner->IsA("BasePart"));

        auto a0 = Instance::New("Attachment", part);
        auto a1 = Instance::New("Attachment", wedge);
        auto beam = Instance::New("Beam", part);
        beam->Attachment0 = a0;
        beam->Attachment1 = a1;
        assert(beam->Attachment0 == a0 && beam->Attachment1 == a1);

        auto trail = Instance::New("Trail", part);
        trail->Attachment0 = a0;
        trail->Attachment1 = a1;
        trail->Clear();

        auto emitter = Instance::New("ParticleEmitter", part);
        emitter->Emit(25);
        emitter->Clear();

        auto fire = Instance::New("Fire", part);
        auto smoke = Instance::New("Smoke", part);
        auto sparkles = Instance::New("Sparkles", part);
        auto decal = Instance::New("Decal", part);
        auto tex = Instance::New("Texture", part);
        auto surf = Instance::New("SurfaceAppearance", part);
        auto slight = Instance::New("SurfaceLight", part);
        assert(fire->Heat == 9 && smoke->Opacity == 0.5 && sparkles->Enabled);
        assert(decal->ZIndex == 1 && tex->StudsPerTileU == 2 && slight->Range == 16);
        assert(surf->ClassName == "SurfaceAppearance");

        auto sky = Instance::New("Sky", game->Lighting);
        auto atmo = Instance::New("Atmosphere", game->Lighting);
        auto bloom = Instance::New("BloomEffect", game->Lighting);
        auto cc = Instance::New("ColorCorrectionEffect", game->Lighting);
        assert(sky->StarCount == 3000 && atmo->Density == 0.3 && bloom->Threshold == 2 && cc->Enabled);

        auto gui = Instance::New("ScreenGui", game->StarterGui);
        auto list = Instance::New("UIListLayout", gui);
        auto box = Instance::New("TextBox", gui);
        auto uic = Instance::New("UICorner", box);
        auto uis = Instance::New("UIStroke", box);
        auto uip = Instance::New("UIPadding", box);
        auto imgBtn = Instance::New("ImageButton", gui);
        auto scroll = Instance::New("ScrollingFrame", gui);
        auto grid = Instance::New("UIGridLayout", scroll);
        auto bb = Instance::New("BillboardGui", part);
        bb->Adornee = part;
        auto sg = Instance::New("SurfaceGui", part);
        sg->Adornee = wedge;

        box->FocusLost->Connect([&](bool enter) { print("focus", enter); });
        box->CaptureFocus();
        box->ReleaseFocus(true);
        assert(list->Padding == 6 && uic->CornerRadius == 10 && uis->Thickness == 1.5 && uip->PaddingTop == 8);
        assert(imgBtn->AutoButtonColor && grid->ClassName == "UIGridLayout" && bb->Adornee == part && sg->Adornee == wedge);
        print("all_classes_ok");
        "#,
    );
    assert_eq!(
        out,
        vec![
            Message::Print("focus\ttrue".into()),
            Message::Print("all_classes_ok".into()),
        ]
    );
}
