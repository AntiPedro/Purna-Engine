//! Collider components indexed by Rapier slot. Check generations on every lookup
//! because a despawn and a spawn can reuse the same slot in a single step.
use super::{ColliderHandle, InstanceId};

#[derive(Clone, Copy)]
pub(super) struct Contact {
    pub id: InstanceId,
    pub touch: bool,
    pub break_impulse: f32,
}

#[derive(Default)]
pub(super) struct Colliders(Vec<Option<(u32, Contact)>>);

impl Colliders {
    pub fn has_breakable(&self) -> bool {
        self.0
            .iter()
            .flatten()
            .any(|(_, row)| row.break_impulse > 0.)
    }
    pub fn set(&mut self, h: ColliderHandle, value: Contact) {
        let (i, generation) = h.into_raw_parts();
        let i = i as usize;
        if i >= self.0.len() {
            self.0.resize(i + 1, None);
        }
        self.0[i] = Some((generation, value));
    }
    pub fn contact(&self, h: ColliderHandle) -> Option<&Contact> {
        let (i, generation) = h.into_raw_parts();
        let (stored, data) = self.0.get(i as usize)?.as_ref()?;
        (*stored == generation).then_some(data)
    }
    pub fn get(&self, h: &ColliderHandle) -> Option<&InstanceId> {
        self.contact(*h).map(|row| &row.id)
    }
    pub fn remove(&mut self, h: &ColliderHandle) {
        if self.contact(*h).is_some() {
            self.0[h.into_raw_parts().0 as usize] = None;
        }
    }
}
impl std::ops::Index<&ColliderHandle> for Colliders {
    type Output = InstanceId;
    fn index(&self, h: &ColliderHandle) -> &InstanceId {
        self.get(h).expect("live simulation collider has an entity")
    }
}

#[test]
fn stale_handles_cannot_read_or_remove_replacements() {
    let model = purna_core::DataModel::new();
    let mut index = Colliders::default();
    let old = ColliderHandle::from_raw_parts(12, 1);
    let new = ColliderHandle::from_raw_parts(12, 2);
    let id = model.root();
    index.set(
        old,
        Contact {
            id,
            touch: true,
            break_impulse: 2.,
        },
    );
    index.remove(&old);
    assert!(index.get(&old).is_none());
    index.set(
        new,
        Contact {
            id,
            touch: false,
            break_impulse: 0.,
        },
    );
    index.remove(&old);
    assert!(index.get(&old).is_none());
    assert!(!index.contact(new).unwrap().touch);
    assert_eq!(index[&new], id);
}
