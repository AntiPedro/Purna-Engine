//! Dynamic body archetype. Rows stay in entity order for reproducible publication.
use super::schedule::{Access, Schedule};
use super::*;
use rayon::prelude::*;
const BODIES: u64 = 1;
const TRANSFORMS: u64 = 2;
const VELOCITIES: u64 = 4;
const POST_STEP: Schedule<2> = Schedule::new([
    Access {
        reads: BODIES,
        writes: TRANSFORMS,
    },
    Access {
        reads: BODIES,
        writes: VELOCITIES,
    },
]);

type PoseSample = (Vector, Rotation);
type Pair3 = [[f32; 3]; 2];

#[derive(Default)]
pub(super) struct Motion {
    ids: Vec<InstanceId>,
    handles: Vec<RigidBodyHandle>,
    previous: Vec<Option<PoseSample>>,
    awake: Vec<usize>,
    transforms: Vec<Pair3>,
    velocities: Vec<Pair3>,
}

impl Motion {
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
    pub fn contains(&self, id: &InstanceId) -> bool {
        self.ids.binary_search(id).is_ok()
    }
    pub fn iter(&self) -> std::slice::Iter<'_, InstanceId> {
        self.ids.iter()
    }

    pub fn remove(&mut self, id: &InstanceId) {
        if let Ok(i) = self.ids.binary_search(id) {
            self.ids.remove(i);
            self.handles.remove(i);
            self.previous.remove(i);
        }
    }
    pub fn retain(&mut self, live: &BTreeSet<InstanceId>) {
        let mut out = 0;
        for i in 0..self.len() {
            if live.contains(&self.ids[i]) {
                self.ids[out] = self.ids[i];
                self.handles[out] = self.handles[i];
                self.previous[out] = self.previous[i];
                out += 1;
            }
        }
        self.ids.truncate(out);
        self.handles.truncate(out);
        self.previous.truncate(out);
    }
    pub fn insert(&mut self, id: InstanceId, handle: RigidBodyHandle) {
        match self.ids.binary_search(&id) {
            Ok(i) => {
                if self.handles[i] != handle {
                    self.handles[i] = handle;
                    self.previous[i] = None;
                }
            }
            Err(i) => {
                self.ids.insert(i, id);
                self.handles.insert(i, handle);
                self.previous.insert(i, None);
            }
        }
    }

    pub fn snapshot(&mut self, bodies: &RigidBodySet) {
        for (slot, &handle) in self.previous.iter_mut().zip(&self.handles) {
            let body = &bodies[handle];
            if body.is_enabled() && !body.is_sleeping() {
                *slot = Some((body.translation(), *body.rotation()));
            } else {
                *slot = None;
            }
        }
    }
    pub fn interpolated<'a>(
        &'a self,
        bodies: &'a RigidBodySet,
        t: f32,
    ) -> impl Iterator<Item = (InstanceId, [f32; 3], [f32; 4])> + 'a {
        self.ids.iter().enumerate().filter_map(move |(i, &id)| {
            let (pos, rot) = self.previous[i]?;
            let rb = &bodies[self.handles[i]];
            if rb.is_sleeping() || rb.is_fixed() || !rb.is_enabled() {
                return None;
            }
            Some((
                id,
                pos.lerp(rb.translation(), t).to_array(),
                rot.slerp(*rb.rotation(), t).to_array(),
            ))
        })
    }

    pub fn publish(
        &mut self,
        bodies: &RigidBodySet,
        links: &mut BTreeMap<InstanceId, Link>,
        model: &mut DataModel,
    ) {
        self.awake.clear();
        self.awake
            .extend(self.handles.iter().enumerate().filter_map(|(i, &h)| {
                let rb = &bodies[h];
                (rb.is_enabled() && !rb.is_sleeping() && !rb.is_fixed()).then_some(i)
            }));
        let active = &self.awake;
        let n = active.len();
        self.transforms.resize(n, [[0.; 3]; 2]);
        self.velocities.resize(n, [[0.; 3]; 2]);
        let transforms = &mut self.transforms;
        let velocities = &mut self.velocities;
        let handles = &self.handles;
        let pose = |h: RigidBodyHandle| {
            let rb = &bodies[h];
            let (x, y, z) = rb.rotation().to_euler(EulerRot::XYZ);
            [rb.translation().to_array(), [x, y, z].map(f32::to_degrees)]
        };
        let velocity = |h: RigidBodyHandle| {
            let rb = &bodies[h];
            [rb.linvel().to_array(), rb.angvel().to_array()]
        };
        // Read-only physics snapshot, disjoint output columns. Publication is the barrier.
        if n >= 512 && rayon::current_num_threads() > 1 {
            POST_STEP.run([
                &mut || {
                    transforms
                        .par_iter_mut()
                        .zip(active)
                        .with_min_len(256)
                        .for_each(|(dst, &h)| *dst = pose(handles[h]))
                },
                &mut || {
                    velocities
                        .par_iter_mut()
                        .zip(active)
                        .with_min_len(256)
                        .for_each(|(dst, &h)| *dst = velocity(handles[h]))
                },
            ]);
        } else {
            for (i, &row) in active.iter().enumerate() {
                transforms[i] = pose(handles[row]);
                velocities[i] = velocity(handles[row]);
            }
        }
        for (i, &row) in active.iter().enumerate() {
            let id = self.ids[row];
            let [position, rotation] = transforms[i];
            let [linear, angular] = velocities[i];
            let state = [position, rotation, linear, angular];
            let link = links.get_mut(&id).expect("mobile entity has a body");
            if link.last != Some(state) {
                model.publish_motion(id, state);
                link.last = Some(state);
            }
        }
    }
}

#[test]
fn sleeping_rows_leave_both_jobs_and_rejoin_on_wake() {
    let mut d = DataModel::new();
    let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
    d.set_property(id, "Anchored", Value::Bool(false)).unwrap();
    let mut w = World::default();
    w.sync(&d);
    let h = w.links[&id].body;
    w.sim.bodies[h].sleep();
    w.mobile.snapshot(&w.sim.bodies);
    w.mobile.publish(&w.sim.bodies, &mut w.links, &mut d);
    assert!(!w.mobile.awake.iter().any(|&i| w.mobile.ids[i] == id));
    w.sim.bodies[h].set_translation(Vector::new(5., 6., 7.), true);
    w.mobile.publish(&w.sim.bodies, &mut w.links, &mut d);
    assert_eq!(vector(&d, id, "Position"), [5., 6., 7.]);
}
