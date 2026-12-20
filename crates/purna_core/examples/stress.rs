//! Headless stress test: spawns 6 Parts per frame (the user's Heartbeat script) and measures the
//! per-frame cost of a render-sync style system that only visits *changed* parts.
//! Run: `cargo run --release -p purna_core --example stress`

use std::time::Instant;

use purna_core::engine::app::{App, Update};
use purna_core::engine::ecs::prelude::*;
use purna_core::engine::transform::components::Transform;
use purna_core::world::{spawn_part, Part, PurnaCorePlugin, Services};

#[derive(Resource, Default)]
struct Visited(usize);

/// Parts that were added or changed this frame.
type ChangedParts = Or<(Added<Part>, Changed<Part>, Changed<Transform>)>;

fn heartbeat(mut commands: Commands, services: Res<Services>) {
    let ws = services.workspace.expect("workspace exists");
    for _ in 0..6 {
        spawn_part(&mut commands, ws);
    }
}

/// Stand-in for the renderer sync: touches only added/changed parts.
fn sync(query: Query<(&Part, &Transform), ChangedParts>, mut v: ResMut<Visited>) {
    v.0 += query.iter().count();
}

fn main() {
    let mut app = App::new();
    app.add_plugins(PurnaCorePlugin)
        .init_resource::<Visited>()
        .add_systems(Update, (heartbeat, sync).chain());
    app.update();
    let frames = 5000;
    let mut samples = Vec::new();
    for f in 0..frames {
        let t = Instant::now();
        app.update();
        if f % 500 == 499 {
            samples.push((f + 1, t.elapsed().as_secs_f64() * 1000.0));
        }
    }
    let parts = app.world_mut().query::<&Part>().iter(app.world()).count();
    println!(
        "parts: {parts}, visited by sync: {}",
        app.world().resource::<Visited>().0
    );
    for (f, ms) in samples {
        println!("frame {f:>5}: {ms:.3} ms");
    }
}
