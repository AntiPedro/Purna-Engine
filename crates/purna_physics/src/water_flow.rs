//! Volume-preserving shallow spread on one flat support, bounded by solid walls.
use super::*;
pub(super) struct Pool {
    origin: Vector,
    half: Vector,
    last: (Vector, Vector),
}
impl World {
    pub(super) fn spread_water(&mut self, d: &mut DataModel, dt: f32) -> bool {
        let mut changed = false;
        for &id in &self.water_ids {
            let rate = purna_core::gui::number(d, id, "SpreadSpeed", 2.).clamp(0., 50.);
            let limit = purna_core::gui::number(d, id, "SpreadDistance", 3.).clamp(0., 256.);
            if rate == 0.
                || limit == 0.
                || vector(d, id, "Rotation") != [0.; 3]
                || !self.links[&id].key.fixed
            {
                continue;
            }
            let pos = Vector::from_array(vector(d, id, "Position"));
            let size = Vector::from_array(vector(d, id, "Size"));
            let half = size * 0.5;
            if half.min_element() < 0.03 {
                continue;
            }
            let state = self.spread.entry(id).or_insert(Pool {
                origin: pos,
                half,
                last: (pos, size),
            });
            if state.last != (pos, size) {
                *state = Pool {
                    origin: pos,
                    half,
                    last: (pos, size),
                };
            }
            let bottom = pos.y - half.y;
            let mut lo = pos - half;
            let mut hi = pos + half;
            let mut lower = state.origin - state.half - Vector::splat(limit);
            let mut upper = state.origin + state.half + Vector::splat(limit);
            if lo.x <= lower.x + 0.0001
                && lo.z <= lower.z + 0.0001
                && hi.x >= upper.x - 0.0001
                && hi.z >= upper.z - 0.0001
            {
                continue;
            }
            let mut support = None;
            for (&other, l) in &self.links {
                if other == id || !l.key.fixed || self.sim.colliders[l.col].is_sensor() {
                    continue;
                }
                let b = self.sim.colliders[l.col].compute_aabb();
                if (b.maxs.y - bottom).abs() < 0.005
                    && b.mins.x <= lo.x + 0.001
                    && b.maxs.x >= hi.x - 0.001
                    && b.mins.z <= lo.z + 0.001
                    && b.maxs.z >= hi.z - 0.001
                    && vector(d, other, "Rotation") == [0.; 3]
                    && l.key.kind == 0
                    && l.key.mesh.is_none()
                {
                    support = Some(b);
                } else if b.maxs.y > bottom + 0.005 && b.mins.y < hi.y {
                    for (axis, other_axis) in [(0, 2), (2, 0)] {
                        if b.maxs[other_axis] < lo[other_axis] - dt * rate
                            || b.mins[other_axis] > hi[other_axis] + dt * rate
                        {
                            continue;
                        }
                        if b.mins[axis] >= hi[axis] - 0.001 {
                            upper[axis] = upper[axis].min(b.mins[axis]);
                        }
                        if b.maxs[axis] <= lo[axis] + 0.001 {
                            lower[axis] = lower[axis].max(b.maxs[axis]);
                        }
                    }
                }
            }
            let Some(floor) = support else { continue };
            lower = lower.max(floor.mins);
            upper = upper.min(floor.maxs);
            for axis in [0, 2] {
                lo[axis] = (lo[axis] - rate * dt).max(lower[axis]).min(lo[axis]);
                hi[axis] = (hi[axis] + rate * dt).min(upper[axis]).max(hi[axis]);
            }
            let mut extent = hi - lo;
            let volume = 8. * state.half.x * state.half.y * state.half.z;
            extent.y = volume / (extent.x * extent.z);
            if extent.y < 0.1 || (extent - size).abs().max_element() < 0.0001 {
                continue;
            }
            let mut center = (lo + hi) * 0.5;
            center.y = bottom + extent.y * 0.5;
            if d.set_property(id, "Size", Value::Vector3(extent.to_array()))
                .is_ok()
                && d.set_property(id, "Position", Value::Vector3(center.to_array()))
                    .is_ok()
            {
                state.last = (center, extent);
                changed = true;
            }
        }
        changed
    }
}
