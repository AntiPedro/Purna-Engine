//! Walkable-surface pathfinding over anchored parts and terrain.
//!
//! Cells are sampled from the live collision world while A* expands them, so a path always
//! reflects the obstacles of the moment and there is no baked mesh to rebuild.
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Size and abilities of the walker, in studs and radians.
#[derive(Clone, Copy, Debug)]
pub struct Agent {
    pub radius: f32,
    pub height: f32,
    /// Highest ledge it walks up.
    pub step: f32,
    /// Highest ledge it jumps onto; zero keeps paths walkable without jumping.
    pub jump: f32,
    /// Highest ledge it walks off.
    pub drop: f32,
    pub max_slope: f32,
}
impl Default for Agent {
    fn default() -> Self {
        Self {
            radius: 1.,
            height: 5.,
            step: 1.,
            jump: 0.,
            drop: 8.,
            max_slope: 45f32.to_radians(),
        }
    }
}
/// Cells a search may expand: at least `BUDGET`, more for distant goals up to `MAX_BUDGET`.
const BUDGET: usize = 20_000;
const MAX_BUDGET: usize = 100_000;
/// Grid x, grid z and height in half studs.
type Node = (i32, i32, i32);

impl World {
    /// Height of the walkable surface in this column between `top` and `bottom`, if an agent
    /// fits standing on it.
    fn floor(
        &self,
        x: f32,
        z: f32,
        (top, bottom): (f32, f32),
        agent: &Agent,
        ignore: &BTreeSet<InstanceId>,
    ) -> Option<f32> {
        let accept = |h: ColliderHandle, _: &Collider| !ignore.contains(&self.ids[&h]);
        let filter = QueryFilter::only_fixed()
            .exclude_sensors()
            .predicate(&accept);
        let ray = Ray::new(Vector::new(x, top, z), Vector::NEG_Y);
        let (_, hit) = self
            .sim
            .cast_ray_and_get_normal(&ray, top - bottom, true, filter)?;
        // Starting inside a solid means the column is a wall here.
        if hit.time_of_impact < 1e-3 || hit.normal.y < agent.max_slope.cos() - 1e-3 {
            return None;
        }
        let ground = top - hit.time_of_impact;
        self.clear(x, z, ground, agent, ignore).then_some(ground)
    }

    /// Whether an agent fits above `ground` in this column.
    fn clear(
        &self,
        x: f32,
        z: f32,
        ground: f32,
        agent: &Agent,
        ignore: &BTreeSet<InstanceId>,
    ) -> bool {
        let accept = |h: ColliderHandle, _: &Collider| !ignore.contains(&self.ids[&h]);
        let filter = QueryFilter::only_fixed()
            .exclude_sensors()
            .predicate(&accept);
        let half = ((agent.height - agent.step) * 0.5).max(0.1);
        let body = Cuboid::new(Vector::new(agent.radius, half, agent.radius));
        let at = Pose::from_translation(Vector::new(x, ground + agent.step + half, z));
        let hit = self.sim.intersect_shape(at, &body, filter).next();
        hit.is_none()
    }

    /// Floor points from `start` to `goal` (both may be above the ground). Empty when there is
    /// no route. Unanchored and non-colliding parts are not obstacles.
    pub fn find_path(
        &self,
        start: [f32; 3],
        goal: [f32; 3],
        agent: &Agent,
        ignore: &BTreeSet<InstanceId>,
    ) -> Vec<[f32; 3]> {
        let cell = agent.radius.clamp(0.5, 8.);
        if !start
            .iter()
            .chain(&goal)
            .all(|n| n.is_finite() && n.abs() < 1e6)
        {
            return vec![];
        }
        let under = |p: [f32; 3]| {
            let bounds = (p[1] + 0.1, p[1] - 50.);
            self.floor(p[0], p[2], bounds, agent, ignore)
        };
        let grid = |v: f32| (v / cell).round() as i32;
        let level = |y: f32| (y * 2.).round() as i32;
        let (Some(start_y), Some(goal_y)) = (under(start), under(goal)) else {
            return vec![];
        };
        let first: Node = (grid(start[0]), grid(start[2]), level(start_y));
        let target = (grid(goal[0]), grid(goal[2]));
        let estimate = |x: i32, z: i32| {
            let (dx, dz) = ((x - target.0).abs() as f32, (z - target.1).abs() as f32);
            (dx.max(dz) + 0.414 * dx.min(dz)) * cell
        };
        let mut open = BinaryHeap::new();
        // Node -> (cost, parent, floor height).
        let mut seen: HashMap<Node, (f32, Node, f32)> = HashMap::new();
        let mut floors: HashMap<Node, Option<f32>> = HashMap::new();
        seen.insert(first, (0., first, start_y));
        open.push(Reverse((0u64, first, 0u32)));
        // A long route around obstacles covers far more ground than a short one.
        let distance = estimate(first.0, first.1) / cell;
        let budget = ((distance * 400.) as usize).clamp(BUDGET, MAX_BUDGET);
        let mut expanded = 0;
        while let Some(Reverse((_, node, queued))) = open.pop() {
            let (cost, _, y) = seen[&node];
            if cost.to_bits() != queued {
                continue;
            }
            let near = (node.0 - target.0).abs() <= 1 && (node.1 - target.1).abs() <= 1;
            if near && (y - goal_y).abs() <= agent.step + 0.5 {
                let mut path = vec![[goal[0], goal_y, goal[2]]];
                let mut at = node;
                while at != first {
                    let (_, parent, y) = seen[&at];
                    path.push([at.0 as f32 * cell, y, at.1 as f32 * cell]);
                    // A level gap needs an apex or straightening would erase the jump.
                    let rise = (y - seen[&parent].2).abs();
                    if rise <= agent.step
                        && ((at.0 - parent.0).abs() > 1 || (at.1 - parent.1).abs() > 1)
                    {
                        path.push([
                            (at.0 + parent.0) as f32 * cell * 0.5,
                            y.max(seen[&parent].2) + agent.jump.min(2.),
                            (at.1 + parent.1) as f32 * cell * 0.5,
                        ]);
                    }
                    at = parent;
                }
                path.push([start[0], start_y, start[2]]);
                path.reverse();
                return straighten(path);
            }
            expanded += 1;
            if expanded > budget {
                break;
            }
            let mut step_to = |dx: i32, dz: i32| -> Option<(Node, f32)> {
                let (x, z) = (node.0 + dx, node.1 + dz);
                let ground = *floors.entry((x, z, node.2)).or_insert_with(|| {
                    let bounds = (y + agent.step.max(agent.jump) + 0.1, y - agent.drop);
                    self.floor(x as f32 * cell, z as f32 * cell, bounds, agent, ignore)
                });
                ground.map(|g| ((x, z, level(g)), g))
            };
            let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| step_to(x, z));
            let mut next: Vec<(Node, f32, f32)> =
                sides.iter().flatten().map(|&(n, g)| (n, g, cell)).collect();
            for (dx, dz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                // No cutting corners: both straight neighbours must be open.
                if sides[usize::from(dx < 0)].is_some() && sides[2 + usize::from(dz < 0)].is_some()
                {
                    if let Some((n, g)) = step_to(dx, dz) {
                        next.push((n, g, cell * 1.414));
                    }
                }
            }
            // The cells beside a ledge are too tight to stand in, so a jump spans them.
            if agent.jump > 0. {
                for (side, (dx, dz)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().enumerate() {
                    if sides[side].is_some() {
                        continue;
                    }
                    for k in 2..=3 {
                        let Some((n, g)) = step_to(dx * k, dz * k) else {
                            continue;
                        };
                        // A level jump is allowed only over an empty gap, never through a wall.
                        let top = g.max(y);
                        let open = (1..k).all(|i| {
                            let (x, z) = (node.0 + dx * i, node.1 + dz * i);
                            self.clear(x as f32 * cell, z as f32 * cell, top, agent, ignore)
                        });
                        let ledge = (g - y).abs() > agent.step;
                        let gap = !ledge
                            && agent.jump >= 1.
                            && cell * k as f32 <= 4.
                            && (1..k).all(|i| {
                                let x = (node.0 + dx * i) as f32 * cell;
                                let z = (node.1 + dz * i) as f32 * cell;
                                self.clear(x, z, top + agent.jump.min(2.), agent, ignore)
                            });
                        if (ledge || gap) && open {
                            next.push((n, g, cell * k as f32));
                            break;
                        }
                    }
                }
            }
            for (n, g, length) in next {
                // Prefer walking around over jumping when the detour is short.
                let hop = if g - y > agent.step + 0.01 || length > cell * 1.5 {
                    cell * 2.
                } else {
                    0.
                };
                let total = cost + length + (g - y).abs() + hop;
                if seen.get(&n).is_none_or(|old| total < old.0 - 1e-4) {
                    seen.insert(n, (total, node, g));
                    let priority = ((total + estimate(n.0, n.1)) * 1000.) as u64;
                    open.push(Reverse((priority, n, total.to_bits())));
                }
            }
        }
        vec![]
    }

    /// Whether `target` is within `range` and the `fov` cone (radians) of `eye` looking along
    /// `look`, with nothing solid in between.
    pub fn line_of_sight(
        &self,
        eye: [f32; 3],
        look: [f32; 3],
        target: [f32; 3],
        (range, fov): (f32, f32),
        ignore: &BTreeSet<InstanceId>,
    ) -> bool {
        let to = Vector::from_array(target) - Vector::from_array(eye);
        let distance = to.length();
        if !distance.is_finite() || distance > range {
            return false;
        }
        if distance < 1e-3 {
            return true;
        }
        let facing = Vector::from_array(look)
            .normalize_or_zero()
            .dot(to / distance);
        if facing < (fov.clamp(0., std::f32::consts::TAU) * 0.5).cos() - 1e-4 {
            return false;
        }
        let accept = |h: ColliderHandle, _: &Collider| !ignore.contains(&self.ids[&h]);
        let filter = QueryFilter::default().exclude_sensors().predicate(&accept);
        let ray = Ray::new(Vector::from_array(eye), to / distance);
        self.sim.cast_ray(&ray, distance, true, filter).is_none()
    }
}

/// Drop points that lie on a straight line between their neighbours.
fn straighten(path: Vec<[f32; 3]>) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = Vec::with_capacity(path.len());
    for (i, &p) in path.iter().enumerate() {
        let straight = match (out.last(), path.get(i + 1)) {
            (Some(&a), Some(&b)) => {
                let (a, p, b) = (
                    Vector::from_array(a),
                    Vector::from_array(p),
                    Vector::from_array(b),
                );
                (p - a).normalize_or_zero().dot((b - p).normalize_or_zero()) > 0.999
            }
            _ => false,
        };
        if !straight {
            out.push(p);
        }
    }
    out
}
