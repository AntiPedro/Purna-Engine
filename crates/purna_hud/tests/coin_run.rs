//! Plays `examples/coin_run` from start to win, loss and restart, clicking the real GUI.
//! Needs wasi-sdk; without it the test prints a notice unless `PURNA_REQUIRE_WASI=1`.
use purna_core::{gui, ClassName as C, DataModel, InstanceId, Value};
use purna_hud::egui::{vec2, Pos2, Rect};
use purna_hud::{Buttons, Pointer};
use purna_renderer::Camera;
use purna_runtime::{Input, Mode, Play};

struct Game {
    model: DataModel,
    play: Play,
    pointer: Pointer,
}

impl Game {
    fn step(&mut self, frames: u32) {
        for _ in 0..frames {
            self.play
                .advance(&mut self.model, 1. / 60., &Input::default());
        }
        assert!(!self.play.has_errors(), "{:?}", self.play.output);
    }
    fn named(&self, parent: InstanceId, path: &[&str]) -> InstanceId {
        path.iter().fold(parent, |at, name| {
            self.model
                .child(at, name)
                .unwrap_or_else(|| panic!("missing {name} of {path:?}"))
        })
    }
    fn state(&self, name: &str) -> Value {
        let storage = self.model.service(C::ReplicatedStorage);
        let id = self.named(storage, &["State", name]);
        self.model.property(id, "Value").expect("value").clone()
    }
    fn workspace(&self, name: &str) -> InstanceId {
        self.named(self.model.service(C::Workspace), &[name])
    }
    fn hud(&self, path: &[&str]) -> InstanceId {
        let screen = self.named(self.model.service(C::StarterGui), &["CoinRunHud"]);
        self.named(screen, path)
    }
    fn text(&self, path: &[&str]) -> String {
        match self.model.property(self.hud(path), "Text") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        }
    }
    fn playing_sound(&self, name: &str) -> bool {
        self.model.property(self.workspace(name), "Playing") == Some(&Value::Bool(true))
    }
    fn teleport(&mut self, p: [f32; 3]) {
        let root = self.play.root(&self.model).expect("character");
        self.model
            .set_property(root, "Position", Value::Vector3(p))
            .expect("position");
        self.step(3);
    }
    fn position(&self, name: &str) -> [f32; 3] {
        gui::vector(&self.model, self.workspace(name), "Position")
    }
    fn panel_shown(&self) -> bool {
        gui::flag(&self.model, self.hud(&["Panel"]), "Visible", true)
    }
    /// A real press and release on the restart button through the shared GUI input path.
    fn click_play_again(&mut self) {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
        self.play.set_screen([1280., 720.]);
        let button = self.hud(&["Panel", "PlayAgain"]);
        let layers = purna_hud::layers(&self.model, Camera::default(), view, |_, _, _| None);
        let rect = purna_hud::screen_rect(&layers, button).expect("button is laid out");
        let picks = purna_hud::picks(&self.model, &layers, Some(rect.center()));
        let click = Buttons {
            inside: true,
            pressed: true,
            released: true,
            ..Default::default()
        };
        self.pointer
            .update(&mut self.play, &mut self.model, &picks, click);
        self.step(3);
    }
}

#[test]
fn coin_run_is_won_lost_and_restarted() {
    if purna_script::find_wasi_sdk().is_none() {
        assert!(
            std::env::var_os("PURNA_REQUIRE_WASI").is_none(),
            "wasi-sdk required"
        );
        eprintln!("SKIPPED coin_run: wasi-sdk not found");
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/coin_run");
    for file in ["coin.wav", "hurt.wav", "win.wav"] {
        assert!(dir.join(file).is_file(), "{file}");
    }
    let mut model = purna_core::games::from_cpp_dir(&dir).expect("load example");
    let play = Play::start(&mut model, Mode::Test).expect("play");
    let mut g = Game {
        model,
        play,
        pointer: Default::default(),
    };
    g.step(5);
    assert_eq!(g.text(&["Counter"]), "Coins 0 / 5    Lives 3");
    assert!(!g.panel_shown());

    // Collect every coin: touch, score, sound, GUI, then the win screen.
    for i in 1..=5 {
        let coin = format!("Coin{i}");
        g.teleport(g.position(&coin));
        assert_eq!(g.state("Score"), Value::Number(i.into()), "{coin}");
        assert!(g.playing_sound("CoinSound"));
        assert!(!gui::flag(&g.model, g.workspace(&coin), "Visible", true));
    }
    assert_eq!(g.state("Status"), Value::Text("won".into()));
    assert!(g.playing_sound("WinSound"));
    assert_eq!(g.text(&["Panel", "Message"]), "You win!");
    assert!(g.panel_shown());

    g.click_play_again();
    assert_eq!(g.state("Status"), Value::Text("playing".into()));
    assert_eq!(g.state("Score"), Value::Number(0.));
    assert_eq!(g.text(&["Counter"]), "Coins 0 / 5    Lives 3");
    assert!(!g.panel_shown());
    assert!(gui::flag(&g.model, g.workspace("Coin1"), "Visible", true));

    // The chaser moves toward the player once the grace period is over.
    let before = g.position("Enemy");
    g.step(150);
    let after = g.position("Enemy");
    assert!(after[2] > before[2] + 1., "{before:?} -> {after:?}");

    // Three catches lose the game; each earlier one sends everyone home.
    for left in (0..3).rev() {
        g.step(120);
        let [x, y, z] = g.position("Enemy");
        g.teleport([x, y, z]);
        assert_eq!(g.state("Lives"), Value::Number(left.into()));
        assert!(g.playing_sound("HurtSound"));
    }
    assert_eq!(g.state("Status"), Value::Text("lost".into()));
    assert_eq!(g.text(&["Panel", "Message"]), "Caught!");

    g.click_play_again();
    assert_eq!(g.state("Status"), Value::Text("playing".into()));
    assert_eq!(g.state("Lives"), Value::Number(3.));
}
