//! Ordered entity queries for gameplay and effect systems. Cache membership
//! only. Scripts can still change component values during the same tick.
use super::{descendants, DataModel, Id, C};
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Query {
    tree: u64,
    rows: Arc<[Id]>,
}

impl Query {
    // Each query has a fixed root and component filter. Neither domain includes plain Parts.
    fn collect(&mut self, d: &DataModel, root: Id, accept: fn(C) -> bool) -> Arc<[Id]> {
        if self.tree != d.tree_revision() && !d.only_part_appends_since(self.tree) {
            let ids = descendants(d, root, true);
            let matches = |&id: &Id| d.class(id).is_some_and(accept);
            let selected: Vec<_> = if ids.len() >= 2048 {
                ids.into_par_iter()
                    .with_min_len(512)
                    .filter(matches)
                    .collect()
            } else {
                ids.into_iter().filter(matches).collect()
            };
            self.rows = selected.into();
        }
        self.tree = d.tree_revision();
        self.rows.clone()
    }

    pub fn effects(&mut self, d: &DataModel) -> Arc<[Id]> {
        self.collect(d, d.root(), |class| {
            matches!(
                class,
                C::CurveAnimation
                    | C::KeyframeSequence
                    | C::Explosion
                    | C::BodyColors
                    | C::Sound
                    | C::ParticleEmitter
                    | C::Fire
                    | C::Smoke
                    | C::Sparkles
            )
        })
    }
    pub fn gameplay(&mut self, d: &DataModel) -> Arc<[Id]> {
        self.collect(d, d.service(C::Workspace), |class| {
            matches!(
                class,
                C::ProximityPrompt | C::Accessory | C::Tool | C::Seat | C::VehicleSeat
            )
        })
    }
}

#[test]
fn cached_domains_follow_reparent_delete_and_append() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let mut effects = Query::default();
    let mut gameplay = Query::default();
    let part = d.create(C::Part, ws).unwrap();
    let sound = d.create(C::Sound, part).unwrap();
    let seat = d.create(C::Seat, ws).unwrap();
    let first = effects.effects(&d);
    assert!(first.contains(&sound));
    assert!(gameplay.gameplay(&d).contains(&seat));
    for _ in 0..2100 {
        d.create(C::Part, ws).unwrap();
    }
    assert!(Arc::ptr_eq(&first, &effects.effects(&d)));
    d.reparent(seat, d.service(C::ReplicatedStorage)).unwrap();
    assert!(!gameplay.gameplay(&d).contains(&seat));
    d.destroy(part).unwrap();
    assert!(!effects.effects(&d).contains(&sound));
}
