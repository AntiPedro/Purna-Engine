//! `Humanoid:MoveTo` for characters that no player controls. The root part is swept like the
//! player's and the other parts of the model keep their place around it. A blocked walker
//! jumps when `AutoJump` is on.
use super::*;

/// Roblox gives up on a `MoveTo` after eight seconds.
const TIMEOUT: u32 = STEP_HZ as u32 * 8;

pub(super) struct Npc {
    target: [f32; 3],
    steps: u32,
    vertical: f32,
    grounded: bool,
    /// Body types to restore once the walk ends.
    saved: Vec<(InstanceId, RigidBodyType)>,
}

impl World {
    pub(super) fn walk_npcs(&mut self, d: &mut DataModel, player: Option<InstanceId>) {
        let humanoids = &self.humanoids;
        self.npcs.retain(|id, _| humanoids.contains(id));
        for h in self.humanoids.clone() {
            self.walk_npc(d, h, player);
        }
    }

    fn walk_npc(&mut self, d: &mut DataModel, h: InstanceId, player: Option<InstanceId>) {
        let fixed_dt = self.sim.integration_parameters.dt;
        let flag = |d: &DataModel, key| d.property(h, key) == Some(&Value::Bool(true));
        let moving = flag(d, "Moving");
        let jump = flag(d, "Jump");
        if !moving && !jump && !self.npcs.contains_key(&h) {
            return;
        }
        let Some(model) = d.parent(h) else { return };
        if player.and_then(|p| d.parent(p)) == Some(model) || flag(d, "Ragdoll") {
            return;
        }
        let is_part = |d: &DataModel, i| d.class(i).is_some_and(|c| c.is_base_part());
        let root = d
            .child(model, "HumanoidRootPart")
            .filter(|&i| is_part(d, i))
            .or_else(|| d.children(model).iter().copied().find(|&i| is_part(d, i)));
        let Some(root) = root else { return };
        let Some((body, col)) = self.links.get(&root).map(|l| (l.body, l.col)) else {
            return;
        };
        let mut parts = vec![];
        let mut stack = vec![model];
        while let Some(i) = stack.pop() {
            stack.extend(d.children(i));
            if let Some(l) = self.links.get(&i) {
                parts.push((i, l.body, l.col));
            }
        }
        let number = |key: &str, default: f32| match d.property(h, key) {
            Some(Value::Number(n)) if n.is_finite() => n.clamp(0., 10000.) as f32,
            _ => default,
        };
        let (speed, jump_power) = (number("WalkSpeed", 16.), number("JumpPower", 32.));
        let step_height = number("StepHeight", 0.8).min(20.);
        let slope = number("MaxSlopeAngle", 45.).min(89.).to_radians();
        let target = match d.property(h, "MoveTarget") {
            Some(Value::Vector3(t)) if t.iter().all(|n| n.is_finite()) => *t,
            _ => return,
        };
        let auto_jump = d.property(h, "AutoJump") != Some(&Value::Bool(false));

        let sim = &mut self.sim;
        let npc = self.npcs.entry(h).or_insert_with(|| {
            let saved = parts
                .iter()
                .map(|&(id, body, _)| {
                    let rb = &mut sim.bodies[body];
                    let kind = rb.body_type();
                    rb.set_body_type(RigidBodyType::KinematicPositionBased, true);
                    (id, kind)
                })
                .collect();
            Npc {
                target,
                steps: 0,
                vertical: 0.,
                grounded: true,
                saved,
            }
        });
        if npc.target != target {
            npc.target = target;
            npc.steps = 0;
        }
        npc.steps = npc.steps.saturating_add(u32::from(STEP_HZ / self.hz));
        if jump && npc.grounded {
            npc.vertical = jump_power;
        }
        npc.vertical = (npc.vertical - 90. * fixed_dt).max(-125.);

        let pose = *self.sim.bodies[body].position();
        let mut flat = Vector::from_array(target) - pose.translation;
        flat.y = 0.;
        let distance = flat.length();
        let direction = flat.normalize_or_zero();
        let stride = if moving {
            (speed * fixed_dt).min(distance)
        } else {
            0.
        };
        let accept = |c: ColliderHandle, _: &Collider| !parts.iter().any(|p| p.2 == c);
        let filter = QueryFilter::default().exclude_sensors().predicate(&accept);
        let controller = KinematicCharacterController {
            offset: CharacterLength::Absolute(0.008),
            autostep: (step_height > 0.).then_some(CharacterAutostep {
                max_height: CharacterLength::Absolute(step_height),
                min_width: CharacterLength::Absolute(0.2),
                include_dynamic_bodies: false,
            }),
            max_slope_climb_angle: slope,
            min_slope_slide_angle: slope + 0.02,
            // Snapping would pull a fresh jump straight back down.
            snap_to_ground: (npc.vertical <= 0.).then_some(CharacterLength::Absolute(0.3)),
            ..Default::default()
        };
        let movement = controller.move_shape(
            fixed_dt,
            &self.sim.query_pipeline_with_filter(filter),
            self.sim.colliders[col].shape(),
            &pose,
            direction * stride + Vector::Y * npc.vertical * fixed_dt,
            |_| {},
        );
        npc.grounded = movement.grounded;
        let blocked = movement.translation.dot(direction) < stride * 0.4;
        if (npc.grounded && npc.vertical < 0.)
            || (npc.vertical > 0. && movement.translation.y < 1e-4)
        {
            npc.vertical = 0.;
        }
        if auto_jump && npc.grounded && npc.vertical <= 0. && stride > 1e-4 {
            // Only jump a drop if there is a floor on the other side within reach.
            // Sample at 30 Hz rather than casting rays every physics substep.
            let gap = !blocked && npc.steps.is_multiple_of(8) && distance > 1.5 && {
                let reach = (2. * jump_power * speed / 90.).min(distance);
                let half = vector(d, root, "Size")[1] * 0.5;
                let supported = |ahead: f32| {
                    let ray = Ray::new(pose.translation + direction * ahead, Vector::NEG_Y);
                    self.sim
                        .cast_ray(&ray, half + step_height + 0.3, true, filter)
                        .is_some()
                };
                reach > 2. && !supported(1.25) && supported(reach * 0.85)
            };
            if blocked || gap {
                npc.vertical = jump_power;
            }
        }

        // Turn the whole model to face where it walks; -Z is forward.
        let facing = pose.rotation * Vector::NEG_Z;
        let turn = if stride > 1e-3 {
            let wanted = (-direction.x).atan2(-direction.z);
            Rotation::from_rotation_y(wanted - (-facing.x).atan2(-facing.z))
        } else {
            Rotation::IDENTITY
        };
        let next = pose.translation + movement.translation;
        let arrived = distance - movement.translation.dot(direction) < 0.25;
        let done = (!moving || arrived || npc.steps >= TIMEOUT) && npc.grounded;
        for &(id, body, _) in &parts {
            let rb = &mut self.sim.bodies[body];
            let mut at = *rb.position();
            at.translation = next + turn * (at.translation - pose.translation);
            at.rotation = turn * at.rotation;
            rb.set_position(at, true);
            let (x, y, z) = at.rotation.to_euler(EulerRot::XYZ);
            let angles = [x, y, z].map(f32::to_degrees);
            let _ = d.set_property(id, "Position", Value::Vector3(at.translation.to_array()));
            let _ = d.set_property(id, "Rotation", Value::Vector3(angles));
        }
        if jump {
            let _ = d.set_property(h, "Jump", Value::Bool(false));
        }
        if done {
            let _ = d.set_property(h, "Moving", Value::Bool(false));
            if let Some(npc) = self.npcs.remove(&h) {
                for (id, kind) in npc.saved {
                    if let Some(l) = self.links.get(&id) {
                        self.sim.bodies[l.body].set_body_type(kind, true);
                    }
                }
            }
        }
    }
}

/// Vertical motion of a networked character between steps.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct CharacterState {
    pub vertical: f32,
    pub grounded: bool,
}

impl World {
    /// One input's worth of movement for an anchored, non-colliding root part. The server and a
    /// predicting client both call this, so equal inputs on equal geometry give equal results.
    /// Call [`World::refresh_queries`] first.
    pub fn character_step(
        &mut self,
        d: &mut DataModel,
        root: InstanceId,
        state: &mut CharacterState,
        (direction, jump): ([f32; 2], bool),
        (speed, jump_power): (f32, f32),
        dt: f32,
    ) {
        const PARTS: u32 = 4;
        let Some((body, col)) = self.links.get(&root).map(|l| (l.body, l.col)) else {
            return;
        };
        let mut pose = *self.sim.bodies[body].position();
        pose.translation = Vector::from_array(vector(d, root, "Position"));
        if jump && state.grounded {
            state.vertical = jump_power;
        }
        let step = dt / PARTS as f32;
        let walk = Vector::new(direction[0], 0., direction[1]).clamp_length_max(1.) * speed;
        let filter = QueryFilter::default()
            .exclude_sensors()
            .exclude_rigid_body(body);
        for _ in 0..PARTS {
            state.vertical = (state.vertical - 90. * step).max(-125.);
            let controller = KinematicCharacterController {
                offset: CharacterLength::Absolute(0.008),
                snap_to_ground: (state.vertical <= 0.).then_some(CharacterLength::Absolute(0.3)),
                ..Default::default()
            };
            let movement = controller.move_shape(
                step,
                &self.sim.query_pipeline_with_filter(filter),
                self.sim.colliders[col].shape(),
                &pose,
                (walk + Vector::Y * state.vertical) * step,
                |_| {},
            );
            pose.translation += movement.translation;
            state.grounded = movement.grounded;
            if (state.grounded && state.vertical < 0.)
                || (state.vertical > 0. && movement.translation.y < 1e-4)
            {
                state.vertical = 0.;
            }
        }
        self.sim.bodies[body].set_position(pose, true);
        let _ = d.set_property(
            root,
            "Position",
            Value::Vector3(pose.translation.to_array()),
        );
    }
}
