//! Self-contained example projects. Game logic lives in editable Script instances.
use super::{ClassName as C, CoreError, DataModel, Value};
pub const NAMES: [&str; 6] = [
    "Obby",
    "Coin Rush",
    "Gate Puzzle",
    "Relay Run",
    "Laser Dash",
    "Color Code",
];
fn block(
    d: &mut DataModel,
    name: &str,
    pos: [f32; 3],
    size: [f32; 3],
    color: [f32; 3],
    trigger: bool,
) -> Result<(), CoreError> {
    let id = d.create(C::Part, d.service(C::Workspace))?;
    d.set_name(id, name)?;
    for (key, value) in [
        ("Position", Value::Vector3(pos)),
        ("Size", Value::Vector3(size)),
        ("Color", Value::Color3(color)),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(!trigger)),
    ] {
        d.set_property(id, key, value)?;
    }
    if trigger {
        d.set_property(id, "Material", Value::Enum(6))?;
        d.set_property(id, "Shape", Value::Enum(1))?;
    }
    Ok(())
}
pub fn example(index: usize) -> Result<DataModel, CoreError> {
    let mut d = DataModel::new();
    let hud = d.create(C::ScreenGui, d.service(C::StarterGui))?;
    d.set_name(hud, "HUD")?;
    let gold = [1., 0.72, 0.08];
    let jade = [0.12, 0.82, 0.49];
    let blue = [0.21, 0.48, 0.96];
    let src = match index {
        0 => {
            for i in 1..=10 {
                let n = i as f32;
                block(
                    &mut d,
                    &format!("Step{i}"),
                    [0., n, -6. * n],
                    [4., 1., 4.],
                    if i == 10 {
                        jade
                    } else if i % 2 == 0 {
                        blue
                    } else {
                        [0.55, 0.3, 0.98]
                    },
                    false,
                )?;
            }
            r#"local hud = game.StarterGui.HUD
local player = (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player))
local elapsed = 0
local won = false
return function(dt: number)
    if not player or won then return end
    elapsed += dt
    hud.Text = string.format("Reach the green platform  |  %.1f s", elapsed)
    local p = player.Position
    if math.abs(p.Z + 60) < 2.8 and math.abs(p.X) < 2.8 and math.abs(p.Y - 12.5) < 0.05 then
        won = true
        hud.Text = string.format("Finish!  %.2f s", elapsed)
        print(hud.Text)
    end
end"#
        }
        1 => {
            for (i, x) in [-5., 4., -3., 5., 0.].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Coin{}", i + 1),
                    [x, 2., -7. * (i + 1) as f32],
                    [1.6; 3],
                    gold,
                    true,
                )?;
            }
            r#"local player = (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player))
local hud = game.StarterGui.HUD
local score, timeLeft = 0, 20
return function(dt: number)
    if not player or timeLeft <= 0 or score == 5 then return end
    timeLeft -= dt
    for i = 1, 5 do
        local coin = workspace["Coin" .. i]
        if coin.Visible and vector.magnitude(coin.Position - player.Position) < 2.1 then
            coin.Visible = false
            score += 1
            print("Coin", score)
        end
    end
    hud.Text = string.format("Coins  %d / 5    |    %.1f s", score, timeLeft)
    if score == 5 then hud.Text = "All coins collected!"
    elseif timeLeft <= 0 then hud.Text = "Time up! Stop and Play to retry." end
end"#
        }
        3 => {
            for (i, x) in [-6., 6., -6., 6.].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Beacon{}", i + 1),
                    [x, 2., -8. * (i + 1) as f32],
                    [2.; 3],
                    if i == 0 { gold } else { blue },
                    true,
                )?;
            }
            r#"local hud, player = game.StarterGui.HUD, (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player))
local stage, elapsed = 1, 0
game:GetService('RunService').Heartbeat:Connect(function(dt)
    if not player or stage>4 then return end
    elapsed += dt
    local b=workspace['Beacon'..stage]
    if vector.magnitude(b.Position-player.Position)<2.5 then
        b.Visible=false
        stage+=1
        if stage<=4 then workspace['Beacon'..stage].Color=Color3.fromRGB(255,184,20) end
    end
    hud.Text=if stage>4 then string.format('Relay complete! %.2f s',elapsed) else string.format('Gold beacon  %d / 4   %.1f s', stage,elapsed)
end)"#
        }
        4 => {
            block(
                &mut d,
                "Laser",
                [0., 1., -13.],
                [12., 2., 1.],
                [1., 0.1, 0.15],
                false,
            )?;
            block(&mut d, "Finish", [0., 2., -26.], [2.; 3], jade, true)?;
            r#"local hud, player, laser = game.StarterGui.HUD, (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player)), workspace.Laser
if not player then return end
local origin=player.Position
local elapsed, won=0,false
return function(dt)
    if won then return end
    elapsed+=dt
    laser.Position=Vector3.new(7*math.sin(2*elapsed),1,-13)
    local diff=player.Position-laser.Position
    hud.Text='Dodge the red beam and reach green'
    if math.abs(diff.X)<7 and math.abs(diff.Z)<1.6 and player.Position.Y<4 then
        player.Position=origin
        hud.Text='Hit! Try again'
    elseif vector.magnitude(player.Position-workspace.Finish.Position)<2.5 then
        won=true
        hud.Text=string.format('Safe! %.2f s',elapsed)
    end
end"#
        }
        5 => {
            for (i, color) in [blue, gold, jade].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Pad{}", i + 1),
                    [8. * (i as f32 - 1.), 2., -10.],
                    [3.; 3],
                    color,
                    true,
                )?;
            }
            r#"local hud, player=game.StarterGui.HUD, (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player))
local order={2,1,3,1}
local last,step=0,1
return function()
    if not player or step>4 then return end
    local pad=0
    for i=1,3 do
        if vector.magnitude(player.Position-workspace['Pad'..i].Position)<2.6 then pad=i end
    end
    if pad~=0 and pad~=last then
        step=if order[step]==pad then step+1 else 1
    end
    last=pad
    hud.Text=if step==5 then 'Code accepted!' else 'Gold - Blue - Green - Blue  |  '..(step-1)..' / 4'
end"#
        }
        _ => {
            block(&mut d, "Key", [-8., 2., -8.], [2.; 3], gold, true)?;
            block(
                &mut d,
                "Door",
                [0., 3., -18.],
                [8., 6., 1.],
                [0.9, 0.2, 0.25],
                false,
            )?;
            for x in [-10., 10.] {
                block(&mut d, "Wall", [x, 3., -18.], [12., 6., 1.], blue, false)?;
            }
            block(&mut d, "Goal", [0., 2., -25.], [2.; 3], jade, true)?;
            r#"local player = (workspace.Player and (workspace.Player.HumanoidRootPart or workspace.Player))
local key, door = workspace.Key, workspace.Door
local hud = game.StarterGui.HUD
hud.Text = "Find the golden key"
return function(dt: number)
    if not player then return end
    if key.Visible and vector.magnitude(key.Position - player.Position) < 2.5 then
        key.Visible = false
        door.CanCollide = false
        hud.Text = "Gate open! Reach the green orb"
    end
    if not key.Visible then
        if door.Position.Y < 11 then door.Position += Vector3.new(0, dt * 6, 0) end
        if vector.magnitude(player.Position - workspace.Goal.Position) < 2.5 then
            hud.Text = "Puzzle solved!"
            workspace.Goal.Visible = false
        end
    end
end"#
        }
    };
    let script = d.children(d.service(C::ServerScriptService))[0];
    d.set_name(script, "GameLoop")?;
    d.set_property(script, "Source", Value::Text(src.into()))?;
    Ok(d)
}
