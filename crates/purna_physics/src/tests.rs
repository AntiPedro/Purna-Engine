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
            },
            Attachment {
                part: b,
                offset: [0.; 3],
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
    };
    let b = Attachment {
        part: block(&mut d, [3., 10., 0.]),
        offset: [0.; 3],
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
