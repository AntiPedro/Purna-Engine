//! Plays every C++ example game to its win state. Needs wasi-sdk; without it these print a notice
//! unless `PURNA_REQUIRE_WASI=1`.
use super::*;
use purna_core::{ClassName as C, InstanceId};

struct Game {
    model: DataModel,
    play: Play,
}
impl Game {
    fn start(index: usize) -> Option<Self> {
        if purna_script::find_wasi_sdk().is_none() {
            assert!(
                std::env::var_os("PURNA_REQUIRE_WASI").is_none(),
                "wasi-sdk required"
            );
            eprintln!("SKIPPED example {index}: wasi-sdk not found");
            return None;
        }
        let mut model = purna_core::games::example(index).unwrap();
        let play = Play::start(&mut model, Mode::Test).unwrap();
        let mut game = Self { model, play };
        game.step(3);
        Some(game)
    }
    fn step(&mut self, frames: u32) {
        for _ in 0..frames {
            self.play
                .advance(&mut self.model, 1. / 60., &Input::default());
        }
        assert!(!self.play.has_errors(), "{:?}", self.play.output);
    }
    fn part(&self, name: &str) -> InstanceId {
        self.model
            .child(self.model.service(C::Workspace), name)
            .unwrap()
    }
    fn hud(&self) -> String {
        let gui = self.model.service(C::StarterGui);
        let hud = self.model.child(gui, "HUD").unwrap();
        match self.model.property(hud, "Text") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        }
    }
    fn teleport(&mut self, p: [f32; 3]) {
        let root = self.play.root(&self.model).unwrap();
        self.model
            .set_property(root, "Position", Value::Vector3(p))
            .unwrap();
        self.step(2);
    }
    fn touch(&mut self, name: &str) {
        let id = self.part(name);
        let Some(&Value::Vector3(p)) = self.model.property(id, "Position") else {
            panic!("{name} has no position");
        };
        self.teleport(p);
    }
    fn visible(&self, name: &str) -> bool {
        self.model.property(self.part(name), "Visible") != Some(&Value::Bool(false))
    }
}

#[test]
fn obby_finishes() {
    let Some(mut g) = Game::start(0) else { return };
    assert!(
        g.hud().starts_with("Reach the green platform"),
        "{}",
        g.hud()
    );
    g.teleport([0., 12.5, -60.]);
    assert!(g.hud().starts_with("Finish!"), "{}", g.hud());
}
#[test]
fn coin_rush_collects_every_coin() {
    let Some(mut g) = Game::start(1) else { return };
    for i in 1..=5 {
        g.touch(&format!("Coin{i}"));
        assert!(!g.visible(&format!("Coin{i}")), "{i} {}", g.hud());
    }
    assert_eq!(g.hud(), "All coins collected!");
}
#[test]
fn gate_puzzle_opens_and_solves() {
    let Some(mut g) = Game::start(2) else { return };
    assert_eq!(g.hud(), "Find the golden key");
    g.touch("Key");
    assert!(!g.visible("Key"));
    assert_eq!(
        g.model.property(g.part("Door"), "CanCollide"),
        Some(&Value::Bool(false))
    );
    g.step(120);
    assert!(matches!(
        g.model.property(g.part("Door"), "Position"),
        Some(Value::Vector3(p)) if p[1] >= 11.
    ));
    g.touch("Goal");
    assert_eq!(g.hud(), "Puzzle solved!");
}
#[test]
fn relay_run_visits_beacons_in_order() {
    let Some(mut g) = Game::start(3) else { return };
    g.touch("Beacon2");
    assert!(g.visible("Beacon2"), "out of order must not count");
    for i in 1..=4 {
        g.touch(&format!("Beacon{i}"));
    }
    assert!(g.hud().starts_with("Relay complete!"), "{}", g.hud());
}
#[test]
fn laser_dash_resets_on_hit_and_wins() {
    let Some(mut g) = Game::start(4) else { return };
    let laser = g.part("Laser");
    let Some(&Value::Vector3(p)) = g.model.property(laser, "Position") else {
        panic!("laser")
    };
    let root = g.play.root(&g.model).unwrap();
    let start = g.model.property(root, "Position").cloned();
    g.model
        .set_property(root, "Position", Value::Vector3(p))
        .unwrap();
    g.step(1);
    // "Hit!" is overwritten on the next frame, so check the reset itself.
    assert!(matches!(
        (start, g.model.property(root, "Position")),
        (Some(Value::Vector3(a)), Some(Value::Vector3(b))) if (a[2] - b[2]).abs() < 1.
    ));
    g.touch("Finish");
    assert!(g.hud().starts_with("Safe!"), "{}", g.hud());
}
#[test]
fn color_code_accepts_the_sequence() {
    let Some(mut g) = Game::start(5) else { return };
    for pad in [2, 1, 3, 1] {
        g.touch(&format!("Pad{pad}"));
        g.teleport([0., 3., 0.]);
    }
    assert_eq!(g.hud(), "Code accepted!");
}

#[test]
fn editor_starters_play_without_errors() -> Result<(), Box<dyn std::error::Error>> {
    // The starters are C++ and need wasi-sdk (required in CI).
    if purna_script::find_wasi_sdk().is_none() && std::env::var_os("PURNA_REQUIRE_WASI").is_none() {
        return Ok(());
    }
    for index in 0..purna_core::templates::STARTERS.len() {
        let mut d = purna_core::templates::starter(index)?.model;
        let mut play = crate::Play::start(&mut d, crate::Mode::Test)?;
        for _ in 0..120 {
            play.advance(&mut d, 1. / 60., &Default::default());
        }
        assert!(!play.has_errors(), "{index}: {:?}", play.output);
        assert!(play.root(&d).is_some());
        if index == 3 {
            let first = d.child(d.service(C::Workspace), "Step1").unwrap();
            assert!(matches!(d.property(first,"Position"),Some(Value::Vector3(p)) if p[0]>1.9));
        }
    }
    Ok(())
}

#[test]
fn patrol_lab_walks_around_the_barrier_and_returns() -> Result<(), Box<dyn std::error::Error>> {
    if purna_script::find_wasi_sdk().is_none() && std::env::var_os("PURNA_REQUIRE_WASI").is_none() {
        return Ok(());
    }
    let mut m = purna_core::templates::starter(4)?.model;
    let guard = m.child(m.service(C::Workspace), "Guard").unwrap();
    let body = m.child(guard, "HumanoidRootPart").unwrap();
    let mut play = Play::start(&mut m, Mode::Test)?;
    let mut reached = false;
    let mut detour = false;
    let mut last = [0.; 3];
    for _ in 0..600 {
        play.advance(&mut m, 1. / 60., &Input::default());
        assert!(!play.has_errors(), "{:?}", play.output);
        let Some(Value::Vector3(p)) = m.property(body, "Position") else {
            panic!("missing guard")
        };
        last = *p;
        detour |= p[0].abs() < 2. && (p[2] + 14.).abs() > 3.;
        reached |= p[0] > 9.;
        if reached && p[0] < -9. && detour {
            return Ok(());
        }
    }
    panic!("Patrol did not complete: {last:?} east={reached} detour={detour}")
}
