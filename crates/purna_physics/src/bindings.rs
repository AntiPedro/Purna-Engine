// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Project-owned joints and suspensions are separate from the low-level attach/vehicle API.
use super::*;

type Spec = (Attachment, Attachment, Joint, JointOptions);
#[derive(Default)]
pub(super) struct Bindings {
    phases: BTreeMap<InstanceId, f32>,
    weightless: BTreeSet<InstanceId>,
    joints: BTreeMap<InstanceId, (Spec, ImpulseJointHandle)>,
    cars: BTreeMap<InstanceId, ([f32; 3], f32, f32)>,
    movers: Vec<(InstanceId, InstanceId)>,
    /// Chassis parts whose Vehicle asks for visible wheels.
    pub(super) wheeled: BTreeSet<InstanceId>,
    /// (chassis part, Vehicle) pairs.
    pub(super) drivers: Vec<(InstanceId, InstanceId)>,
}
fn number(d: &DataModel, id: InstanceId, key: &str) -> f32 {
    match d.property(id, key) {
        Some(Value::Number(n)) => (*n as f32).clamp(-1e6, 1e6),
        _ => 0.,
    }
}
fn joint(d: &DataModel, id: InstanceId) -> Option<Joint> {
    if d.class(id) == Some(C::Motor6D) {
        return Some(Joint::Motor6D {
            offset: vector(d, id, "Offset"),
            rotation: vector(d, id, "Rotation"),
            duration: number(d, id, "Duration"),
        });
    }
    let length = number(d, id, "Length");
    let axis = vector(d, id, "Axis");
    let kind = match d.class(id)? {
        C::RigidConstraint => Value::Enum(0),
        C::PlaneConstraint => Value::Enum(8),
        C::CylindricalConstraint => Value::Enum(7),
        C::BallSocketConstraint => Value::Enum(1),
        C::HingeConstraint => Value::Enum(2),
        C::PrismaticConstraint => Value::Enum(3),
        C::RopeConstraint => Value::Enum(4),
        C::SpringConstraint => Value::Enum(5),
        C::RodConstraint => Value::Enum(6),
        _ => d.property(id, "Kind")?.clone(),
    };
    Some(match kind {
        Value::Enum(0) => Joint::Weld,
        Value::Enum(1) => Joint::BallSocket,
        Value::Enum(2) => Joint::Hinge(axis),
        Value::Enum(3) => Joint::Prismatic(axis),
        Value::Enum(7) => Joint::Cylindrical(axis),
        Value::Enum(8) => Joint::Planar(axis),
        Value::Enum(6) => Joint::Rod(length),
        Value::Enum(4) => Joint::Rope(length),
        Value::Enum(5) => Joint::Spring {
            length,
            stiffness: number(d, id, "Stiffness"),
            damping: number(d, id, "Damping"),
        },
        _ => return None,
    })
}
fn options(d: &DataModel, id: InstanceId) -> JointOptions {
    let on = |key| d.property(id, key) == Some(&Value::Bool(true));
    let angles = |lo, hi| [number(d, id, lo), number(d, id, hi)].map(f32::to_radians);
    let ball = d.class(id) == Some(C::BallSocketConstraint);
    JointOptions {
        limits: on("LimitsEnabled").then(|| angles("LowerAngle", "UpperAngle")),
        twist: (ball && on("TwistLimitsEnabled"))
            .then(|| angles("TwistLowerAngle", "TwistUpperAngle")),
        axis: match d.property(id, "Axis") {
            Some(Value::Vector3(a)) => *a,
            _ => [1., 0., 0.],
        },
        collide: d.property(id, "CollideConnected") != Some(&Value::Bool(false)),
    }
}
fn euler(d: &DataModel, id: InstanceId) -> Rotation {
    let [x, y, z] = vector(d, id, "Rotation").map(f32::to_radians);
    Rotation::from_euler(EulerRot::XYZ, x, y, z)
}
fn weld_parts(d: &DataModel, id: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let part = |key| match d.property(id, key) {
        Some(Value::Text(path)) => d
            .resolve_path(path)
            .filter(|&p| d.class(p).is_some_and(|c| c.is_base_part())),
        _ => None,
    };
    Some((part("Part0")?, part("Part1")?)).filter(|(a, b)| a != b)
}
/// `WeldConstraint` and `Weld` freeze the two parts in the pose they have when the joint is
/// built, like Roblox does for `WeldConstraint`.
fn weld(d: &DataModel, id: InstanceId) -> Option<Spec> {
    let (p0, p1) = weld_parts(d, id)?;
    let q0 = euler(d, p0);
    let offset = q0.inverse()
        * (Vector::from_array(vector(d, p1, "Position"))
            - Vector::from_array(vector(d, p0, "Position")));
    let (x, y, z) = (q0.inverse() * euler(d, p1)).to_euler(EulerRot::XYZ);
    Some((
        Attachment {
            part: p0,
            offset: offset.to_array(),
            rotation: [0.; 3],
        },
        Attachment {
            part: p1,
            offset: [0.; 3],
            rotation: [0.; 3],
        },
        Joint::Fixed([x, y, z]),
        JointOptions::default(),
    ))
}
fn is_weld(c: C) -> bool {
    matches!(
        c,
        C::WeldConstraint | C::Weld | C::ManualWeld | C::ManualGlue | C::Glue | C::Snap
    )
}
pub(super) fn affects_bindings(c: C) -> bool {
    is_weld(c)
        || is_joint(c)
        || is_mover(c)
        || matches!(c, C::Constraint | C::Motor6D | C::Attachment | C::Vehicle)
}
fn welds(d: &DataModel) -> Vec<InstanceId> {
    let mut found = vec![];
    let mut stack = vec![d.service(C::Workspace)];
    while let Some(i) = stack.pop() {
        stack.extend(d.children(i));
        if d.class(i).is_some_and(is_weld) && d.property(i, "Enabled") == Some(&Value::Bool(true)) {
            found.push(i);
        }
    }
    found.sort();
    found
}
fn is_joint(c: C) -> bool {
    matches!(
        c,
        C::HingeConstraint
            | C::BallSocketConstraint
            | C::PrismaticConstraint
            | C::SpringConstraint
            | C::RopeConstraint
            | C::RodConstraint
            | C::RigidConstraint
            | C::CylindricalConstraint
            | C::PlaneConstraint
    )
}
fn is_mover(c: C) -> bool {
    matches!(
        c,
        C::BodyThrust
            | C::BodyGyro
            | C::BodyForce
            | C::BodyVelocity
            | C::BodyAngularVelocity
            | C::BodyPosition
            | C::LinearVelocity
            | C::AngularVelocity
            | C::VectorForce
            | C::Torque
            | C::AlignPosition
            | C::AlignOrientation
    )
}
/// Joints and movers anywhere in Workspace, in a stable order.
fn declared(d: &DataModel) -> Vec<InstanceId> {
    let mut found = vec![];
    let mut stack = vec![d.service(C::Workspace)];
    while let Some(i) = stack.pop() {
        stack.extend(d.children(i));
        if d.class(i).is_some_and(|c| is_joint(c) || is_mover(c)) {
            found.push(i);
        }
    }
    found.sort();
    found
}
/// The attachment named by a dotted path, such as `Workspace.Door.Hinge`.
fn attachment(d: &DataModel, id: InstanceId, key: &str) -> Option<Attachment> {
    let Some(Value::Text(path)) = d.property(id, key) else {
        return None;
    };
    Attachment::from_model(d, d.resolve_path(path)?)
}
/// A rebuilt weld keeps its joint while the same two parts stay welded, even if they drifted.
fn same(a: &Spec, b: &Spec) -> bool {
    a == b
        || (a.0.part == b.0.part
            && a.1.part == b.1.part
            && a.3 == b.3
            && matches!((a.2, b.2), (Joint::Fixed(_), Joint::Fixed(_))))
}
pub(super) fn motor_frame(
    anchor: Vector,
    offset: [f32; 3],
    rotation: [f32; 3],
    alpha: f32,
) -> Pose {
    let [x, y, z] = rotation.map(f32::to_radians);
    let mut frame = Pose::from_translation(anchor + Vector::from_array(offset) * alpha);
    frame.rotation = Rotation::IDENTITY.slerp(Rotation::from_euler(EulerRot::XYZ, x, y, z), alpha);
    frame
}
impl World {
    pub(super) fn animate_motors(&mut self) {
        let fixed_dt = self.sim.integration_parameters.dt;
        for (&id, &((a, _, kind, _), handle)) in &self.bindings.joints {
            let Joint::Motor6D {
                offset,
                rotation,
                duration,
            } = kind
            else {
                continue;
            };
            if duration <= 0. {
                continue;
            }
            let phase = self.bindings.phases.entry(id).or_default();
            *phase = (*phase + fixed_dt / duration.max(fixed_dt)) % 2.;
            if let Some(j) = self.sim.impulse_joints.get_mut(handle, true) {
                j.data.set_local_frame1(motor_frame(
                    Vector::from_array(a.offset),
                    offset,
                    rotation,
                    1. - (*phase - 1.).abs(),
                ));
            }
        }
    }

    pub(super) fn apply_massless(&mut self, d: &DataModel) {
        let mut graph = HashMap::<InstanceId, Vec<InstanceId>>::new();
        for ((a, b, j, _), _) in self.bindings.joints.values() {
            if matches!(j, Joint::Weld | Joint::Fixed(_)) {
                graph.entry(a.part).or_default().push(b.part);
                graph.entry(b.part).or_default().push(a.part);
            }
        }
        let mut seen = BTreeSet::new();
        let mut next = BTreeSet::new();
        for &root in graph.keys() {
            if !seen.insert(root) {
                continue;
            }
            let mut stack = vec![root];
            let mut component = vec![];
            while let Some(id) = stack.pop() {
                component.push(id);
                for &other in &graph[&id] {
                    if seen.insert(other) {
                        stack.push(other)
                    }
                }
            }
            let massless =
                |id: &InstanceId| d.property(*id, "Massless") == Some(&Value::Bool(true));
            if !component.iter().all(massless) {
                next.extend(component.into_iter().filter(massless));
            }
        }
        for id in self.bindings.weightless.union(&next) {
            if let Some(link) = self.links.get(id) {
                let density = if next.contains(id) {
                    1e-6
                } else {
                    link.density
                };
                let col = &mut self.sim.colliders[link.col];
                if col.density() != density {
                    col.set_density(density)
                }
            }
        }
        self.bindings.weightless = next;
    }

    /// Applied before every fixed step, so properties changed by scripts take effect at once.
    pub(super) fn apply_movers(&mut self, d: &DataModel) {
        let fixed_dt = self.sim.integration_parameters.dt;
        for &(id, part) in &self.bindings.movers {
            let Some(link) = self.links.get(&part) else {
                continue;
            };
            let Some(body) = self.sim.bodies.get_mut(link.body) else {
                continue;
            };
            if !body.is_dynamic() {
                continue;
            }
            let v = |k| {
                Vector::from_array(vector(d, id, k).map(|n| if n.is_finite() { n } else { 0. }))
            };
            let response = number(d, id, "Responsiveness").clamp(0., 100.);
            match d.class(id) {
                Some(C::VehicleSeat) if d.property(id, "Disabled") != Some(&Value::Bool(true)) => {
                    let throttle = number(d, id, "Throttle").clamp(-1., 1.);
                    let steer = number(d, id, "Steer").clamp(-1., 1.);
                    let top = number(d, id, "MaxSpeed").clamp(0., 1000.);
                    // Convert arcade torque to acceleration with a short effective drive radius.
                    let power = number(d, id, "Torque").clamp(0., 10000.) * 8.;
                    let mut forward = body.rotation() * Vector::NEG_Z;
                    forward.y = 0.;
                    let forward = forward.normalize_or_zero();
                    let velocity = body.linvel();
                    let current = velocity.dot(forward);
                    let step = power * fixed_dt * if throttle == 0. { 2. } else { 1. };
                    let speed = current + (top * throttle - current).clamp(-step, step);
                    let side = velocity - Vector::Y * velocity.y - forward * current;
                    let next =
                        forward * speed + Vector::Y * velocity.y + side * (-12. * fixed_dt).exp();
                    let mut spin = body.angvel();
                    spin.y = -steer
                        * number(d, id, "TurnSpeed").clamp(0., 20.)
                        * (speed / 3.).clamp(-1., 1.);
                    if velocity != next {
                        body.set_linvel(next, true);
                    }
                    if body.angvel() != spin {
                        body.set_angvel(spin, true);
                    }
                }
                Some(C::BodyThrust) => {
                    let impulse = body.rotation() * v("Force") * fixed_dt;
                    let arm = body.rotation() * v("Location");
                    body.apply_impulse(impulse, true);
                    body.apply_torque_impulse(arm.cross(impulse), true);
                }
                Some(C::BodyGyro) => {
                    let mut error = euler(d, id) * body.rotation().inverse();
                    if error.w < 0. {
                        error = -error;
                    }
                    let torque = error.to_scaled_axis() * number(d, id, "P").max(0.)
                        - body.angvel() * number(d, id, "D").max(0.);
                    let cap = v("MaxTorque").abs();
                    body.apply_torque_impulse(torque.clamp(-cap, cap) * fixed_dt, true);
                }
                Some(C::BodyForce) => body.apply_impulse(v("Force") * fixed_dt, true),
                Some(C::BodyVelocity | C::BodyPosition) => {
                    let p = number(d, id, "P").max(0.);
                    let force = if d.class(id) == Some(C::BodyPosition) {
                        (v("Position") - body.translation()) * p
                            - body.linvel() * number(d, id, "D").max(0.)
                    } else {
                        (v("Velocity") - body.linvel()) * p
                    };
                    let cap = v("MaxForce").abs();
                    body.apply_impulse(force.clamp(-cap, cap) * fixed_dt, true);
                }
                Some(C::BodyAngularVelocity) => {
                    let torque =
                        (v("AngularVelocity") - body.angvel()) * number(d, id, "P").max(0.);
                    let cap = v("MaxTorque").abs();
                    body.apply_torque_impulse(torque.clamp(-cap, cap) * fixed_dt, true);
                }
                Some(C::LinearVelocity) => body.set_linvel(v("Vector"), true),
                Some(C::AngularVelocity) => body.set_angvel(v("Vector"), true),
                Some(C::VectorForce) => body.apply_impulse(v("Vector") * fixed_dt, true),
                Some(C::Torque) => body.apply_torque_impulse(v("Vector") * fixed_dt, true),
                Some(C::AlignPosition) => {
                    let max = number(d, id, "MaxVelocity").max(0.);
                    let wanted = (v("Position") - body.translation()) * response;
                    body.set_linvel(wanted.clamp_length_max(max), true);
                }
                Some(C::AlignOrientation) => {
                    let mut error = euler(d, id) * body.rotation().inverse();
                    if error.w < 0. {
                        error = -error;
                    }
                    body.set_angvel(error.to_scaled_axis() * response, true);
                }
                _ => (),
            }
        }
    }

    fn bind(&mut self, old: &mut Bindings, id: InstanceId, spec: Spec) {
        if let Some((previous, handle)) = old.joints.remove(&id) {
            if same(&previous, &spec) {
                if let Some(t) = old.phases.remove(&id) {
                    self.bindings.phases.insert(id, t);
                }
                self.bindings.joints.insert(id, (previous, handle));
                return;
            }
            self.detach(handle);
        }
        if let Some(handle) = self.attach_with(spec.0, spec.1, spec.2, &spec.3) {
            self.bindings.joints.insert(id, (spec, handle));
        }
    }

    pub(super) fn sync_bindings(&mut self, d: &DataModel) {
        let enabled = |id| d.property(id, "Enabled") == Some(&Value::Bool(true));
        let mut targets = HashMap::new();
        let mut constraints = Vec::new();
        let mut cars = BTreeMap::new();
        for (&part, link) in &self.links {
            for &child in d.children(part) {
                match d.class(child) {
                    Some(C::Attachment) => {
                        let Some(a) = Attachment::from_model(d, child) else {
                            continue;
                        };
                        if let Some(name) = d.name(child).filter(|s| !s.is_empty()) {
                            targets
                                .entry(name)
                                .and_modify(|slot| *slot = None)
                                .or_insert(Some(a));
                        }
                        for &id in d.children(child) {
                            if enabled(id)
                                && matches!(d.class(id), Some(C::Constraint | C::Motor6D))
                            {
                                constraints.push((id, a));
                            }
                        }
                    }
                    Some(C::Vehicle)
                        if enabled(child) && self.sim.bodies[link.body].is_dynamic() =>
                    {
                        cars.entry(part).or_insert(child);
                    }
                    _ => (),
                }
            }
        }
        let mut old = std::mem::take(&mut self.bindings);
        self.bindings.weightless = std::mem::take(&mut old.weightless);
        for (id, a) in constraints {
            let Some(Value::Text(name)) = d.property(id, "Target") else {
                continue;
            };
            let Some(&Some(b)) = targets.get(name.as_str()) else {
                continue;
            };
            let Some(kind) = joint(d, id) else { continue };
            self.bind(&mut old, id, (a, b, kind, options(d, id)));
        }
        for id in declared(d) {
            if !enabled(id) {
                continue;
            }
            let Some(class) = d.class(id) else { continue };
            if is_joint(class) {
                let ends = attachment(d, id, "Attachment0").zip(attachment(d, id, "Attachment1"));
                if let (Some((a, b)), Some(kind)) = (ends, joint(d, id)) {
                    if self.links.contains_key(&a.part) && self.links.contains_key(&b.part) {
                        self.bind(&mut old, id, (a, b, kind, options(d, id)));
                    }
                }
            } else {
                // A mover drives its parent part, or the part that owns its parent Attachment.
                let mut part = d.parent(id);
                if part.and_then(|p| d.class(p)) == Some(C::Attachment) {
                    part = part.and_then(|p| d.parent(p));
                }
                if let Some(part) = part.filter(|p| self.links.contains_key(p)) {
                    self.bindings.movers.push((id, part));
                }
            }
        }
        for id in welds(d) {
            if let Some(spec) = weld(d, id) {
                if self.links.contains_key(&spec.0.part) && self.links.contains_key(&spec.1.part) {
                    self.bind(&mut old, id, spec);
                }
            }
        }
        // A dedicated wheel controller takes precedence over arcade steering.
        for &part in self.links.keys() {
            if d.class(part) == Some(C::VehicleSeat) && !cars.contains_key(&part) {
                self.bindings.movers.push((part, part));
            }
        }
        for (_, handle) in old.joints.into_values() {
            self.detach(handle);
        }
        for (part, id) in cars {
            let n = |k| number(d, id, k);
            let size = vector(d, part, "Size");
            let spec = (size, n("WheelRadius"), n("Travel"));
            if old.cars.remove(&part) != Some(spec) {
                self.vehicles.remove(&part);
                let [x, y, z] = size.map(|v| v.clamp(0.01, 1e5) * 0.45);
                if !self.vehicle(
                    part,
                    [[-x, -y, -z], [x, -y, -z], [-x, -y, z], [x, -y, z]],
                    spec.1,
                    spec.2,
                ) {
                    continue;
                }
            }
            if let Some(car) = self.vehicles.get_mut(&part) {
                for wheel in car.wheels_mut() {
                    wheel.suspension_stiffness = n("SuspensionStiffness").clamp(0., 2000.);
                    wheel.damping_compression = n("Compression").clamp(0., 100.);
                    wheel.damping_relaxation = n("Rebound").clamp(0., 100.);
                    wheel.friction_slip = n("TireGrip").clamp(0., 100.);
                    wheel.side_friction_stiffness = n("LateralGrip").clamp(0., 10.);
                }
            }
            if d.property(id, "ShowWheels") != Some(&Value::Bool(false)) {
                self.bindings.wheeled.insert(part);
            }
            self.bindings.cars.insert(part, spec);
            self.bindings.drivers.push((part, id));
            if n("MotorPower") <= 0. {
                self.drive(part, n("Force"), n("Steer"), n("Brake"));
            }
        }
        for part in old.cars.keys() {
            self.vehicles.remove(part);
        }
    }
}

#[test]
fn declarative_physics_tracks_edits_and_removal() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let a = d.create(C::Part, ws).unwrap();
    let b = d.create(C::Part, ws).unwrap();
    let start = d.create(C::Attachment, a).unwrap();
    let end = d.create(C::Attachment, b).unwrap();
    d.set_name(end, "Pin").unwrap();
    let j = d.create(C::Constraint, start).unwrap();
    let car = d.create(C::Vehicle, b).unwrap();
    d.set_property(j, "Target", Value::Text("Pin".into()))
        .unwrap();
    let mut w = World::default();
    w.sync(&d);
    let h = w.bindings.joints[&j].1;
    w.sync(&d);
    assert_eq!(h, w.bindings.joints[&j].1);
    assert!(w.vehicles.contains_key(&b));
    d.set_property(j, "Kind", Value::Enum(2)).unwrap();
    w.sync(&d);
    assert_ne!(h, w.bindings.joints[&j].1);
    d.destroy(car).unwrap();
    d.destroy(end).unwrap();
    w.sync(&d);
    assert!(w.bindings.joints.is_empty() && w.vehicles.is_empty());
}
#[test]
fn welded_massless_parts_require_a_massful_root() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let a = d.create(C::Part, ws).unwrap();
    let b = d.create(C::Part, ws).unwrap();
    let x = d.create(C::Attachment, a).unwrap();
    let y = d.create(C::Attachment, b).unwrap();
    d.set_name(y, "End").unwrap();
    let j = d.create(C::Constraint, x).unwrap();
    d.set_property(j, "Kind", Value::Enum(0)).unwrap();
    d.set_property(j, "Target", Value::Text("End".into()))
        .unwrap();
    let mut w = World::default();
    d.set_property(a, "Massless", Value::Bool(true)).unwrap();
    w.sync(&d);
    let col = w.links[&a].col;
    assert!(w.sim.colliders[col].density() < 1e-5);
    d.set_property(b, "Massless", Value::Bool(true)).unwrap();
    w.sync(&d);
    assert_eq!(w.sim.colliders[col].density(), 1.);
    d.set_property(b, "Massless", Value::Bool(false)).unwrap();
    d.set_property(j, "Kind", Value::Enum(6)).unwrap();
    w.sync(&d);
    assert!(w.bindings.joints.contains_key(&j));
    assert_eq!(w.sim.colliders[col].density(), 1.);
}
#[test]
fn birth_cell_limit() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    for _ in 0..70 {
        d.create(C::Part, ws).unwrap();
    }
    let mut w = World::default();
    w.sync(&d);
    assert_eq!(w.mobile.len(), 64);
}
#[test]
fn admission_stops_at_six_thousand() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    for i in 0..6001 {
        let id = d.create(C::Part, ws).unwrap();
        d.set_property(id, "Position", Value::Vector3([i as f32, 20., 0.]))
            .unwrap();
    }
    let mut w = World::default();
    w.sync(&d);
    assert_eq!(w.mobile.len(), 6000);
    // The default Baseplate and SpawnLocation are anchored and do not count towards it.
    assert_eq!(w.links.len(), 6002);
}
#[test]
fn motor_advances_and_detaches() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let a = d.create(C::Part, ws).unwrap();
    let b = d.create(C::Part, ws).unwrap();
    let first = d.create(C::Attachment, a).unwrap();
    let second = d.create(C::Attachment, b).unwrap();
    d.set_name(second, "End").unwrap();
    let motor = d.create(C::Motor6D, first).unwrap();
    for (k, v) in [
        ("Target", Value::Text("End".into())),
        ("Duration", Value::Number(1.)),
        ("Offset", Value::Vector3([2., 0., 0.])),
    ] {
        d.set_property(motor, k, v).unwrap();
    }
    let mut w = World::default();
    w.advance(&mut d, None, STEP, [0.; 2], false);
    assert!(w.bindings.phases[&motor] > 0.);
    d.destroy(motor).unwrap();
    w.advance(&mut d, None, STEP, [0.; 2], false);
    assert!(w.bindings.joints.is_empty());
    assert!(w.bindings.phases.is_empty());
}

#[test]
fn weld_constraints_freeze_the_relative_pose() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let a = d.create(C::Part, ws).unwrap();
    let b = d.create(C::Part, ws).unwrap();
    d.set_name(a, "Base").unwrap();
    d.set_name(b, "Arm").unwrap();
    d.set_property(a, "Anchored", Value::Bool(true)).unwrap();
    d.set_property(a, "Position", Value::Vector3([0., 20., 0.]))
        .unwrap();
    d.set_property(b, "Position", Value::Vector3([3., 20., 0.]))
        .unwrap();
    d.set_property(b, "Rotation", Value::Vector3([0., 30., 0.]))
        .unwrap();
    let w = d.create(C::WeldConstraint, a).unwrap();
    d.set_property(w, "Part0", Value::Text("Workspace.Base".into()))
        .unwrap();
    d.set_property(w, "Part1", Value::Text("Workspace.Arm".into()))
        .unwrap();
    let mut world = World::default();
    world.sync(&d);
    assert!(world.bindings.joints.contains_key(&w));
    let handle = world.bindings.joints[&w].1;
    for _ in 0..240 {
        world.advance(&mut d, None, 1. / 60., [0.; 2], false);
    }
    // Gravity would have dropped an unwelded part by ~19 studs in a second.
    let Some(Value::Vector3(p)) = d.property(b, "Position") else {
        panic!()
    };
    assert!((p[0] - 3.).abs() < 0.1 && (p[1] - 20.).abs() < 0.1, "{p:?}");
    world.sync(&d);
    assert_eq!(
        world.bindings.joints[&w].1, handle,
        "same parts keep their joint"
    );
    d.set_property(w, "Enabled", Value::Bool(false)).unwrap();
    world.sync(&d);
    assert!(world.bindings.joints.is_empty());
    d.set_property(w, "Enabled", Value::Bool(true)).unwrap();
    d.set_property(w, "Part1", Value::Text("Workspace.Missing".into()))
        .unwrap();
    world.sync(&d);
    assert!(world.bindings.joints.is_empty());
}

#[test]
fn dynamic_seat_accelerates_steers_and_brakes() {
    let mut d = DataModel::new();
    let seat = d.create(C::VehicleSeat, d.service(C::Workspace)).unwrap();
    d.set_property(seat, "Anchored", Value::Bool(false))
        .unwrap();
    for k in ["Throttle", "Steer"] {
        d.set_property(seat, k, Value::Number(1.)).unwrap();
    }
    let mut w = World::default();
    w.sync(&d);
    let handle = w.links[&seat].body;
    for _ in 0..240 {
        w.apply_movers(&d);
    }
    let speed = -w.sim.bodies[handle].linvel().z;
    assert!(speed > 0. && speed <= 25.);
    assert!(w.sim.bodies[handle].angvel().y < 0.);
    d.set_property(seat, "Throttle", Value::Number(0.)).unwrap();
    for _ in 0..480 {
        w.apply_movers(&d);
    }
    assert!(w.sim.bodies[handle].linvel().z.abs() < 0.01);
}
#[test]
fn legacy_body_movers_follow_the_selected_axes() {
    for (class, key) in [
        (C::BodyVelocity, "Velocity"),
        (C::BodyAngularVelocity, "AngularVelocity"),
        (C::BodyPosition, "Position"),
        (C::BodyForce, "Force"),
    ] {
        let mut d = DataModel::new();
        let part = d.create(C::Part, d.service(C::Workspace)).unwrap();
        d.set_property(part, "Anchored", Value::Bool(false))
            .unwrap();
        d.set_property(part, "Position", Value::Vector3([0.; 3]))
            .unwrap();
        let mover = d.create(class, part).unwrap();
        d.set_property(mover, key, Value::Vector3([20., 0., 0.]))
            .unwrap();
        let mut w = World::default();
        w.sync(&d);
        w.apply_movers(&d);
        let body = &w.sim.bodies[w.links[&part].body];
        let speed = if class == C::BodyAngularVelocity {
            body.angvel()
        } else {
            body.linvel()
        };
        assert!(speed.x > 0. && speed.y == 0. && speed.z == 0., "{class:?}");
    }
}

#[test]
fn seat_can_pull_away_on_a_flat_floor() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let floor = d.create(C::Part, ws).unwrap();
    d.set_property(floor, "Anchored", Value::Bool(true))
        .unwrap();
    d.set_property(floor, "Position", Value::Vector3([100., 50., 0.]))
        .unwrap();
    d.set_property(floor, "Size", Value::Vector3([50., 1., 100.]))
        .unwrap();
    let seat = d.create(C::VehicleSeat, ws).unwrap();
    d.set_property(seat, "Anchored", Value::Bool(false))
        .unwrap();
    d.set_property(seat, "Position", Value::Vector3([100., 51., 0.]))
        .unwrap();
    d.set_property(seat, "Size", Value::Vector3([4., 1., 6.]))
        .unwrap();
    d.set_property(seat, "Throttle", Value::Number(1.)).unwrap();
    let mut world = World::default();
    for _ in 0..120 {
        world.advance(&mut d, None, 1. / 120., [0.; 2], false);
    }
    let [_, y, z] = vector(&d, seat, "Position");
    assert!(z < -1. && y > 50., "seat position y={y}, z={z}");
}

#[test]
fn offset_thrust_and_gyro_apply_rotation() {
    for class in [C::BodyGyro, C::BodyThrust] {
        let mut d = DataModel::new();
        let part = d.create(C::Part, d.service(C::Workspace)).unwrap();
        d.set_property(part, "Anchored", Value::Bool(false))
            .unwrap();
        let mover = d.create(class, part).unwrap();
        if class == C::BodyGyro {
            d.set_property(mover, "Rotation", Value::Vector3([0., 0., 30.]))
                .unwrap();
        } else {
            d.set_property(mover, "Force", Value::Vector3([0., 10., 0.]))
                .unwrap();
            d.set_property(mover, "Location", Value::Vector3([1., 0., 0.]))
                .unwrap();
        }
        let mut world = World::default();
        world.sync(&d);
        world.apply_movers(&d);
        assert!(world.sim.bodies[world.links[&part].body].angvel().z > 0.);
    }
}

#[test]
fn legacy_welds_and_attachment_constraints_bind_and_release() {
    for kind in [
        C::Glue,
        C::ManualGlue,
        C::ManualWeld,
        C::Snap,
        C::RigidConstraint,
        C::PlaneConstraint,
        C::CylindricalConstraint,
    ] {
        let mut d = DataModel::new();
        let ws = d.service(C::Workspace);
        let a = d.create(C::Part, ws).unwrap();
        let b = d.create(C::Part, ws).unwrap();
        d.set_name(a, "A").unwrap();
        d.set_name(b, "B").unwrap();
        let joint = d.create(kind, a).unwrap();
        let rigid = d.property(joint, "Part0").is_some();
        for (i, part) in [a, b].into_iter().enumerate() {
            let target = if rigid {
                part
            } else {
                d.create(C::Attachment, part).unwrap()
            };
            let key = format!("{}{i}", if rigid { "Part" } else { "Attachment" });
            d.set_property(joint, &key, Value::Text(d.path_of(target).unwrap()))
                .unwrap();
        }
        let mut world = World::default();
        world.sync(&d);
        assert!(world.bindings.joints.contains_key(&joint), "{kind:?}");
        d.set_property(joint, "Enabled", Value::Bool(false))
            .unwrap();
        world.sync(&d);
        assert!(!world.bindings.joints.contains_key(&joint));
    }
}

#[test]
fn suspension_updates_live_and_limits_unsafe_inputs() {
    let mut model = DataModel::new();
    let body = model.create(C::Part, model.service(C::Workspace)).unwrap();
    let car = model.create(C::Vehicle, body).unwrap();
    let mut world = World::default();
    world.sync(&model);
    assert_eq!(world.vehicles[&body].wheels()[0].suspension_stiffness, 220.);
    for (key, n) in [
        ("SuspensionStiffness", 80.),
        ("Compression", 1.25),
        ("Rebound", 1.5),
        ("TireGrip", 8.),
        ("LateralGrip", -4.),
    ] {
        model.set_property(car, key, Value::Number(n)).unwrap();
    }
    world.sync(&model);
    for wheel in world.vehicles[&body].wheels() {
        assert_eq!(wheel.suspension_stiffness, 80.);
        assert_eq!(wheel.damping_compression, 1.25);
        assert_eq!(wheel.damping_relaxation, 1.5);
        assert_eq!(wheel.friction_slip, 8.);
        assert_eq!(wheel.side_friction_stiffness, 0.);
    }
}
