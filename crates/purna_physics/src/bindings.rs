// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Project-owned joints and suspensions are separate from the low-level attach/vehicle API.
use super::*;

type Spec = (Attachment, Attachment, Joint);
#[derive(Default)]
pub(super) struct Bindings {
    weightless: BTreeSet<InstanceId>,
    joints: BTreeMap<InstanceId, (Spec, ImpulseJointHandle)>,
    cars: BTreeMap<InstanceId, ([f32; 3], f32, f32)>,
}
fn number(d: &DataModel, id: InstanceId, key: &str) -> f32 {
    match d.property(id, key) {
        Some(Value::Number(n)) => (*n as f32).clamp(-1e6, 1e6),
        _ => 0.,
    }
}
fn joint(d: &DataModel, id: InstanceId) -> Option<Joint> {
    let length = number(d, id, "Length");
    let axis = vector(d, id, "Axis");
    Some(match d.property(id, "Kind")? {
        Value::Enum(0) => Joint::Weld,
        Value::Enum(1) => Joint::BallSocket,
        Value::Enum(2) => Joint::Hinge(axis),
        Value::Enum(3) => Joint::Prismatic(axis),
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
impl World {
    pub(super) fn apply_massless(&mut self, d: &DataModel) {
        let mut graph = HashMap::<InstanceId, Vec<InstanceId>>::new();
        for ((a, b, j), _) in self.bindings.joints.values() {
            if *j == Joint::Weld {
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
                            if enabled(id) && d.class(id) == Some(C::Constraint) {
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
            let spec = (a, b, kind);
            if let Some((previous, handle)) = old.joints.remove(&id) {
                if previous == spec {
                    self.bindings.joints.insert(id, (spec, handle));
                    continue;
                }
                self.detach(handle);
            }
            if let Some(handle) = self.attach(a, b, kind) {
                self.bindings.joints.insert(id, (spec, handle));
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
            self.bindings.cars.insert(part, spec);
            self.drive(part, n("Force"), n("Steer"), n("Brake"));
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
    assert_eq!(w.links.len(), 6000);
}
