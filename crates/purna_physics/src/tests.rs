use super::*;
#[test]
fn lands_and_jumps() {
    let mut d = DataModel::new();
    let p = spawn(&mut d);
    let mut w = World::default();
    for _ in 0..60 {
        w.advance(&mut d, Some(p), 1. / 60., [0.; 2], false)
    }
    let y = vector(&d, p, "Position")[1];
    assert!((y - 3.1).abs() < 0.01);
    w.advance(&mut d, Some(p), 0.05, [1., 0.], true);
    let pos = vector(&d, p, "Position");
    assert!(pos[0] > 0. && pos[1] > y);
}
/// Remove the default Baseplate and SpawnLocation.
fn clear_workspace(d: &mut DataModel) {
    for child in d.children(d.service(C::Workspace)).to_vec() {
        if d.class(child).is_some_and(|c| c.is_base_part()) {
            d.destroy(child).unwrap();
        }
    }
}
fn block(d: &mut DataModel, pos: [f32; 3]) -> InstanceId {
    let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
    d.set_property(id, "Size", Value::Vector3([2.; 3])).unwrap();
    d.set_property(id, "Position", Value::Vector3(pos)).unwrap();
    id
}
fn run(w: &mut World, d: &mut DataModel, steps: usize) {
    for _ in 0..steps {
        w.advance(d, None, 1. / 120., [0.; 2], false)
    }
}
#[test]
fn falling_stack() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let a = block(&mut d, [12., 4., 0.]);
    let b = block(&mut d, [12., 7., 0.]);
    run(&mut w, &mut d, 240);
    for (id, y) in [(a, 1.), (b, 3.)] {
        let p = vector(&d, id, "Position");
        assert!((p[1] - y).abs() < 0.04, "{p:?}")
    }
}
#[test]
fn floor_friction() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [12., 1., 0.]);
    d.set_property(id, KEYS[2], Value::Vector3([6., 0., 0.]))
        .unwrap();
    run(&mut w, &mut d, 100);
    assert!(vector(&d, id, KEYS[0])[0] > 12.);
    assert!(vector(&d, id, KEYS[2])[0].abs() < 0.05);
}
#[test]
fn sensor_edges() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let a = block(&mut d, [12., 5., 0.]);
    let b = block(&mut d, [12., 5., 0.]);
    d.set_property(a, "Anchored", Value::Bool(true)).unwrap();
    d.set_property(a, "CanCollide", Value::Bool(false)).unwrap();
    run(&mut w, &mut d, 1);
    assert_eq!(w.events(), [Touch::Touched((a, b))]);
    run(&mut w, &mut d, 1);
    assert!(w.events().is_empty());
    d.destroy(b).unwrap();
    run(&mut w, &mut d, 1);
    assert_eq!(w.events(), [Touch::TouchEnded((a, b))]);
}
#[test]
fn weld_and_release() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let a = block(&mut d, [12., 8., 0.]);
    let b = block(&mut d, [12., 4., 0.]);
    d.set_property(a, "Anchored", Value::Bool(true)).unwrap();
    run(&mut w, &mut d, 1);
    let h = w
        .attach(
            Attachment {
                part: a,
                offset: [0., -4., 0.],
                rotation: [0.; 3],
            },
            Attachment {
                part: b,
                offset: [0.; 3],
                rotation: [0.; 3],
            },
            Joint::Weld,
        )
        .unwrap();
    run(&mut w, &mut d, 90);
    assert!((vector(&d, b, KEYS[0])[1] - 4.).abs() < 0.02);
    w.detach(h);
    run(&mut w, &mut d, 90);
    assert!(vector(&d, b, KEYS[0])[1] < 1.1);
}
#[test]
fn ray_and_region() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [12., 5., 0.]);
    d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    run(&mut w, &mut d, 1);
    let o = [12., 10., 0.];
    let hit = w.raycast(o, [0., -20., 0.]).unwrap();
    assert_eq!(hit.part, id);
    assert!((hit.distance - 4.).abs() < 0.001);
    assert!(w.raycast(o, [0., -3., 0.]).is_none());
    assert_eq!(w.region([12., 5., 0.], [1.; 3]), [id]);
}
#[test]
fn rotation_and_replay() {
    let replay = || {
        let mut d = DataModel::new();
        let mut w = World::default();
        let id = block(&mut d, [12., 30., 0.]);
        d.set_property(id, KEYS[3], Value::Vector3([0., 1., 0.]))
            .unwrap();
        run(&mut w, &mut d, 60);
        vector(&d, id, KEYS[1])
    };
    let angles = replay();
    assert_eq!(angles, replay());
    assert!((angles[1] - 0.5_f32.to_degrees()).abs() < 0.01);
}
#[test]
fn ramp_supports_character() {
    let mut d = DataModel::new();
    let ramp = block(&mut d, [12., 1., 0.]);
    d.set_property(ramp, "Size", Value::Vector3([6., 2., 10.]))
        .unwrap();
    d.set_property(ramp, "Shape", Value::Enum(3)).unwrap();
    d.set_property(ramp, "Anchored", Value::Bool(true)).unwrap();
    let p = spawn(&mut d);
    d.set_property(p, "Position", Value::Vector3([12., 5., -3.]))
        .unwrap();
    let mut w = World::default();
    for i in 0..220 {
        w.advance(
            &mut d,
            Some(p),
            STEP,
            if i < 70 { [0.; 2] } else { [0., 1.] },
            false,
        );
    }
    let pos = vector(&d, p, "Position");
    assert!(pos[1] > 3.3 && pos[2] > 1., "{pos:?}");
}
#[test]
fn suspension_and_drive() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [20., 2., 0.]);
    d.set_property(id, "Size", Value::Vector3([3., 1., 5.]))
        .unwrap();
    run(&mut w, &mut d, 1);
    assert!(w.vehicle(
        id,
        [[-1., 0., -2.], [1., 0., -2.], [-1., 0., 2.], [1., 0., 2.]],
        0.6,
        1.
    ));
    w.drive(id, 300., 0.1, 0.);
    run(&mut w, &mut d, 100);
    let pos = vector(&d, id, "Position");
    assert!(pos[1] > 0.7 && pos[2].abs() > 0.1, "{pos:?}");
}
#[test]
fn crouch_keeps_feet_and_checks_headroom() {
    let mut d = DataModel::new();
    let p = spawn(&mut d);
    let mut w = World {
        crouch: true,
        ..World::default()
    };
    w.advance(&mut d, Some(p), STEP, [0.; 2], false);
    assert_eq!(vector(&d, p, "Size")[1], 2.);
    let roof = block(&mut d, [0., 5., 0.]);
    d.set_property(roof, "Anchored", Value::Bool(true)).unwrap();
    w.advance(&mut d, Some(p), STEP, [0.; 2], false);
    w.crouch = false;
    w.advance(&mut d, Some(p), STEP, [0.; 2], false);
    assert_eq!(vector(&d, p, "Size")[1], 2.);
    d.destroy(roof).unwrap();
    for _ in 0..8 {
        w.advance(&mut d, Some(p), STEP, [0.; 2], false);
    }
    assert_eq!(vector(&d, p, "Size")[1], 4.);
}
#[test]
fn climbs_tagged_sensor() {
    let mut d = DataModel::new();
    let p = spawn(&mut d);
    let ladder = block(&mut d, [0., 4., 0.]);
    d.set_property(ladder, "Anchored", Value::Bool(true))
        .unwrap();
    d.set_property(ladder, "CanCollide", Value::Bool(false))
        .unwrap();
    d.set_tag(ladder, "Ladder", true).unwrap();
    let mut w = World {
        climb_axis: 1.,
        ..World::default()
    };
    let mut touch = false;
    for _ in 0..60 {
        w.advance(&mut d, Some(p), STEP, [0.; 2], false);
        touch |= w.events().contains(&Touch::Touched((p, ladder)));
    }
    assert!(touch);
    assert!(vector(&d, p, "Position")[1] > 5.);
}
#[test]
fn elastic_collision_exchanges_momentum() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let a = block(&mut d, [12., 30., 0.]);
    let b = block(&mut d, [16., 30., 0.]);
    for (id, v) in [(a, 8.), (b, -8.)] {
        d.set_property(id, "Shape", Value::Enum(1)).unwrap();
        d.set_property(id, "Elasticity", Value::Number(1.)).unwrap();
        d.set_property(id, KEYS[2], Value::Vector3([v, 0., 0.]))
            .unwrap();
    }
    run(&mut w, &mut d, 32);
    assert!(vector(&d, a, KEYS[2])[0] < -7.);
    assert!(vector(&d, b, KEYS[2])[0] > 7.);
}
#[test]
fn rests_then_wakes_on_velocity_write() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [20., 2., 0.]);
    run(&mut w, &mut d, 600);
    assert!(w.sim.bodies[w.links[&id].body].is_sleeping());
    d.set_property(id, KEYS[2], Value::Vector3([0., 20., 0.]))
        .unwrap();
    run(&mut w, &mut d, 5);
    assert!(vector(&d, id, KEYS[0])[1] > 1.4);
}
#[test]
fn anchored_mesh_obeys_triangle_boundary() {
    let mut d = DataModel::new();
    let id = d.create(C::MeshPart, d.service(C::Workspace)).unwrap();
    d.set_geometry(
        id,
        vec![[-0.5, 0., -0.5], [-0.5, 0., 0.5], [0.5, 0., -0.5]].into(),
    )
    .unwrap();
    d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    d.set_property(id, "Position", Value::Vector3([20., 5., 0.]))
        .unwrap();
    d.set_property(id, "Size", Value::Vector3([2.; 3])).unwrap();
    let mut w = World::default();
    w.refresh_queries(&d);
    let down = [0., -3., 0.];
    assert_eq!(w.raycast([19.5, 7., -0.5], down).unwrap().part, id);
    assert!(w.raycast([20.5, 7., 0.5], down).is_none());
}

#[test]
fn high_drop_then_remove() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [20., 160., 0.]);
    run(&mut w, &mut d, 480);
    assert!((vector(&d, id, "Position")[1] - 1.).abs() < 0.05);
    d.destroy(id).unwrap();
    run(&mut w, &mut d, 1);
    assert!(!w.mobile.contains(&id));
    assert!(!w.links.contains_key(&id));
}
#[test]
fn distributed_dynamic_stress() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let ids: Vec<_> = (0..1700)
        .map(|i| block(&mut d, [(i % 50) as f32 * 4., 100., (i / 50) as f32 * 4.]))
        .collect();
    run(&mut w, &mut d, 12);
    assert!(ids
        .iter()
        .all(|&id| w.links.contains_key(&id) && vector(&d, id, "Position")[1] < 100.));
}
#[test]
fn added_joint_axes() {
    let mut d = DataModel::new();
    let a = Attachment {
        part: block(&mut d, [0., 10., 0.]),
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    let b = Attachment {
        part: block(&mut d, [3., 10., 0.]),
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    let mut w = World::default();
    run(&mut w, &mut d, 1);
    for k in [
        Joint::Cylindrical([1., 0., 0.]),
        Joint::Planar([0., 1., 0.]),
    ] {
        let handle = w.attach(a, b, k).unwrap();
        run(&mut w, &mut d, 2);
        w.detach(handle)
    }
    assert!(w.attach(a, b, Joint::Planar([0.; 3])).is_none());
}
#[test]
fn interpolation_does_not_mutate_model() {
    let mut d = DataModel::new();
    let id = block(&mut d, [1., 40., 0.]);
    let mut w = World::default();
    run(&mut w, &mut d, 1);
    let rev = d.revision();
    let sample = |alpha| w.presentation(alpha).find(|v| v.0 == id).unwrap().1[1];
    assert!(sample(0.) > sample(0.5) && sample(0.5) > sample(1.));
    assert_eq!(sample(1.), vector(&d, id, "Position")[1]);
    assert_eq!(rev, d.revision());
}

#[test]
fn fixed_rate_and_overload_budget() {
    for fps in [30, 60, 90, 120, 144, 240, 480] {
        let mut d = DataModel::new();
        let mut w = World::default();
        for _ in 0..fps {
            w.advance(&mut d, None, 1. / fps as f32, [0.; 2], false);
        }
        assert_eq!(w.completed_steps, 240, "{fps} fps");
        for dt in [f32::NAN, -1., f32::INFINITY, 1., 0.] {
            w.advance(&mut d, None, dt, [0.; 2], false);
        }
        assert_eq!(w.completed_steps, 248);
    }
}

fn anchored_attachment(d: &mut DataModel, pos: [f32; 3], name: &str) -> (InstanceId, InstanceId) {
    let part = block(d, pos);
    d.set_name(part, name).unwrap();
    let a = d.create(C::Attachment, part).unwrap();
    (part, a)
}

#[test]
fn constraint_classes_hold_a_hanging_part() {
    for class in [
        C::HingeConstraint,
        C::BallSocketConstraint,
        C::PrismaticConstraint,
        C::SpringConstraint,
        C::RopeConstraint,
        C::RodConstraint,
    ] {
        let mut d = DataModel::new();
        let (top, _) = anchored_attachment(&mut d, [12., 30., 0.], "Top");
        let (low, _) = anchored_attachment(&mut d, [12., 26., 0.], "Low");
        d.set_property(top, "Anchored", Value::Bool(true)).unwrap();
        let j = d.create(class, top).unwrap();
        for (k, v) in [
            ("Attachment0", "Workspace.Top.Attachment"),
            ("Attachment1", "Workspace.Low.Attachment"),
        ] {
            d.set_property(j, k, Value::Text(v.into())).unwrap();
        }
        let mut w = World::default();
        run(&mut w, &mut d, 240);
        // A free part would be resting on the floor by now.
        let y = vector(&d, low, "Position")[1];
        assert!(y > 15., "{class:?} {y}");
    }
}

#[test]
fn mover_classes_move_their_part() {
    for (class, key, value) in [
        (C::LinearVelocity, "Vector", [5., 0., 0.]),
        (C::VectorForce, "Vector", [4000., 0., 0.]),
        (C::AlignPosition, "Position", [20., 20., 0.]),
        (C::AngularVelocity, "Vector", [0., 3., 0.]),
        (C::Torque, "Vector", [0., 500., 0.]),
        (C::AlignOrientation, "Rotation", [0., 90., 0.]),
    ] {
        let mut d = DataModel::new();
        let part = block(&mut d, [12., 20., 0.]);
        let m = d.create(class, part).unwrap();
        d.set_property(m, key, Value::Vector3(value)).unwrap();
        let mut w = World::default();
        run(&mut w, &mut d, 60);
        let p = vector(&d, part, "Position");
        let r = vector(&d, part, "Rotation");
        match class {
            C::LinearVelocity | C::VectorForce | C::AlignPosition => {
                assert!(p[0] > 13., "{class:?} {p:?}")
            }
            _ => assert!(r[1].abs() > 10., "{class:?} {r:?}"),
        }
    }
}

#[test]
fn wedge_and_truss_classes_are_solid() {
    for class in [C::WedgePart, C::CornerWedgePart, C::TrussPart] {
        let mut d = DataModel::new();
        let id = d.create(class, d.service(C::Workspace)).unwrap();
        d.set_property(id, "Position", Value::Vector3([12., 8., 0.]))
            .unwrap();
        let mut w = World::default();
        run(&mut w, &mut d, 240);
        let y = vector(&d, id, "Position")[1];
        assert!(y > 0. && y < 7., "{class:?} {y}");
    }
}

#[test]
fn zero_gravity_and_drag_can_change_in_play() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [0., 50., 0.]);
    for (key, value) in [
        ("GravityScale", 0.),
        ("LinearDamping", 10.),
        ("AngularDamping", 10.),
    ] {
        d.set_property(id, key, Value::Number(value)).unwrap();
    }
    for key in &KEYS[2..] {
        d.set_property(id, key, Value::Vector3([10., 0., 0.]))
            .unwrap();
    }
    run(&mut w, &mut d, 30);
    assert!((vector(&d, id, "Position")[1] - 50.).abs() < 0.01);
    for key in &KEYS[2..] {
        assert!(vector(&d, id, key)[0].abs() < 3.);
    }
    d.set_property(id, "GravityScale", Value::Number(1.))
        .unwrap();
    run(&mut w, &mut d, 30);
    assert!(vector(&d, id, "Position")[1] < 49.);
}

/// The standard character standing on a floor, with its Humanoid.
fn character(d: &mut DataModel, at: [f32; 3]) -> (InstanceId, InstanceId, InstanceId) {
    let template = d
        .child(d.service(C::StarterPlayer), "StarterCharacter")
        .unwrap();
    let body = d.clone_tree(template).unwrap();
    d.reparent(body, d.service(C::Workspace)).unwrap();
    for part in d.children(body).to_vec() {
        if d.class(part) == Some(C::Part) {
            let offset = vector(d, part, "Position");
            let p = [0, 1, 2].map(|i| offset[i] + at[i]);
            d.set_property(part, "Position", Value::Vector3(p)).unwrap();
        }
    }
    let root = d.child(body, "HumanoidRootPart").unwrap();
    let humanoid = d.child(body, "Humanoid").unwrap();
    (body, root, humanoid)
}
fn slab(d: &mut DataModel, position: [f32; 3], size: [f32; 3]) -> InstanceId {
    let id = block(d, position);
    d.set_property(id, "Size", Value::Vector3(size)).unwrap();
    d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    id
}
fn walk(w: &mut World, d: &mut DataModel, root: InstanceId, frames: usize, dir: [f32; 2]) {
    for _ in 0..frames {
        w.advance(d, Some(root), 1. / 60., dir, false);
    }
}
/// Rotation of `child` about the character's right axis relative to `parent`, in degrees.
fn bend(d: &DataModel, body: InstanceId, parent: &str, child: &str) -> f32 {
    let rotation = |name| {
        let id = d.child(body, name).unwrap();
        let [x, y, z] = vector(d, id, "Rotation").map(f32::to_radians);
        Rotation::from_euler(EulerRot::XYZ, x, y, z)
    };
    let q = rotation(parent).inverse() * rotation(child);
    let sign = if q.w < 0. { -1. } else { 1. };
    (2. * (q.x * sign).atan2(q.w * sign)).to_degrees()
}
#[test]
fn ragdoll_falls_keeps_joints_and_stands_up() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let (body, root, h) = character(&mut d, [12., 2.2, 0.]);
    walk(&mut w, &mut d, root, 30, [0., 0.]);
    let head = d.child(body, "Head").unwrap();
    let standing = vector(&d, head, "Position")[1];
    d.set_property(h, "Ragdoll", Value::Bool(true)).unwrap();
    // A push so it topples instead of balancing on its feet.
    let torso = d.child(body, "UpperTorso").unwrap();
    walk(&mut w, &mut d, root, 1, [0., 0.]);
    assert!(w.is_ragdolled(h));
    d.set_property(
        torso,
        "AssemblyLinearVelocity",
        Value::Vector3([0., 0., 8.]),
    )
    .unwrap();
    walk(&mut w, &mut d, root, 360, [0., 0.]);
    assert!(vector(&d, head, "Position")[1] < standing - 1.5);
    for (parent, child, low, high) in [
        ("LeftUpperArm", "LeftLowerArm", -20., 155.),
        ("RightUpperArm", "RightLowerArm", -20., 155.),
        ("LeftUpperLeg", "LeftLowerLeg", -155., 20.),
        ("RightUpperLeg", "RightLowerLeg", -155., 20.),
    ] {
        let angle = bend(&d, body, parent, child);
        assert!(angle > low && angle < high, "{child} bent {angle}");
    }
    for &part in d.children(body) {
        if part == root || d.class(part) != Some(C::Part) {
            continue;
        }
        let p = vector(&d, part, "Position");
        let v = Vector::from_array(vector(&d, part, "AssemblyLinearVelocity"));
        let torso_at = Vector::from_array(vector(&d, torso, "Position"));
        assert!(
            Vector::from_array(p).distance(torso_at) < 3.5,
            "detached {p:?}"
        );
        assert!(p[1] > -0.5, "fell through the floor {p:?}");
        assert!(v.length() < 1.5, "still jittering {v:?}");
    }
    d.set_property(h, "Ragdoll", Value::Bool(false)).unwrap();
    walk(&mut w, &mut d, root, 30, [0., 0.]);
    assert!(!w.is_ragdolled(h));
    assert_eq!(d.property(head, "Anchored"), Some(&Value::Bool(true)));
    assert_eq!(d.property(root, "CanCollide"), Some(&Value::Bool(true)));
    assert!((vector(&d, head, "Position")[1] - standing).abs() < 0.3);
}
#[test]
fn death_ragdolls_then_respawns_standing() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let (_, root, h) = character(&mut d, [12., 2.2, 0.]);
    walk(&mut w, &mut d, root, 30, [0., 0.]);
    d.set_property(h, "Health", Value::Number(0.)).unwrap();
    walk(&mut w, &mut d, root, 90, [0., 0.]);
    assert!(w.is_ragdolled(h));
    walk(&mut w, &mut d, root, 150, [0., 0.]);
    assert!(!w.is_ragdolled(h));
    assert_eq!(d.property(h, "Health"), Some(&Value::Number(100.)));
    assert_eq!(d.property(h, "Ragdoll"), Some(&Value::Bool(false)));
}
#[test]
fn character_climbs_stairs_up_to_step_height() {
    for (height, climbs) in [(0.8, true), (0., false)] {
        let mut d = DataModel::new();
        let mut w = World::default();
        let (_, root, h) = character(&mut d, [12., 2.2, 0.]);
        d.set_property(h, "StepHeight", Value::Number(height))
            .unwrap();
        for i in 0..4 {
            let top = 0.6 * (i + 1) as f32;
            slab(&mut d, [12., top * 0.5, -5. - i as f32 * 2.], [8., top, 2.]);
        }
        walk(&mut w, &mut d, root, 28, [0., -1.]);
        let y = vector(&d, root, "Position")[1];
        assert_eq!(y > 3., climbs, "StepHeight {height}: y = {y}");
    }
}
#[test]
fn character_does_not_slide_on_walkable_slopes() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let ramp = slab(&mut d, [0., 4., 0.], [20., 1., 20.]);
    d.set_property(ramp, "Rotation", Value::Vector3([30., 0., 0.]))
        .unwrap();
    let (_, root, _) = character(&mut d, [0., 9., 0.]);
    walk(&mut w, &mut d, root, 120, [0., 0.]);
    let before = Vector::from_array(vector(&d, root, "Position"));
    walk(&mut w, &mut d, root, 120, [0., 0.]);
    let after = Vector::from_array(vector(&d, root, "Position"));
    assert!(before.distance(after) < 0.05, "{before:?} {after:?}");
}
#[test]
fn character_rides_a_moving_platform() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let platform = slab(&mut d, [0., 4., 0.], [8., 1., 8.]);
    let (_, root, _) = character(&mut d, [0., 6.7, 0.]);
    walk(&mut w, &mut d, root, 60, [0., 0.]);
    for i in 1..=60 {
        let x = i as f32 * 0.15;
        d.set_property(platform, "Position", Value::Vector3([x, 4. + x * 0.25, 0.]))
            .unwrap();
        walk(&mut w, &mut d, root, 1, [0., 0.]);
    }
    walk(&mut w, &mut d, root, 10, [0., 0.]);
    let p = vector(&d, root, "Position");
    assert!((p[0] - 9.).abs() < 0.3, "left behind: {p:?}");
    assert!((p[1] - 8.75).abs() < 0.3, "not on top: {p:?}");
}
#[test]
fn hinge_limits_and_connected_collision() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let base = slab(&mut d, [0., 20., 0.], [1., 1., 1.]);
    let arm = block(&mut d, [0., 20., 3.]);
    d.set_property(arm, "Size", Value::Vector3([1., 1., 2.]))
        .unwrap();
    run(&mut w, &mut d, 1);
    d.set_property(arm, "Position", Value::Vector3([0., 20., 3.]))
        .unwrap();
    run(&mut w, &mut d, 1);
    let a = Attachment {
        part: base,
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    let b = Attachment {
        part: arm,
        offset: [0., 0., -3.],
        rotation: [0.; 3],
    };
    let options = JointOptions {
        limits: Some([-0.5, 0.5]),
        collide: false,
        ..Default::default()
    };
    assert!(w
        .attach_with(a, b, Joint::Hinge([1., 0., 0.]), &options)
        .is_some());
    run(&mut w, &mut d, 360);
    let angle = vector(&d, arm, "Rotation")[0];
    // Gravity pulls the free end down until the limit holds it.
    assert!(angle.abs() > 20. && angle.abs() < 36., "{angle}");
}

#[test]
fn driven_vehicle_accelerates_steers_brakes_and_resists_rolling() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let id = block(&mut d, [40., 1.6, 0.]);
    d.set_property(id, "Size", Value::Vector3([4., 1., 7.]))
        .unwrap();
    let car = d.create(C::Vehicle, id).unwrap();
    let set = |d: &mut DataModel, key, value| d.set_property(car, key, value).unwrap();
    set(&mut d, "MotorPower", Value::Number(900.));
    set(&mut d, "MaxSpeed", Value::Number(30.));
    run(&mut w, &mut d, 120);
    let start = vector(&d, id, "Position");
    set(&mut d, "Throttle", Value::Number(1.));
    run(&mut w, &mut d, 120);
    let fast = vector(&d, id, "AssemblyLinearVelocity")[2];
    assert!(
        vector(&d, id, "Position")[2] < start[2] - 3.,
        "forward is -Z"
    );
    assert!(fast < -5. && fast > -33., "{fast}");
    set(&mut d, "Steering", Value::Number(0.5));
    run(&mut w, &mut d, 90);
    assert!(
        vector(&d, id, "Position")[0] > start[0] + 0.5,
        "turns right"
    );
    set(&mut d, "Steering", Value::Number(0.));
    set(&mut d, "Throttle", Value::Number(0.));
    set(&mut d, "HandBrake", Value::Bool(true));
    run(&mut w, &mut d, 360);
    let speed = Vector::from_array(vector(&d, id, "AssemblyLinearVelocity")).length();
    assert!(speed < 2., "handbrake left {speed}");
    set(&mut d, "HandBrake", Value::Bool(false));
    set(&mut d, "RollResistance", Value::Number(3.));
    d.set_property(id, "AssemblyAngularVelocity", Value::Vector3([0., 0., 3.]))
        .unwrap();
    run(&mut w, &mut d, 360);
    let [x, y, z] = vector(&d, id, "Rotation").map(f32::to_radians);
    let up = Rotation::from_euler(EulerRot::XYZ, x, y, z) * Vector::Y;
    assert!(up.y > 0.95, "rolled over: {up:?}");
}

#[test]
fn path_goes_around_a_wall_and_follows_obstacle_changes() {
    let mut d = DataModel::new();
    let mut w = World::default();
    // Wall across the straight route, open only at its ends.
    let wall = slab(&mut d, [30., 3., 0.], [16., 6., 2.]);
    let agent = Agent::default();
    let ignore = BTreeSet::new();
    let ends = ([30., 2., -10.], [30., 2., 10.]);
    w.refresh_queries(&d);
    let around = w.find_path(ends.0, ends.1, &agent, &ignore);
    assert!(!around.is_empty(), "no route");
    assert!(around.iter().any(|p| (p[0] - 30.).abs() > 8.), "{around:?}");
    for pair in around.windows(2) {
        // No segment crosses the wall.
        for i in 0..=20 {
            let t = i as f32 / 20.;
            let x = pair[0][0] + (pair[1][0] - pair[0][0]) * t;
            let z = pair[0][2] + (pair[1][2] - pair[0][2]) * t;
            assert!(!((x - 30.).abs() < 8.5 && z.abs() < 1.5), "{around:?}");
        }
    }
    d.destroy(wall).unwrap();
    w.refresh_queries(&d);
    let straight = w.find_path(ends.0, ends.1, &agent, &ignore);
    assert!(
        straight.iter().all(|p| (p[0] - 30.).abs() < 0.6),
        "{straight:?}"
    );
    assert!(w.line_of_sight(
        [30., 3., -10.],
        [0., 0., 1.],
        [30., 3., 10.],
        (50., 1.),
        &ignore
    ));
    assert!(!w.line_of_sight(
        [30., 3., -10.],
        [0., 0., -1.],
        [30., 3., 10.],
        (50., 1.),
        &ignore
    ));
    slab(&mut d, [30., 3., 0.], [16., 6., 2.]);
    w.refresh_queries(&d);
    assert!(!w.line_of_sight(
        [30., 3., -10.],
        [0., 0., 1.],
        [30., 3., 10.],
        (50., 1.),
        &ignore
    ));
}

#[test]
fn hinge_angles_are_measured_between_attachment_frames() {
    // Limits of zero force the two attachment frames to line up, so turning one of them
    // by a quarter turn about the hinge axis must turn the free part by the same amount.
    for (first, second, expected) in [(0., 90., -90.), (90., 0., 90.), (30., 30., 0.)] {
        let mut d = DataModel::new();
        let post = block(&mut d, [0., 10., 0.]);
        d.set_property(post, "Anchored", Value::Bool(true)).unwrap();
        let door = block(&mut d, [6., 10., 0.]);
        let mut pins = vec![];
        for (part, name, yaw) in [(post, "A", first), (door, "B", second)] {
            let pin = d.create(C::Attachment, part).unwrap();
            d.set_name(pin, name).unwrap();
            d.set_property(pin, "Rotation", Value::Vector3([0., yaw, 0.]))
                .unwrap();
            pins.push(d.path_of(pin).unwrap());
        }
        let hinge = d.create(C::HingeConstraint, post).unwrap();
        for (key, value) in [
            ("Attachment0", Value::Text(pins[0].clone())),
            ("Attachment1", Value::Text(pins[1].clone())),
            ("Axis", Value::Vector3([0., 1., 0.])),
            ("LimitsEnabled", Value::Bool(true)),
            ("LowerAngle", Value::Number(0.)),
            ("UpperAngle", Value::Number(0.)),
            ("CollideConnected", Value::Bool(false)),
        ] {
            d.set_property(hinge, key, value).unwrap();
        }
        let mut w = World::default();
        run(&mut w, &mut d, 180);
        let turn = w.sim.bodies[w.links[&door].body].rotation();
        let (yaw, _, _) = turn.to_euler(EulerRot::YXZ);
        assert!(
            (yaw.to_degrees() - expected).abs() < 3.,
            "{first}/{second}: {}",
            yaw.to_degrees()
        );
    }
}

#[test]
fn vehicle_wheels_are_visible_spin_and_steer() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let ground = block(&mut d, [0., -1., 0.]);
    d.set_property(ground, "Size", Value::Vector3([400., 2., 400.]))
        .unwrap();
    d.set_property(ground, "Anchored", Value::Bool(true))
        .unwrap();
    let body = block(&mut d, [0., 4., 0.]);
    d.set_property(body, "Size", Value::Vector3([6., 2., 10.]))
        .unwrap();
    let car = d.create(C::Vehicle, body).unwrap();
    d.set_property(car, "MotorPower", Value::Number(2000.))
        .unwrap();
    d.set_property(car, "Travel", Value::Number(2.)).unwrap();
    let mut w = World::default();
    run(&mut w, &mut d, 90);
    let part = |d: &DataModel, name: &str| d.child(ws, name).expect("wheel part");
    let turn = |d: &DataModel, name: &str| {
        let [x, y, z] = vector(d, part(d, name), "Rotation").map(f32::to_radians);
        Rotation::from_euler(EulerRot::XYZ, x, y, z)
    };
    let names = ["FrontLeft", "FrontRight", "RearLeft", "RearRight"];
    for side in names {
        part(&d, &format!("{side}Wheel"));
    }
    let start = vector(&d, part(&d, "RearLeftWheel"), "Position");
    let before = turn(&d, "RearLeftSpoke");
    d.set_property(car, "Throttle", Value::Number(1.)).unwrap();
    // Parked wheels hold still; measure the spin once the car is rolling.
    assert!(turn(&d, "RearLeftSpoke").angle_between(before) < 0.01);
    run(&mut w, &mut d, 60);
    let rolling = turn(&d, "RearLeftSpoke");
    run(&mut w, &mut d, 7);
    assert!(turn(&d, "RearLeftSpoke").angle_between(rolling) > 0.1);
    let moved = vector(&d, part(&d, "RearLeftWheel"), "Position");
    assert!(moved[2] < start[2] - 0.5, "{start:?} {moved:?}");
    d.set_property(car, "Throttle", Value::Number(0.)).unwrap();
    d.set_property(car, "Steering", Value::Number(1.)).unwrap();
    run(&mut w, &mut d, 90);
    // Axles are the tyre's local Y; only the front pair leaves the rear axle's direction.
    let axle = |name: &str| turn(&d, name) * Vector::Y;
    assert!(axle("FrontLeftWheel").angle_between(axle("RearLeftWheel")) > 0.2);
    assert!(axle("RearRightWheel").angle_between(axle("RearLeftWheel")) < 0.05);
    d.destroy(car).unwrap();
    run(&mut w, &mut d, 2);
    assert!(d.child(ws, "FrontLeftWheel").is_none());
}

#[test]
fn npc_move_to_walks_jumps_a_wall_and_restores_its_parts() {
    let build = |auto_jump: bool| {
        let mut d = DataModel::new();
        let ws = d.service(C::Workspace);
        let fixed = |d: &mut DataModel, pos, size| {
            let id = block(d, pos);
            d.set_property(id, "Size", Value::Vector3(size)).unwrap();
            d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
            id
        };
        fixed(&mut d, [0., -1., 0.], [200., 2., 200.]);
        // Too tall to step over, low enough to jump.
        fixed(&mut d, [0., 1.5, -10.], [80., 3., 1.]);
        let model = d.create(C::Model, ws).unwrap();
        let root = d.create(C::Part, model).unwrap();
        d.set_name(root, "HumanoidRootPart").unwrap();
        d.set_property(root, "Size", Value::Vector3([2., 4., 1.]))
            .unwrap();
        d.set_property(root, "Position", Value::Vector3([0., 2.05, 0.]))
            .unwrap();
        d.set_property(root, "Anchored", Value::Bool(true)).unwrap();
        let head = d.create(C::Part, model).unwrap();
        d.set_property(head, "Size", Value::Vector3([1.; 3]))
            .unwrap();
        d.set_property(head, "Position", Value::Vector3([0., 4.6, 0.]))
            .unwrap();
        d.set_property(head, "Anchored", Value::Bool(true)).unwrap();
        let h = d.create(C::Humanoid, model).unwrap();
        d.set_property(h, "AutoJump", Value::Bool(auto_jump))
            .unwrap();
        d.set_property(h, "MoveTarget", Value::Vector3([4., 2., -20.]))
            .unwrap();
        d.set_property(h, "Moving", Value::Bool(true)).unwrap();
        (d, root, head, h)
    };
    let (mut d, root, head, h) = build(true);
    let mut w = World::default();
    let mut highest = 0f32;
    for _ in 0..600 {
        run(&mut w, &mut d, 1);
        highest = highest.max(vector(&d, root, "Position")[1]);
    }
    let end = vector(&d, root, "Position");
    assert!(
        (end[0] - 4.).abs() < 0.5 && (end[2] + 20.).abs() < 0.5,
        "{end:?}"
    );
    assert!(highest > 4.5, "never jumped: {highest}");
    let above = vector(&d, head, "Position");
    assert!((above[1] - end[1] - 2.55).abs() < 0.05, "{above:?} {end:?}");
    assert_eq!(d.property(h, "Moving"), Some(&Value::Bool(false)));
    assert!(w.sim.bodies[w.links[&root].body].is_fixed());

    // Without jumping the wall stops it until the eight second timeout.
    let (mut d, root, _, h) = build(false);
    let mut w = World::default();
    run(&mut w, &mut d, 1100);
    assert!(vector(&d, root, "Position")[2] > -10.);
    assert_eq!(d.property(h, "Moving"), Some(&Value::Bool(false)));
}

#[test]
fn jump_paths_cross_a_ledge_that_walking_paths_cannot() {
    let mut d = DataModel::new();
    // Only what is built below: the default Baseplate would offer a way around the ledge and
    // the default SpawnLocation would cover the start.
    clear_workspace(&mut d);
    for (pos, size) in [
        ([0., -1., 0.], [60., 2., 60.]),
        ([0., 1.5, -10.], [60., 3., 4.]),
    ] {
        let id = block(&mut d, pos);
        d.set_property(id, "Size", Value::Vector3(size)).unwrap();
        d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    }
    let mut w = World::default();
    w.sync(&d);
    w.refresh_queries(&d);
    let find = |jump| {
        let agent = Agent {
            jump,
            ..Default::default()
        };
        w.find_path([0., 1., 0.], [0., 1., -20.], &agent, &Default::default())
    };
    assert!(find(0.).is_empty());
    let path = find(5.);
    assert!(path.iter().any(|p| (p[1] - 3.).abs() < 0.1), "{path:?}");
}

/// `cargo test --release -p purna_physics nav_cost -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn nav_cost() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    clear_workspace(&mut d);
    let add = |d: &mut DataModel, pos: [f32; 3], size: [f32; 3]| {
        let id = d.create(C::Part, ws).unwrap();
        d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
        d.set_property(id, "Size", Value::Vector3(size)).unwrap();
        d.set_property(id, "Position", Value::Vector3(pos)).unwrap();
    };
    add(&mut d, [0., -1., 0.], [600., 2., 600.]);
    // Staggered walls every 16 studs force the route to weave.
    for i in 0..16 {
        let x = -120. + i as f32 * 16.;
        let z = if i % 2 == 0 { -12. } else { 12. };
        add(&mut d, [x, 4., z], [2., 8., 60.]);
    }
    let mut w = World::default();
    w.refresh_queries(&d);
    println!("| path length | time ms | waypoints |");
    // Goals in the open: walls stand every 16 studs from x = -120.
    for length in [48., 128., 240.] {
        let start = std::time::Instant::now();
        let mut points = 0;
        for _ in 0..5 {
            points = w
                .find_path(
                    [-128., 3., 0.],
                    [-128. + length, 3., 0.],
                    &nav::Agent::default(),
                    &Default::default(),
                )
                .len();
        }
        println!(
            "| {length} studs | {:.2} | {points} |",
            start.elapsed().as_secs_f64() * 200.
        );
    }
}

#[test]
fn streaming_freezes_far_bodies_and_resumes_them() {
    let mut d = DataModel::new();
    let player = spawn(&mut d);
    let far = block(&mut d, [500., 20., 0.]);
    let near = block(&mut d, [20., 20., 0.]);
    let ws = d.service(C::Workspace);
    d.set_property(ws, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    d.set_property(ws, "StreamingTargetRadius", Value::Number(100.))
        .unwrap();
    let mut w = World::default();
    for _ in 0..30 {
        w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    }
    assert_eq!(vector(&d, far, "Position")[1], 20.);
    assert!(vector(&d, near, "Position")[1] < 19.);
    d.set_property(ws, "StreamingEnabled", Value::Bool(false))
        .unwrap();
    for _ in 0..30 {
        w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    }
    assert!(vector(&d, far, "Position")[1] < 19.);
}
#[test]
fn anchored_parts_beyond_the_body_limit_still_collide() {
    let mut d = DataModel::new();
    for i in 0..6100 {
        let id = block(&mut d, [i as f32 * 3., 0., 0.]);
        d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    }
    let mut w = World::default();
    w.refresh_queries(&d);
    assert!(w.raycast([6099. * 3., 10., 0.], [0., -20., 0.]).is_some());
}

#[test]
fn distant_goals_behind_staggered_walls_are_still_reached() {
    let mut d = DataModel::new();
    let mut add = |pos: [f32; 3], size: [f32; 3]| {
        let id = block(&mut d, pos);
        d.set_property(id, "Size", Value::Vector3(size)).unwrap();
        d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
    };
    add([0., -1., 0.], [600., 2., 600.]);
    for i in 0..16 {
        let z = if i % 2 == 0 { -12. } else { 12. };
        add([-120. + i as f32 * 16., 4., z], [2., 8., 60.]);
    }
    let mut w = World::default();
    w.refresh_queries(&d);
    let path = w.find_path(
        [-128., 3., 0.],
        [112., 3., 0.],
        &nav::Agent::default(),
        &Default::default(),
    );
    assert!(path.len() > 2, "{path:?}");
}

/// `cargo test --release -p purna_physics stream_cost -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn stream_cost() {
    println!("| 6000 falling parts over 600 x 450 studs | frame ms |");
    for streaming in [false, true] {
        let mut d = DataModel::new();
        let player = spawn(&mut d);
        for i in 0..6000 {
            block(
                &mut d,
                [
                    (i % 100) as f32 * 6. - 300.,
                    8.,
                    (i / 100) as f32 * 7.5 - 225.,
                ],
            );
        }
        let ws = d.service(C::Workspace);
        d.set_property(ws, "StreamingEnabled", Value::Bool(streaming))
            .unwrap();
        d.set_property(ws, "StreamingTargetRadius", Value::Number(128.))
            .unwrap();
        let mut w = World::default();
        // The first frame builds every body and is not part of the steady cost.
        w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
        let start = std::time::Instant::now();
        for _ in 0..30 {
            w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
        }
        println!(
            "| streaming {} | {:.2} |",
            if streaming { "128 studs" } else { "off" },
            start.elapsed().as_secs_f64() * 1000. / 30.
        );
    }
}

#[test]
fn anchored_frozen_part_rejoins_queries_and_deletion_forgets_stream_state() {
    let mut d = DataModel::new();
    let player = spawn(&mut d);
    let far = block(&mut d, [500., 20., 0.]);
    let ws = d.service(C::Workspace);
    d.set_property(ws, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    d.set_property(ws, "StreamingTargetRadius", Value::Number(100.))
        .unwrap();
    let mut w = World::default();
    w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    assert!(w.frozen.contains(&far));
    d.set_property(far, "Anchored", Value::Bool(true)).unwrap();
    w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    assert!(w.sim.bodies[w.links[&far].body].is_enabled());
    assert!(!w.frozen.contains(&far));
    d.set_property(far, "Anchored", Value::Bool(false)).unwrap();
    w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    assert!(w.frozen.contains(&far));
    d.destroy(far).unwrap();
    w.advance(&mut d, Some(player), 1. / 60., [0.; 2], false);
    assert!(!w.frozen.contains(&far));
}

#[test]
fn jump_path_and_auto_jump_cross_a_short_gap() {
    let mut d = DataModel::new();
    clear_workspace(&mut d);
    let ws = d.service(C::Workspace);
    for z in [0., 12.] {
        let floor = block(&mut d, [0., -1., z]);
        d.set_property(floor, "Size", Value::Vector3([12., 2., 10.5]))
            .unwrap();
        d.set_property(floor, "Anchored", Value::Bool(true))
            .unwrap();
    }
    let mut w = World::default();
    w.sync(&d);
    w.refresh_queries(&d);
    let find = |jump| {
        w.find_path(
            [0., 1., 0.],
            [0., 1., 12.],
            &Agent {
                jump,
                ..Default::default()
            },
            &Default::default(),
        )
    };
    assert!(find(0.).is_empty());
    let path = find(5.);
    assert!(path.iter().any(|p| p[1] > 1.), "{path:?}");
    let model = d.create(C::Model, ws).unwrap();
    let root = d.create(C::Part, model).unwrap();
    d.set_name(root, "HumanoidRootPart").unwrap();
    d.set_property(root, "Size", Value::Vector3([2., 4., 1.]))
        .unwrap();
    d.set_property(root, "Position", Value::Vector3([0., 2.05, 0.]))
        .unwrap();
    d.set_property(root, "Anchored", Value::Bool(true)).unwrap();
    let h = d.create(C::Humanoid, model).unwrap();
    d.set_property(h, "MoveTarget", Value::Vector3([0., 2., 12.]))
        .unwrap();
    d.set_property(h, "Moving", Value::Bool(true)).unwrap();
    d.set_property(h, "AutoJump", Value::Bool(true)).unwrap();
    let mut highest = 0f32;
    for _ in 0..360 {
        run(&mut w, &mut d, 1);
        highest = highest.max(vector(&d, root, "Position")[1]);
    }
    let end = vector(&d, root, "Position");
    assert!(
        highest > 3. && end[2] > 11. && end[1] > 1.,
        "{highest} {end:?}"
    );
}

#[test]
fn water_slows_the_fall_and_holding_jump_swims_up() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let water = d.create(C::Water, ws).unwrap();
    d.set_property(water, "Size", Value::Vector3([40., 40., 40.]))
        .unwrap();
    d.set_property(water, "Position", Value::Vector3([0., 30., 0.]))
        .unwrap();
    let body = d.create(C::Part, ws).unwrap();
    d.set_property(body, "Position", Value::Vector3([0., 30., 0.]))
        .unwrap();
    d.set_property(body, "Anchored", Value::Bool(false))
        .unwrap();
    let mut p = World::default();
    let height = |d: &DataModel| match d.property(body, "Position") {
        Some(Value::Vector3([_, y, _])) => *y,
        _ => panic!("no position"),
    };
    for _ in 0..60 {
        p.advance(&mut d, Some(body), 1. / 60., [0.; 2], false);
    }
    let sunk = height(&d);
    assert!(p.swimming());
    assert!((24. ..29.).contains(&sunk), "slow sink, got {sunk}");
    for _ in 0..20 {
        p.advance(&mut d, Some(body), 1. / 60., [0.; 2], true);
    }
    assert!(height(&d) > sunk + 4.);
}

#[test]
fn a_light_loose_part_floats_at_the_water_surface() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let water = d.create(C::Water, ws).unwrap();
    d.set_property(water, "Size", Value::Vector3([40., 20., 40.]))
        .unwrap();
    d.set_property(water, "Position", Value::Vector3([0., 30., 0.]))
        .unwrap();
    let part = d.create(C::Part, ws).unwrap();
    d.set_property(part, "Size", Value::Vector3([4.; 3]))
        .unwrap();
    d.set_property(part, "Position", Value::Vector3([0., 34., 0.]))
        .unwrap();
    d.set_property(part, "Anchored", Value::Bool(false))
        .unwrap();
    let mut p = World::default();
    for _ in 0..600 {
        p.advance(&mut d, None, 1. / 60., [0.; 2], false);
    }
    let Some(Value::Vector3([_, y, _])) = d.property(part, "Position") else {
        panic!("no position")
    };
    // The surface is at 40: a floating part rises to it instead of sinking to 20.
    assert!((37. ..43.).contains(y), "got {y}");
}

#[test]
fn falling_body_generates_surface_impact_and_decay() {
    let mut d = DataModel::new();
    clear_workspace(&mut d);
    let water = d.create(C::Water, d.service(C::Workspace)).unwrap();
    d.set_property(water, "Position", Value::Vector3([0., 0., 0.]))
        .unwrap();
    let body = block(&mut d, [0., 7., 0.]);
    let mut world = World::default();
    for _ in 0..90 {
        run(&mut world, &mut d, 1);
        if !d.water.waves.is_empty() {
            break;
        }
    }
    let hit = d.water.waves.first().expect("impact");
    assert_eq!((hit.body, hit.water), (body, water));
    assert!(hit.strength > 0.05);

    let mut quiet = DataModel::new();
    quiet.water.strike(water, body, [0.; 2], 1., 1., 1.);
    assert!(hit.strength > quiet.water.waves[0].strength);
    quiet.water.advance(0.5);
    assert!(
        quiet.water.height(water, [6., 0.], 12., 1.).abs()
            > quiet.water.height(water, [6., 0.], 1., 1.).abs()
    );
    quiet.water.advance(3.);
    assert!(quiet.water.waves.is_empty());
}

#[test]
fn grounded_water_spreads_conserves_volume_and_stops_at_a_wall() {
    let mut d = DataModel::new();
    let lake = d.create(C::Water, d.service(C::Workspace)).unwrap();
    d.set_property(lake, "Position", Value::Vector3([40., 2., 0.]))
        .unwrap();
    let wall = block(&mut d, [50., 2., 0.]);
    d.set_property(wall, "Anchored", Value::Bool(true)).unwrap();
    d.set_property(wall, "Size", Value::Vector3([2., 8., 40.]))
        .unwrap();
    let mut world = World::default();
    run(&mut world, &mut d, 240);
    let [x, y, z] = vector(&d, lake, "Size");
    let p = vector(&d, lake, "Position");
    assert!(x > 16. && z > 16. && y < 4.);
    assert!((x * y * z - 1024.).abs() < 0.01);
    assert!(p[0] + x * 0.5 <= 49.001 && (p[1] - y * 0.5).abs() < 0.001);
}
#[test]
fn water_swell_carries_a_floating_part_up_and_down() {
    let mut d = DataModel::new();
    let lake = d.create(C::Water, d.service(C::Workspace)).unwrap();
    d.set_property(lake, "Position", Value::Vector3([0., 20., 0.]))
        .unwrap();
    d.set_property(lake, "Size", Value::Vector3([60., 12., 60.]))
        .unwrap();
    d.set_property(lake, "ImpactStrength", Value::Number(0.))
        .unwrap();
    let part = block(&mut d, [0., 26., 0.]);
    let mut world = World::default();
    run(&mut world, &mut d, 600);
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for _ in 0..240 {
        run(&mut world, &mut d, 2);
        let y = vector(&d, part, "Position")[1];
        low = low.min(y);
        high = high.max(y);
    }
    assert!(
        high - low > 0.32 && low > 23. && high < 29.,
        "{low} .. {high}"
    );
}

#[test]
fn water_current_carries_swimmers_and_floating_bodies() {
    for player in [false, true] {
        let mut d = DataModel::new();
        let lake = d.create(C::Water, d.service(C::Workspace)).unwrap();
        d.set_property(lake, "Size", Value::Vector3([80., 20., 80.]))
            .unwrap();
        d.set_property(lake, "Position", Value::Vector3([0., 20., 0.]))
            .unwrap();
        d.set_property(lake, "CurrentSpeed", Value::Number(8.))
            .unwrap();
        d.set_property(lake, "CurrentDirection", Value::Number(90.))
            .unwrap();
        let id = block(&mut d, [0., 24., 0.]);
        let mut world = World::default();
        for _ in 0..60 {
            world.advance(&mut d, player.then_some(id), 1. / 60., [0.; 2], false);
        }
        let [x, _, z] = vector(&d, id, "Position");
        assert!(z > 1. && x.abs() < 0.2, "{player} {x} {z}");
    }
}

#[test]
fn terrain_water_descends_ramp_routes_around_wall_and_collects_in_basin() {
    let mut d = DataModel::new();
    clear_workspace(&mut d);
    let mut floor = |p, s| {
        let id = block(&mut d, p);
        d.set_property(id, "Anchored", Value::Bool(true)).unwrap();
        d.set_property(id, "Size", Value::Vector3(s)).unwrap();
        id
    };
    floor([0., -1., 0.], [36., 2., 14.]);
    let ramp = floor([-6., 3., 0.], [12., 1., 14.]);
    floor([1., 3., 0.], [1., 10., 5.]);
    floor([12., 2., 0.], [2., 6., 14.]);
    d.set_property(ramp, "Rotation", Value::Vector3([0., 0., -20.]))
        .unwrap();
    let id = d.create(C::Water, d.service(C::Workspace)).unwrap();
    for (key, value) in [
        ("Position", Value::Vector3([-9., 6., 0.])),
        ("Size", Value::Vector3([4., 2., 4.])),
        ("TerrainFlow", Value::Bool(true)),
        ("SpreadDistance", Value::Number(24.)),
        ("SpreadSpeed", Value::Number(16.)),
    ] {
        d.set_property(id, key, value).unwrap();
    }
    let mut w = World::default();
    run(&mut w, &mut d, 1200);
    let g = &d.water.flows[&id];
    let total = g.depth.iter().sum::<f32>() * g.step[0] * g.step[1];
    assert!((total - 32.).abs() < 0.005, "{total}");
    assert!(g.sample(-9., 0.).is_none_or(|(_, top, _)| top < 5.5));
    assert!(g.sample(1., 0.).is_none());
    assert!(
        g.sample(5., 0.).is_some(),
        "water did not reach the far side"
    );
    assert!(g.sample(14., 0.).is_none(), "leaked through dam");
    d.destroy(id).unwrap();
    run(&mut w, &mut d, 2);
    assert!(d.water.flows.is_empty());
}

#[test]
fn impact_splits_opted_in_block_once_and_preserves_volume() {
    let mut d = DataModel::new();
    clear_workspace(&mut d);
    let floor = block(&mut d, [0., -1., 0.]);
    d.set_property(floor, "Anchored", Value::Bool(true))
        .unwrap();
    d.set_property(floor, "Size", Value::Vector3([60., 2., 60.]))
        .unwrap();
    let id = block(&mut d, [0., 8., 0.]);
    d.set_property(id, "BreakImpulse", Value::Number(1.))
        .unwrap();
    let mut world = World::default();
    run(&mut world, &mut d, 150);
    let parts: Vec<_> = d
        .children(d.service(C::Workspace))
        .iter()
        .copied()
        .filter(|&i| d.class(i) == Some(C::Part) && i != floor)
        .collect();
    assert_eq!(parts.len(), 8);
    assert!(parts.contains(&id));
    for i in parts {
        assert_eq!(vector(&d, i, "Size"), [1.; 3]);
        assert_eq!(d.property(i, "BreakImpulse"), Some(&Value::Number(0.)));
    }
}

#[test]
fn spawn_delta_matches_rebuild_and_rechecks_crowded_cells() {
    let mut d = DataModel::new();
    let mut w = World::default();
    w.sync(&d);
    let first = block(&mut d, [0., 30., 0.]);
    assert!(w.append_delta(&d).is_some());
    w.sync(&d);
    let body = w.links[&first].body;
    for _ in 0..63 {
        block(&mut d, [0., 30., 0.]);
    }
    w.sync(&d);
    let extra = block(&mut d, [0., 30., 0.]);
    assert!(w.append_delta(&d).is_none());
    w.sync(&d);
    assert!(!w.links.contains_key(&extra));
    d.set_property(first, "Position", Value::Vector3([10., 30., 0.]))
        .unwrap();
    block(&mut d, [1., 50., 0.]);
    w.sync(&d);
    assert!(w.links.contains_key(&extra));
    assert_eq!(w.links[&first].body, body);
    d.destroy(first).unwrap();
    block(&mut d, [2., 40., 0.]);
    assert!(w.append_delta(&d).is_none());
    w.sync(&d);
    let mut fresh = World::default();
    fresh.sync(&d);
    assert!(w.links.keys().eq(fresh.links.keys()));
}

#[test]
fn contact_deltas_preserve_sorted_event_order() {
    let mut d = DataModel::new();
    let ids: Vec<_> = (0..6).map(|_| block(&mut d, [0.; 3])).collect();
    let pair = |i: usize| (ids[0], ids[i]);
    let old = [pair(1), pair(2), pair(4)];
    let new = [pair(2), pair(3), pair(5)];
    assert_eq!(
        new_pairs(&new, &old).collect::<Vec<_>>(),
        [pair(3), pair(5)]
    );
    assert_eq!(
        new_pairs(&old, &new).collect::<Vec<_>>(),
        [pair(1), pair(4)]
    );
    assert_eq!(new_pairs(&old, &old).count(), 0);
}

#[test]
fn dense_motion_stays_aligned_after_removal_and_reactivation() {
    let mut d = DataModel::new();
    let ids: Vec<_> = (0..540)
        .map(|i| block(&mut d, [i as f32 * 4., 30., 0.]))
        .collect();
    let mut w = World::default();
    run(&mut w, &mut d, 1);
    d.destroy(ids[31]).unwrap();
    d.set_property(ids[7], "Anchored", Value::Bool(true))
        .unwrap();
    run(&mut w, &mut d, 1);
    assert!(!w.mobile.contains(&ids[7]));
    d.set_property(ids[7], "Anchored", Value::Bool(false))
        .unwrap();
    run(&mut w, &mut d, 1);
    assert!(w.mobile.contains(&ids[7]));
    assert!(!w.mobile.contains(&ids[31]));
    for (i, &id) in ids.iter().enumerate().filter(|(i, _)| *i != 31) {
        let pos = vector(&d, id, "Position");
        assert_eq!(pos[0], i as f32 * 4.);
        assert!(pos[1] < 30.);
        assert!(vector(&d, id, "AssemblyLinearVelocity")[1] < 0.);
    }
}

#[test]
fn enabling_contacts_does_not_replay_existing_overlaps() {
    let mut d = DataModel::new();
    let mut w = World::default();
    let a = block(&mut d, [12., 5., 0.]);
    let b = block(&mut d, [12., 5., 0.]);
    d.set_property(a, "Anchored", Value::Bool(true)).unwrap();
    d.set_property(a, "CanCollide", Value::Bool(false)).unwrap();
    w.report_contacts(false);
    run(&mut w, &mut d, 1);
    assert!(w.events().is_empty());
    w.report_contacts(true);
    run(&mut w, &mut d, 1);
    assert!(w.events().is_empty());
    d.destroy(b).unwrap();
    run(&mut w, &mut d, 1);
    assert_eq!(w.events(), [Touch::TouchEnded((a, b))]);
}

#[test]
fn fracture_without_touch_subscribers() {
    let mut d = DataModel::new();
    clear_workspace(&mut d);
    let floor = block(&mut d, [0., -1., 0.]);
    d.set_property(floor, "Anchored", Value::Bool(true))
        .unwrap();
    d.set_property(floor, "Size", Value::Vector3([60., 2., 60.]))
        .unwrap();
    let id = block(&mut d, [0., 8., 0.]);
    d.set_property(id, "BreakImpulse", Value::Number(1.))
        .unwrap();
    let mut world = World::default();
    world.report_contacts(false);
    run(&mut world, &mut d, 150);
    let parts: Vec<_> = d
        .children(d.service(C::Workspace))
        .iter()
        .copied()
        .filter(|&i| d.class(i) == Some(C::Part) && i != floor)
        .collect();
    assert_eq!(parts.len(), 8);
    assert!(world.events().is_empty());
}
