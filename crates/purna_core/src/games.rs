//! Self-contained example projects. Game logic lives in editable C++ Script instances.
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto hud = game->StarterGui->HUD;
auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
float elapsed = 0.0f;
bool won = false;

void OnUpdate(float dt) {
    if (!player || won) return;
    elapsed += dt;
    hud->Text = TextFormat("Reach the green platform  |  %.1f s", elapsed);
    auto p = player->Position;
    if (std::abs(p.Z + 60) < 2.8f && std::abs(p.X) < 2.8f && std::abs(p.Y - 12.5f) < 0.05f) {
        won = true;
        hud->Text = TextFormat("Finish!  %.2f s", elapsed);
        print(hud->Text);
    }
}"#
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
auto hud = game->StarterGui->HUD;
int score = 0;
float timeLeft = 20.0f;

void OnUpdate(float dt) {
    if (!player || timeLeft <= 0.0f || score == 5) return;
    timeLeft -= dt;
    for (int i = 1; i <= 5; i++) {
        auto coin = workspace["Coin" + std::to_string(i)];
        if (coin->Visible && Vector3::Magnitude(coin->Position - player->Position) < 2.1f) {
            coin->Visible = false;
            score += 1;
            print("Coin", score);
        }
    }
    hud->Text = TextFormat("Coins  %d / 5    |    %.1f s", score, timeLeft);
    if (score == 5) {
        hud->Text = "All coins collected!";
    } else if (timeLeft <= 0.0f) {
        hud->Text = "Time up! Stop and Play to retry.";
    }
}"#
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto hud = game->StarterGui->HUD;
auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
int stage = 1;
float elapsed = 0.0f;

void OnHeartbeat(float dt) {
    if (!player || stage > 4) return;
    elapsed += dt;
    auto b = workspace["Beacon" + std::to_string(stage)];
    if (Vector3::Magnitude(b->Position - player->Position) < 2.5f) {
        b->Visible = false;
        stage += 1;
        if (stage <= 4) {
            workspace["Beacon" + std::to_string(stage)]->Color = Color3::FromRGB(255, 184, 20);
        }
    }
    hud->Text = (stage > 4)
        ? TextFormat("Relay complete! %.2f s", elapsed)
        : TextFormat("Gold beacon  %d / 4   %.1f s", stage, elapsed);
}"#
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto hud = game->StarterGui->HUD;
auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
auto laser = workspace->Laser;
auto origin = player ? player->Position : Vector3::Zero();
float elapsed = 0.0f;
bool won = false;

void OnUpdate(float dt) {
    if (!player || won) return;
    elapsed += dt;
    laser->Position = Vector3::New(7.0f * std::sin(2.0f * elapsed), 1.0f, -13.0f);
    auto diff = player->Position - laser->Position;
    hud->Text = "Dodge the red beam and reach green";
    if (std::abs(diff.X) < 7.0f && std::abs(diff.Z) < 1.6f && player->Position.Y < 4.0f) {
        player->Position = origin;
        hud->Text = "Hit! Try again";
    } else if (Vector3::Magnitude(player->Position - workspace->Finish->Position) < 2.5f) {
        won = true;
        hud->Text = TextFormat("Safe! %.2f s", elapsed);
    }
}"#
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto hud = game->StarterGui->HUD;
auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
auto order = List{2, 1, 3, 1};
int last = 0;
int step = 1;

void OnUpdate(float dt) {
    if (!player || step > 4) return;
    int pad = 0;
    for (int i = 1; i <= 3; i++) {
        if (Vector3::Magnitude(player->Position - workspace["Pad" + std::to_string(i)]->Position) < 2.6f) {
            pad = i;
        }
    }
    if (pad != 0 && pad != last) {
        step = (order[step] == pad) ? (step + 1) : 1;
    }
    last = pad;
    hud->Text = (step == 5)
        ? "Code accepted!"
        : ("Gold - Blue - Green - Blue  |  " + std::to_string(step - 1) + " / 4");
}"#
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
            r#"#include <Purna.hpp>
using namespace Purna;

auto player = (workspace->Player && (workspace->Player->HumanoidRootPart || workspace->Player));
auto key = workspace->Key;
auto door = workspace->Door;
auto hud = game->StarterGui->HUD;

void OnStart() {
    hud->Text = "Find the golden key";
}

void OnUpdate(float dt) {
    if (!player) return;
    if (key->Visible && Vector3::Magnitude(key->Position - player->Position) < 2.5f) {
        key->Visible = false;
        door->CanCollide = false;
        hud->Text = "Gate open! Reach the green orb";
    }
    if (!key->Visible) {
        if (door->Position.Y < 11.0f) {
            door->Position += Vector3::New(0.0f, dt * 6.0f, 0.0f);
        }
        if (Vector3::Magnitude(player->Position - workspace->Goal->Position) < 2.5f) {
            hud->Text = "Puzzle solved!";
            workspace->Goal->Visible = false;
        }
    }
}"#
        }
    };
    let script = d.children(d.service(C::ServerScriptService))[0];
    d.set_name(script, "GameLoop")?;
    d.set_property(script, "Source", Value::Text(src.into()))?;
    Ok(d)
}
