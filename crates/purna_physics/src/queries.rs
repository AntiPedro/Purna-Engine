use super::*;
use rapier3d::parry::query::ShapeCastOptions;

pub enum Volume {
    Sphere([f32; 3], f32),
    Block([f32; 3], [f32; 4], [f32; 3]),
    Part(InstanceId),
}
#[derive(Default)]
pub struct Search {
    pub group: String,
    pub include: bool,
    pub selected: BTreeSet<InstanceId>,
    pub respect_collide: bool,
    pub limit: usize,
}
impl World {
    /// Between solver ticks, reuse the live tree if every visible change is
    /// an appended block outside the ray segment. Fall back on ambiguity.
    pub fn ray_tree_valid(
        &self,
        d: &DataModel,
        origin: [f32; 3],
        direction: [f32; 3],
        search: &Search,
    ) -> bool {
        if self.cursor == 0
            || !self.frozen.is_empty()
            || self.admission_pending
            || !d.only_part_appends_since(self.hierarchy)
        {
            return false;
        }
        let Some(mut changes) = d.changed_since(self.cursor) else {
            return false;
        };
        let Some(added) = d
            .children(d.service(C::Workspace))
            .get(self.workspace_len..)
        else {
            return false;
        };
        changes.extend(added);
        let start = Vector::from_array(origin);
        let delta = Vector::from_array(direction);
        if !start.is_finite() || !delta.is_finite() {
            return false;
        }
        let lo = start.min(start + delta);
        let hi = start.max(start + delta);
        changes.into_iter().all(|id| {
            let Some(class) = d.class(id) else {
                return false;
            };
            if class == C::Terrain {
                return false;
            }
            if !class.is_base_part() || search.selected.contains(&id) != search.include {
                return true;
            }
            if class != C::Part
                || self.links.contains_key(&id)
                || !added.contains(&id)
                || d.geometry(id).is_some()
                || matches!(d.property(id,"Shape"),Some(Value::Enum(k)) if *k!=0)
            {
                return false;
            }
            // A sphere encloses the block even when rotated.
            let center = Vector::from_array(vector(d, id, "Position"));
            let radius = Vector::from_array(vector(d, id, "Size").map(|s| s.clamp(0.01, 1e5)))
                .length()
                * 0.5;
            center.is_finite() && center.distance(center.clamp(lo, hi)) > radius + 0.001
        })
    }

    fn volume(&self, v: Volume) -> Option<(Pose, SharedShape, Option<InstanceId>)> {
        let (pose, shape, skip) = match v {
            Volume::Sphere(p, r) if r.is_finite() && r > 0. => {
                (Pose::from_translation(p.into()), SharedShape::ball(r), None)
            }
            Volume::Block(p, q, s) => {
                let half = Vector::from_array(s) * 0.5;
                let rot = Rotation::from_array(q);
                if !half.is_finite() || half.min_element() <= 0. || !rot.is_normalized() {
                    return None;
                }
                (
                    Pose::from_parts(p.into(), rot),
                    SharedShape::cuboid(half.x, half.y, half.z),
                    None,
                )
            }
            Volume::Part(id) => {
                let c = &self.sim.colliders[self.links.get(&id)?.col];
                (*c.position(), c.shared_shape().clone(), Some(id))
            }
            _ => return None,
        };
        pose.translation.is_finite().then_some((pose, shape, skip))
    }
    pub(super) fn accepts(&self, h: ColliderHandle, c: &Collider, search: &Search) -> bool {
        let id = self.ids[&h];
        let visible = if search.respect_collide {
            !c.is_sensor()
        } else {
            self.links[&id].query
        };
        visible && search.selected.contains(&id) == search.include
    }
    pub fn find_parts(&self, v: Volume, search: &Search) -> Vec<InstanceId> {
        let Some((pose, shape, skip)) = self.volume(v) else {
            return vec![];
        };
        let accept = |h, c: &Collider| Some(self.ids[&h]) != skip && self.accepts(h, c, search);
        let filter = QueryFilter::default()
            .groups(self.groups.filter(&search.group))
            .predicate(&accept);
        let mut ids: Vec<_> = self
            .sim
            .intersect_shape(pose, shape.as_ref(), filter)
            .map(|(h, _)| self.ids[&h])
            .collect();
        ids.sort_unstable();
        if search.limit > 0 {
            ids.truncate(search.limit);
        }
        ids
    }
    pub fn cast(&self, v: Volume, direction: [f32; 3], search: &Search) -> Option<Hit> {
        let (pose, shape, skip) = self.volume(v)?;
        let dir = Vector::from_array(direction);
        let unit = dir.try_normalize()?;
        let accept = |h, c: &Collider| {
            Some(self.ids[&h]) != skip
                && self.accepts(h, c, search)
                && !rapier3d::parry::query::intersection_test(
                    &pose,
                    shape.as_ref(),
                    c.position(),
                    c.shape(),
                )
                .is_ok_and(|hit| hit.intersecting)
        };
        let filter = QueryFilter::default()
            .groups(self.groups.filter(&search.group))
            .predicate(&accept);
        let (h, hit) = self.sim.cast_shape(
            &pose,
            unit,
            shape.as_ref(),
            ShapeCastOptions::with_max_time_of_impact(dir.length()),
            filter,
        )?;
        Some(Hit {
            part: self.ids[&h],
            position: hit.witness1.to_array(),
            normal: hit.normal1.to_array(),
            distance: hit.time_of_impact,
        })
    }
    pub fn part_mass(&self, id: InstanceId) -> Option<f32> {
        Some(self.sim.colliders[self.links.get(&id)?.col].mass())
    }
    pub fn point_velocity(&self, id: InstanceId, point: [f32; 3]) -> Option<[f32; 3]> {
        Some(
            self.sim.bodies[self.links.get(&id)?.body]
                .velocity_at_point(point.into())
                .to_array(),
        )
    }
}

impl World {
    /// Apply a velocity change in the script query world, then pass it to Play via the model.
    pub fn impulse(
        &mut self,
        d: &mut DataModel,
        id: InstanceId,
        j: [f32; 3],
        at: Option<[f32; 3]>,
        angular: bool,
    ) -> Result<(), &'static str> {
        let j = Vector::from_array(j);
        let point = at.map(Vector::from_array);
        if !j.is_finite() || point.is_some_and(|p| !p.is_finite()) {
            return Err("expected finite impulse and position");
        }
        if d.locked(id) {
            return Err("read-only");
        }
        self.refresh_queries(d);
        let l = self
            .links
            .get(&id)
            .ok_or("expected BasePart in Workspace")?;
        let rb = &mut self.sim.bodies[l.body];
        if !rb.is_dynamic() {
            return Ok(());
        }
        rb.recompute_mass_properties_from_colliders(&self.sim.colliders);
        let mut result = rb.clone();
        if angular {
            result.apply_torque_impulse(j, true)
        } else if let Some(p) = point {
            result.apply_impulse_at_point(j, p, true)
        } else {
            result.apply_impulse(j, true)
        }
        if !result.linvel().is_finite() || !result.angvel().is_finite() {
            return Err("impulse overflow");
        }
        for (key, v) in [(KEYS[2], result.linvel()), (KEYS[3], result.angvel())] {
            d.set_property(id, key, Value::Vector3(v.to_array()))
                .map_err(|_| "invalid velocity")?;
        }
        Ok(())
    }
}
