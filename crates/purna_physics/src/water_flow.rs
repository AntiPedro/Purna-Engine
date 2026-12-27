//! Flat pools and bounded, conservative terrain flow.
use super::*;
use purna_core::water::FlowGrid;
pub(super) struct Pool {
    origin: Vector,
    half: Vector,
    last: (Vector, Vector),
}
impl World {
    pub(super) fn spread_water(&mut self, d: &mut DataModel, dt: f32) -> bool {
        let start = std::time::Instant::now();
        let mut changed = false;
        let mut flows = std::mem::take(&mut d.water.flows);
        let before = flows.len();
        flows.retain(|id, _| {
            self.water_ids.contains(id)
                && purna_core::gui::flag(d, *id, "TerrainFlow", false)
                && vector(d, *id, "Rotation") == [0.; 3]
                && self.links[id].key.fixed
        });
        let mut dirty = before != flows.len();
        for &id in &self.water_ids {
            let rate = purna_core::gui::number(d, id, "SpreadSpeed", 2.).clamp(0., 50.);
            let limit = purna_core::gui::number(d, id, "SpreadDistance", 3.).clamp(0., 256.);
            if purna_core::gui::flag(d, id, "TerrainFlow", false) {
                self.spread.remove(&id);
                let source = (vector(d, id, "Position"), vector(d, id, "Size"), limit);
                if flows.get(&id).is_some_and(|g| g.source != source) {
                    flows.remove(&id);
                    dirty = true;
                }
                if limit > 0.
                    && source.1.iter().all(|s| *s >= 0.06)
                    && vector(d, id, "Rotation") == [0.; 3]
                    && self.links[&id].key.fixed
                {
                    let grid = flows.entry(id).or_insert_with(|| {
                        dirty = true;
                        new_grid(source)
                    });
                    grid.refresh -= dt;
                    if grid.refresh <= 0. {
                        self.sample_ground(grid);
                        grid.refresh = 0.5;
                        dirty = true;
                    }
                    grid.elapsed += dt;
                    let step = 1. / 30.;
                    while grid.elapsed >= step {
                        grid.elapsed -= step;
                        if rate > 0.
                            || !grid.falls.is_empty()
                            || grid.foam.iter().any(|v| *v > 0.001)
                        {
                            transport(grid, rate * step);
                            dirty = true;
                        }
                    }
                }
                continue;
            }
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
        d.water.flows = flows;
        d.water.flow_ms = start.elapsed().as_secs_f64() * 1000.;
        if dirty {
            d.water.flow_revision = d.water.flow_revision.wrapping_add(1);
        }
        changed
    }
}

impl World {
    fn sample_ground(&self, g: &mut FlowGrid) {
        let ([_, y, _], size, _) = g.source;
        let ceiling = y + size[1] * 0.5 + 1.;
        let [dx, dz] = g.step;
        let [ox, oz] = g.origin;
        let xmax = ox + dx * g.width as f32;
        let zmax = oz + dz * (g.depth.len() / g.width) as f32;
        let solids: Vec<_> = self
            .links
            .values()
            .filter(|l| l.key.fixed)
            .map(|l| &self.sim.colliders[l.col])
            .filter(|c| !c.is_sensor())
            .filter_map(|c| {
                let b = c.compute_aabb();
                (b.maxs.x >= ox
                    && b.mins.x <= xmax
                    && b.maxs.z >= oz
                    && b.mins.z <= zmax
                    && b.mins.y < ceiling)
                    .then_some((b, c))
            })
            .collect();
        let height = |x, z| {
            let ray = Ray::new(Vector::new(x, ceiling, z), -Vector::Y);
            let mut hit = None;
            for (b, c) in &solids {
                if x < b.mins.x || x > b.maxs.x || z < b.mins.z || z > b.maxs.z {
                    continue;
                }
                if let Some(t) = c
                    .shape()
                    .cast_ray(c.position(), &ray, hit.unwrap_or(2048.), true)
                {
                    hit = Some(t);
                }
            }
            hit.map_or(f32::INFINITY, |t| ceiling - t)
        };
        for i in 0..g.depth.len() {
            let x = ox + (i % g.width) as f32 * dx + 0.5 * dx;
            let z = oz + (i / g.width) as f32 * dz + 0.5 * dz;
            let h = height(x, z);
            g.bed[i] = if h.is_finite() {
                h
            } else if g.depth[i] > 0. {
                g.bed[i]
            } else {
                h
            };
            g.sill[i] = [height(x + dx * 0.5, z), height(x, z + dz * 0.5)];
        }
    }
}
fn new_grid(source: ([f32; 3], [f32; 3], f32)) -> FlowGrid {
    let ([x, y, z], [w, h, l], limit) = source;
    let span = [w + 2. * limit, l + 2. * limit];
    let [width, rows] = span.map(|v| v.ceil().clamp(4., 64.) as usize);
    let step = [span[0] / width as f32, span[1] / rows as f32];
    let origin = [x - span[0] * 0.5, z - span[1] * 0.5];
    let count = width * rows;
    let mut depth = vec![0.; count];
    // Fractional coverage keeps the volume exact even for a sub-cell source.
    for (i, d) in depth.iter_mut().enumerate() {
        let overlap = |k: usize, axis: usize, size: f32| {
            let a = k as f32 * step[axis] - limit;
            ((a + step[axis]).min(size) - a.max(0.)).max(0.) / step[axis]
        };
        *d = h * overlap(i % width, 0, w) * overlap(i / width, 1, l);
    }
    FlowGrid {
        falls: vec![],
        foam: vec![0.; count],
        source,
        origin,
        width,
        step,
        depth,
        bed: vec![y - h * 0.5; count],
        velocity: vec![[0.; 2]; count],
        sill: vec![[0.; 2]; count],
        elapsed: 0.,
        refresh: 0.,
    }
}
/// Fluxes read a frozen surface. At most a quarter of a column leaves per
/// face, including when all four neighbours are dry and lower.
fn transport(g: &mut FlowGrid, distance: f32) {
    let mut delta = vec![0.; g.depth.len()];
    for foam in &mut g.foam {
        *foam *= 0.91;
    }
    g.falls.retain_mut(|f| {
        f.age += 1. / 30.;
        if f.y(f.age) > g.bed[f.to] + g.depth[f.to] {
            return true;
        }
        delta[f.to] += f.depth;
        g.foam[f.to] = (g.foam[f.to] + f.depth * f.age * 15.).min(1.);
        false
    });
    for v in &mut g.velocity {
        for a in v {
            *a *= 0.7;
        }
    }
    for i in 0..g.depth.len() {
        for (axis, j) in [i + 1, i + g.width].into_iter().enumerate() {
            if j >= g.depth.len()
                || (axis == 0 && j.is_multiple_of(g.width))
                || (g.depth[i] == 0. && g.depth[j] == 0.)
            {
                continue;
            }
            let level = |k: usize| g.bed[k] + g.depth[k];
            let (a, b, sign) = if level(i) > level(j) {
                (i, j, 1.)
            } else {
                (j, i, -1.)
            };
            if g.depth[a] <= 0. {
                continue;
            }
            let head = level(a) - level(b).max(g.sill[i][axis]);
            if head <= 0. {
                continue;
            }
            let amount = head.min(g.depth[a]) * (distance / g.step[axis]).min(0.25);
            delta[a] -= amount;
            if g.bed[a] - level(b) > 2. * g.step[axis] && amount > 0.00001 {
                g.falls.push(purna_core::water::Fall {
                    from: a,
                    to: b,
                    start: level(a),
                    depth: amount,
                    age: 0.,
                });
            } else {
                delta[b] += amount;
            }
            let speed = sign * amount * 30. * g.step[axis] / g.depth[a].max(0.03);
            for k in [a, b] {
                g.velocity[k][axis] += 0.15 * speed;
            }
        }
    }
    for (d, v) in g.depth.iter_mut().zip(delta) {
        *d = (*d + v).max(0.);
    }
}

#[test]
fn waterfall_takes_time_to_land_and_conserves_airborne_volume() {
    let mut g = new_grid(([0., 7., 0.], [2., 2., 2.], 1.));
    g.depth.fill(0.);
    g.bed.fill(0.);
    g.depth[0] = 1.;
    g.bed[0] = 6.;
    g.sill[0] = [6., 10.];
    transport(&mut g, 0.25);
    assert_eq!(g.depth[1], 0.);
    assert_eq!(g.falls.len(), 1);
    for _ in 0..14 {
        transport(&mut g, 0.25);
        assert!((g.volume() - 1.).abs() < 0.0001);
    }
    assert!(g.depth[1] > 0. && g.foam[1] > 0.);
}
