//! Editable starter instances. The runtime only loads the saved scene's sources.
use super::{ClassName as C, DataModel, Value};

pub(super) fn install(d: &mut DataModel) {
    let starter = d.service(C::StarterPlayer);
    let character = d.alloc(C::Folder, "StarterCharacterScripts", Some(starter));
    let player = d.alloc(C::Folder, "StarterPlayerScripts", Some(starter));
    let template = d.alloc(C::Model, "StarterCharacter", Some(starter));
    d.alloc(C::Humanoid, "Humanoid", Some(template));
    let ink = [34., 45., 70.];
    let sea = [26., 165., 157.];
    let gold = [255., 188., 87.];
    let mut part = |name: &str, size: [f32; 3], color: [f32; 3], pos: [f32; 3]| {
        let id = d.alloc(C::Part, name, Some(template));
        let root = name == "HumanoidRootPart";
        if let Ok(node) = d.node_mut(id) {
            for (key, value) in [
                ("Position", Value::Vector3(pos)),
                ("Size", Value::Vector3(size)),
                ("Color", Value::Color3(color.map(|x| x / 255.))),
                ("Visible", Value::Bool(!root)),
                ("CanTouch", Value::Bool(root)),
                ("CanCollide", Value::Bool(root)),
                ("Anchored", Value::Bool(!root)),
            ] {
                node.props.insert(key, value);
            }
        }
    };
    part("HumanoidRootPart", [2., 4., 2.], ink, [0.; 3]);
    part("LowerTorso", [1.45, 0.55, 0.78], ink, [0., -0.12, 0.]);
    part("UpperTorso", [1.55, 0.85, 0.8], sea, [0., 0.57, 0.]);
    part("Head", [1.04; 3], gold, [0., 1.52, 0.]);
    for (side, x) in [("Left", -1.), ("Right", 1.)] {
        for (bone, size, color, pos) in [
            ("UpperArm", [0.45, 0.7, 0.65], sea, [x, 0.67, 0.]),
            ("LowerArm", [0.44, 0.52, 0.55], ink, [x, 0.07, 0.]),
            ("Hand", [0.44, 0.33, 0.55], gold, [x, -0.35, 0.]),
            ("UpperLeg", [0.66, 0.74, 0.7], ink, [x * 0.38, -0.74, 0.]),
            ("LowerLeg", [0.64, 0.65, 0.66], sea, [x * 0.38, -1.42, 0.]),
            ("Foot", [0.66, 0.28, 0.9], ink, [x * 0.38, -1.86, -0.12]),
        ] {
            part(&format!("{side}{bone}"), size, color, pos);
        }
    }
    for (name, src) in [
        ("Avatar", AVATAR),
        ("CameraService", CAMERA),
        ("HumanoidService", HUMANOID),
        ("InputService", INPUT),
        ("Movement", MOVEMENT),
        ("PlayerModule", PLAYER),
        ("PlayersService", PLAYERS),
        ("Animate", ANIMATE),
    ] {
        let id = if name == "Animate" {
            d.alloc(C::LocalScript, name, Some(character))
        } else {
            d.alloc(C::ModuleScript, name, Some(player))
        };
        d.set_property(id, "Source", Value::Text(src.into()))
            .expect("starter script schema");
    }
}
const AVATAR: &str = r#"local engine, methods = ...
local V = Vector3.new
local ink, sea, gold = Color3.fromRGB(34,45,70), Color3.fromRGB(26,165,157), Color3.fromRGB(255,188,87)
local rig = {
    {'LowerTorso','HumanoidRootPart',V(0,-.12,0),V(1.45,.55,.78),ink},
    {'UpperTorso','LowerTorso',V(0,.69,0),V(1.55,.85,.8),sea},
    {'Head','UpperTorso',V(0,.95,0),V(1.04,1.04,1.04),gold},
}
for side,x in pairs({Left=-1, Right=1}) do
    local arm,leg=side..'UpperArm',side..'UpperLeg'
    table.insert(rig,{arm,'UpperTorso',V(x*1,.1,0),V(.45,.7,.65),sea})
    table.insert(rig,{side..'LowerArm',arm,V(0,-.6,0),V(.44,.52,.55),ink})
    table.insert(rig,{side..'Hand',side..'LowerArm',V(0,-.42,0),V(.44,.33,.55),gold})
    table.insert(rig,{leg,'LowerTorso',V(x*.38,-.62,0),V(.66,.74,.7),ink})
    table.insert(rig,{side..'LowerLeg',leg,V(0,-.68,0),V(.64,.65,.66),sea})
    table.insert(rig,{side..'Foot',side..'LowerLeg',V(0,-.44,-.12),V(.66,.28,.9),ink})
end
local Avatar={}
function Avatar.copy(group,dest)
    local source=game:GetService('StarterPlayer'):FindFirstChild(group)
    if not source then return end
    for _,child in ipairs(source:GetChildren()) do
        if child.Archivable and not dest:FindFirstChild(child.Name) then
            child:Clone().Parent=dest
        end
    end
end
function Avatar.build(spawn)
    -- Clone the editable rig and pose it before the first render step.
    local template=game.StarterPlayer:FindFirstChild('StarterCharacter')
    if template and template:FindFirstChild('HumanoidRootPart') and template:FindFirstChild('Humanoid') then
        local body=template:Clone()
        body.Name='Player'
        body.Parent=workspace
        body.HumanoidRootPart.Position=spawn
        body.Humanoid.WalkSpeed=game.StarterPlayer.WalkSpeed
        body.Humanoid.JumpPower=game.StarterPlayer.JumpPower
        Avatar.pose(body,{})
        Avatar.copy('StarterCharacterScripts',body)
        return body
    end
    -- Legacy projects without a template.
    local body=Instance.new('Model',workspace)
    body.Name='Player'
    local root=Instance.new('Part',body)
    root.Name='HumanoidRootPart'
    root.Size=V(2,4,2)
    root.Visible=false
    root.Position=spawn
    local humanoid=Instance.new('Humanoid',body)
    humanoid.WalkSpeed=game.StarterPlayer.WalkSpeed
    humanoid.JumpPower=game.StarterPlayer.JumpPower
    for _,joint in ipairs(rig) do
        local part=Instance.new('Part',body)
        part.Name,part.Size,part.Color=joint[1],joint[4],joint[5]
        part.CanCollide,part.CanTouch,part.Anchored=false,false,true
        part.CFrame=body[joint[2]].CFrame*CFrame.new(joint[3])
    end
    Avatar.copy('StarterCharacterScripts',body)
    return body
end
function Avatar.pose(body,angles)
    for _,joint in ipairs(rig) do
        local part,parent=body[joint[1]],body[joint[2]]
        if part and parent then
            part.CFrame=parent.CFrame*CFrame.new(joint[3])*CFrame.Angles(angles[joint[1]] or 0,0,0)
        end
    end
end
return Avatar"#;
const PLAYERS: &str = r#"local Avatar=require(script.Parent.Avatar)
return function(spawn)
    local player=Instance.new('Player',game:GetService('Players'))
    if not spawn then
        for _,part in ipairs(workspace:GetChildren()) do
            if part.ClassName=='SpawnLocation' and part.Enabled then
                spawn=part.Position+Vector3.new(0,part.Size.Y/2+2.05,0)
                break
            end
        end
    end
    local body=Avatar.build(spawn or Vector3.new(0,4,0))
    Avatar.copy('StarterPlayerScripts',player)
    -- Like Roblox, every spawn fills the Backpack from StarterPack.
    local pack=Instance.new('Folder',player)
    pack.Name='Backpack'
    for _,item in ipairs(game:GetService('StarterPack'):GetChildren()) do
        if item.ClassName=='Tool' then item:Clone().Parent=pack end
    end
    return body
end"#;
const INPUT: &str = r#"local input=game:GetService('UserInputService')
local function held(a,b) return input:IsKeyDown(a) or input:IsKeyDown(b) end
local function axis(a,b,c,d) return (held(a,b) and 1 or 0)-(held(c,d) and 1 or 0) end
return function()
    local dir=Vector3.new(axis('D','Right','A','Left'),0,axis('S','Down','W','Up'))
    if vector.magnitude(dir)>1 then dir=vector.normalize(dir) end
    return dir,input:IsKeyDown('Space'),held('LeftShift','RightShift'),held('LeftControl','RightControl')
end"#;
const MOVEMENT: &str = r#"local read=require(script.Parent.InputService)
local last=false
return function(h,yaw)
    local dir,jump,fast,low=read()
    h.MoveDirection=CFrame.Angles(0,yaw,0)*dir
    h.Jump=jump and not last and h.JumpPower>0
    h.Sprinting,h.Crouching=fast,low
    last=jump
end"#;
const HUMANOID: &str = r#"local move=require(script.Parent.Movement)
return function(h,yaw)
    if h.Health<=0 then
        h.MoveDirection=Vector3.zero
        h.Jump=false
        return
    end
    move(h,yaw)
    if h.WalkSpeed<=0 then h.MoveDirection=Vector3.zero end
end"#;
const CAMERA: &str = r#"local input=game:GetService('UserInputService')
local camera=workspace.Camera
local yaw,pitch=0,-.32
return function(root)
    local delta=input:GetMouseDelta()
    yaw-=delta.X*.004
    pitch=math.clamp(pitch-delta.Y*.004,-1.3,1.1)
    if camera then
        camera.CameraSubject=root
        camera.CFrame=CFrame.new(root.Position+Vector3.yAxis)*CFrame.Angles(0,yaw,0)*CFrame.Angles(pitch,0,0)*CFrame.new(0,0,15)
    end
    return yaw
end"#;
const PLAYER: &str = r#"local camera=require(script.Parent.CameraService)
local control=require(script.Parent.HumanoidService)
local body=game.Players.LocalPlayer.Character
game:GetService('RunService').Heartbeat:Connect(function()
    control(body.Humanoid,camera(body.HumanoidRootPart))
end)
return body"#;
const ANIMATE: &str = r#"local body=script.Parent
local avatar=require(game.Players.Player.Avatar)
local phase,last=0,body.HumanoidRootPart.Position.Y
game:GetService('RunService').RenderStepped:Connect(function(dt)
    local h=body.Humanoid
    local y=body.HumanoidRootPart.Position.Y
    local speed=vector.magnitude(h.MoveDirection)*h.WalkSpeed
    phase+=dt*speed*.75
    local swing=math.sin(phase)*math.min(speed/20,.7)
    local lift=if y>last+.01 then -1.3 elseif y<last-.01 then -.7 else 0
    last=y
    avatar.pose(body,{LeftUpperArm=lift+swing,RightUpperArm=lift-swing,LeftUpperLeg=-swing,RightUpperLeg=swing})
end)"#;
