//! Invalidate sun maps independently when their snapped light matrices move.
use glam::Mat4;

pub(super) struct State {
    pub revision: u64,
    pub cascades: [Mat4; 4],
    pub enabled: bool,
    pub streaming: bool,
    pub levels: Vec<u8>,
}
impl State {
    pub(super) fn dirty(&self, previous: Option<&Self>, posed: bool) -> [bool; 4] {
        let Some(prev) = previous else {
            return [true; 4];
        };
        if posed
            || self.revision != prev.revision
            || self.enabled != prev.enabled
            || self.streaming != prev.streaming
            || self.levels != prev.levels
        {
            return [true; 4];
        }
        std::array::from_fn(|i| self.cascades[i] != prev.cascades[i])
    }
}

#[test]
fn cascade_motion_only_redraws_changed_maps() {
    let state = || State {
        revision: 1,
        cascades: [Mat4::IDENTITY; 4],
        enabled: true,
        streaming: false,
        levels: vec![0],
    };
    let before = state();
    let mut next = state();
    assert_eq!(next.dirty(Some(&before), false), [false; 4]);
    next.cascades[2] = Mat4::from_translation(glam::Vec3::X);
    assert_eq!(
        next.dirty(Some(&before), false),
        [false, false, true, false]
    );
    assert_eq!(next.dirty(Some(&before), true), [true; 4]);
    next.levels[0] = 1;
    assert_eq!(next.dirty(Some(&before), false), [true; 4]);
}
