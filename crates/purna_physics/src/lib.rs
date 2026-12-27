// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Persistent, fixed-step Rapier scene. Lengths in studs, angular velocity in rad/s.
use purna_core::{ClassName as C, DataModel, Geometry, InstanceId, Value};
use rapier3d::control::{
    CharacterAutostep, CharacterLength, DynamicRayCastVehicleController,
    KinematicCharacterController, WheelTuning,
};
use rapier3d::{glamx::EulerRot, prelude::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod nav;
mod policy;
mod queries;
mod ragdoll;
mod vehicle;
mod water_flow;
pub use nav::Agent;
pub use npc::CharacterState;
pub use queries::{Search, Volume};
pub const STEP_HZ: u16 = 240;
pub const MAX_SUBSTEPS: u32 = 8;
const STEP: f32 = 1. / STEP_HZ as f32;
const KEYS: [&str; 4] = [
    "Position",
    "Rotation",
    "AssemblyLinearVelocity",
    "AssemblyAngularVelocity",
];
type State = [[f32; 3]; 4];
type Pair = (InstanceId, InstanceId);
#[derive(Debug, PartialEq)]
pub enum Touch {
    Touched(Pair),
    TouchEnded(Pair),
    Died(InstanceId),
}
#[derive(Clone, Copy, PartialEq)]
pub struct Attachment {
    pub part: InstanceId,
    pub offset: [f32; 3],
    /// XYZ Euler degrees, relative to the part. Turns the joint axis with the attachment.
    pub rotation: [f32; 3],
}
impl Attachment {
    pub fn from_model(d: &DataModel, id: InstanceId) -> Option<Self> {
        if d.class(id) != Some(C::Attachment) {
            return None;
        }
        Some(Self {
            part: d.parent(id)?,
            offset: vector(d, id, "Position"),
            rotation: vector(d, id, "Rotation"),
        })
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Joint {
    Weld,
    /// Rigid joint that keeps the parts' relative rotation (XYZ Euler, radians) as authored.
    Fixed([f32; 3]),
    BallSocket,
    Hinge([f32; 3]),
    Prismatic([f32; 3]),
    Cylindrical([f32; 3]),
    Planar([f32; 3]),
    Motor6D {
        offset: [f32; 3],
        rotation: [f32; 3],
        duration: f32,
    },
    Rod(f32),
    Rope(f32),
    Spring {
        length: f32,
        stiffness: f32,
        damping: f32,
    },
}
/// Angle limits and contact behaviour of a `BallSocket` or `Hinge` joint. Angles are radians
/// and zero means both parts have the same orientation.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct JointOptions {
    /// Hinge: lower and upper angle. Ball socket: swing cone half angle in the second value.
    pub limits: Option<[f32; 2]>,
    /// Ball socket only: rotation about the socket axis.
    pub twist: Option<[f32; 2]>,
    /// Ball socket only: the axis the cone is centred on.
    pub axis: [f32; 3],
    /// Whether the two joined parts still collide with each other.
    pub collide: bool,
}
impl Default for JointOptions {
    fn default() -> Self {
        Self {
            limits: None,
            twist: None,
            axis: [1., 0., 0.],
            collide: true,
        }
    }
}
pub struct Hit {
    pub part: InstanceId,
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub distance: f32,
}
#[derive(Clone, Copy)]
struct Motion {
    dir: [f32; 2],
    walk_speed: f32,
    jump_power: f32,
    step_height: f32,
    slope: f32,
}
#[derive(PartialEq)]
struct ShapeKey {
    half: Vector,
    kind: usize,
    mesh: Option<Geometry>,
    fixed: bool,
}
impl ShapeKey {
    fn build(&self) -> SharedShape {
        let h = self.half;
        let block = || SharedShape::cuboid(h.x, h.y, h.z);
        if let Some(g) = &self.mesh {
            let points: Vec<_> = g.iter().map(|p| Vector::from_array(*p) * h * 2.).collect();
            if self.fixed {
                let indices = (0..points.len() as u32)
                    .step_by(3)
                    .map(|i| [i, i + 1, i + 2])
                    .collect();
                return SharedShape::trimesh(points, indices).unwrap_or_else(|_| block());
            }
            return SharedShape::convex_hull(&points).unwrap_or_else(block);
        }
        match self.kind {
            1 if h.max_element() - h.min_element() > 0.001 => {
                let mut points = Vec::with_capacity(266);
                for j in 0..=12 {
                    let angle = j as f32 * std::f32::consts::PI / 12.;
                    let (r, y) = angle.sin_cos();
                    for i in 0..24 {
                        let (x, z) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
                        points.push(Vector::new(r * x, y, r * z) * h);
                        if j == 0 || j == 12 {
                            break;
                        }
                    }
                }
                SharedShape::convex_hull(&points).unwrap_or_else(block)
            }
            1 => SharedShape::ball(h.min_element()),
            2 if (h.x - h.z).abs() > 0.001 => {
                let mut points = Vec::with_capacity(64);
                for i in 0..32 {
                    let (x, z) = (i as f32 * std::f32::consts::TAU / 32.).sin_cos();
                    for y in [-1., 1.] {
                        points.push(Vector::new(x, y, z) * h);
                    }
                }
                SharedShape::convex_hull(&points).unwrap_or_else(block)
            }
            2 => SharedShape::cylinder(h.y, h.x.min(h.z)),
            3 | 4 => {
                let points = [
                    [-1., -1., -1.],
                    [1., -1., -1.],
                    [1., -1., 1.],
                    [-1., -1., 1.],
                    [-1., 1., 1.],
                    [1., 1., 1.],
                ]
                .map(|p| Vector::from_array(p) * h);
                SharedShape::convex_hull(&points[..if self.kind == 3 { 6 } else { 5 }])
                    .unwrap_or_else(block)
            }
            _ => block(),
        }
    }
}
struct Link {
    query: bool,
    density: f32,
    body: RigidBodyHandle,
    col: ColliderHandle,
    key: ShapeKey,
    previous: Option<(Vector, Rotation)>,
    last: Option<State>,
    touch: bool,
    break_impulse: f32,
}
/// Linear difference of two sorted, unique contact lists.
fn new_pairs<'a>(current: &'a [Pair], mut previous: &'a [Pair]) -> impl Iterator<Item = Pair> + 'a {
    current.iter().copied().filter(move |pair| {
        while previous.first().is_some_and(|p| p < pair) {
            previous = &previous[1..];
        }
        previous.first() != Some(pair)
    })
}
mod bindings;
mod npc;
pub struct World {
    groups: policy::Groups,
    cursor: u64,
    hierarchy: u64,
    workspace_len: usize,
    admission_pending: bool,
    mobile: BTreeSet<InstanceId>,
    /// Bodies frozen because they are outside `Workspace.StreamingTargetRadius`.
    frozen: BTreeSet<InstanceId>,
    bindings: bindings::Bindings,
    sim: PhysicsWorld,
    links: BTreeMap<InstanceId, Link>,
    ids: HashMap<ColliderHandle, InstanceId>,
    contacts: Vec<Pair>,
    contact_scratch: Vec<Pair>,
    events: Vec<Touch>,
    acc: f64,
    pub completed_steps: u64,
    pub phase_ms: [f64; 5],
    ground: bool,
    vertical: f32,
    pub running: bool,
    dead_steps: u16,
    pub crouch: bool,
    standing: Option<f32>,
    pub climb_axis: f32,

    vehicles: BTreeMap<InstanceId, DynamicRayCastVehicleController>,
    /// Tyre and spoke parts created for each chassis.
    wheel_parts: BTreeMap<InstanceId, [(InstanceId, InstanceId); 4]>,
    /// Characters in the middle of a `Humanoid:MoveTo`.
    npcs: BTreeMap<InstanceId, npc::Npc>,
    jump: bool,
    respawn: [f32; 3],
    player: Option<InstanceId>,
    humanoids: Vec<InstanceId>,
    swimming: bool,
    water_ids: BTreeSet<InstanceId>,
    spread: BTreeMap<InstanceId, water_flow::Pool>,
    ragdolls: BTreeMap<InstanceId, ragdoll::Ragdoll>,
    limb_owner: HashMap<ColliderHandle, InstanceId>,
    /// Player velocity of the last substep, handed to the limbs when a ragdoll starts.
    velocity: Vector,
    /// Body the player stands on and its pose after the last substep.
    platform: Option<(RigidBodyHandle, Pose)>,
}
impl Default for World {
    fn default() -> Self {
        let mut sim = PhysicsWorld::new();
        sim.gravity = Vector::NEG_Y * 90.;
        sim.integration_parameters.dt = STEP;
        Self {
            sim,
            groups: Default::default(),
            cursor: 0,
            hierarchy: 0,
            workspace_len: 0,
            admission_pending: false,
            mobile: Default::default(),
            frozen: Default::default(),
            bindings: Default::default(),
            links: BTreeMap::new(),
            ids: HashMap::new(),
            contacts: Vec::new(),
            contact_scratch: Vec::new(),
            events: vec![],
            acc: 0.,
            completed_steps: 0,
            phase_ms: [0.; 5],
            ground: false,
            vertical: 0.,
            running: false,
            dead_steps: 0,
            crouch: false,
            standing: None,
            climb_axis: 0.,

            vehicles: BTreeMap::new(),
            wheel_parts: BTreeMap::new(),
            npcs: BTreeMap::new(),
            jump: false,
            respawn: [0.; 3],
            player: None,
            humanoids: vec![],
            swimming: false,
            water_ids: Default::default(),
            spread: Default::default(),
            ragdolls: BTreeMap::new(),
            limb_owner: HashMap::new(),
            velocity: Vector::ZERO,
            platform: None,
        }
    }
}
/// Most unanchored parts simulated at once.
const MAX_DYNAMIC: usize = 6000;
fn vector(d: &DataModel, id: InstanceId, key: &str) -> [f32; 3] {
    match d.property(id, key) {
        Some(Value::Vector3(a)) => *a,
        _ => [0.; 3],
    }
}
/// Every terrain face as one triangle list, for a fixed trimesh.
fn terrain_mesh(d: &DataModel, id: InstanceId) -> Vec<[f32; 3]> {
    purna_core::terrain::meshes(d, id)
        .iter()
        .flat_map(|(_, g)| g.iter().copied())
        .collect()
}
fn parts(d: &DataModel) -> Vec<InstanceId> {
    let mut ids = vec![];
    let mut stack = vec![d.service(C::Workspace)];
    while let Some(i) = stack.pop() {
        stack.extend(d.children(i));
        if d.class(i).is_some_and(|c| c.is_base_part())
            || (d.class(i) == Some(C::Terrain) && !terrain_mesh(d, i).is_empty())
        {
            ids.push(i)
        }
    }
    ids
}
fn humanoids(d: &DataModel) -> Vec<InstanceId> {
    let mut found = vec![];
    let mut stack = vec![d.service(C::Workspace)];
    while let Some(i) = stack.pop() {
        stack.extend(d.children(i));
        if d.class(i) == Some(C::Humanoid) {
            found.push(i);
        }
    }
    found
}
pub fn spawn(d: &mut DataModel) -> InstanceId {
    let mut pos = [0., 4., 0.];
    for id in parts(d) {
        if d.class(id) == Some(C::SpawnLocation)
            && d.property(id, "Enabled") != Some(&Value::Bool(false))
        {
            pos = vector(d, id, "Position");
            pos[1] += vector(d, id, "Size")[1] / 2. + 2.05;
            break;
        }
    }
    let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
    d.set_name(id, "Player").unwrap();
    d.create(C::Humanoid, id).unwrap();
    d.set_property(id, "Position", Value::Vector3(pos)).unwrap();
    d.set_property(id, "Size", Value::Vector3([2., 4., 2.]))
        .unwrap();
    d.set_property(id, "Color", Value::Color3([0.19, 0.5, 1.]))
        .unwrap();
    id
}
impl World {
    /// Events from the last advance, in substep order.
    pub fn events(&self) -> &[Touch] {
        &self.events
    }
    pub fn attach(
        &mut self,
        a: Attachment,
        b: Attachment,
        kind: Joint,
    ) -> Option<ImpulseJointHandle> {
        self.attach_with(a, b, kind, &JointOptions::default())
    }
    /// `attach` with angle limits and contact control for ball sockets and hinges.
    pub fn attach_with(
        &mut self,
        a: Attachment,
        b: Attachment,
        kind: Joint,
        options: &JointOptions,
    ) -> Option<ImpulseJointHandle> {
        let x = self.links.get(&a.part)?.body;
        let y = self.links.get(&b.part)?.body;
        let u = Vector::from_array(a.offset);
        let v = Vector::from_array(b.offset);
        let turn = |r: [f32; 3]| {
            let [x, y, z] = r.map(f32::to_radians);
            Rotation::from_euler(EulerRot::XYZ, x, y, z)
        };
        let finite = a.rotation.iter().chain(&b.rotation).all(|n| n.is_finite());
        if x == y || !u.is_finite() || !v.is_finite() || !finite {
            return None;
        }
        let (qa, qb) = (turn(a.rotation), turn(b.rotation));
        // Joint frames whose X axis is `axis` as seen by each attachment.
        let frames = |axis: Vector| {
            let arc = Rotation::from_rotation_arc(Vector::X, axis);
            let mut one = Pose::from_translation(u);
            one.rotation = qa * arc;
            let mut two = Pose::from_translation(v);
            two.rotation = qb * arc;
            (one, two)
        };
        let valid = |n: f32| n.is_finite() && n >= 0.;
        let joint: GenericJoint = match kind {
            Joint::Weld => FixedJointBuilder::new()
                .contacts_enabled(false)
                .local_anchor1(u)
                .local_anchor2(v)
                .into(),
            Joint::Fixed([x, y, z]) if [x, y, z].into_iter().all(f32::is_finite) => {
                GenericJointBuilder::new(JointAxesMask::LOCKED_FIXED_AXES)
                    .contacts_enabled(false)
                    .local_frame1({
                        let mut frame = Pose::from_translation(u);
                        frame.rotation = Rotation::from_euler(EulerRot::XYZ, x, y, z);
                        frame
                    })
                    .local_anchor2(v)
                    .build()
            }
            Joint::BallSocket => {
                let axis = Vector::from_array(options.axis)
                    .try_normalize()
                    .unwrap_or(Vector::X);
                let (one, two) = frames(axis);
                let mut joint = GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
                    .local_frame1(one)
                    .local_frame2(two)
                    .contacts_enabled(options.collide);
                if let Some([_, cone]) = options.limits {
                    let cone = cone.abs().min(3.1);
                    joint = joint
                        .limits(JointAxis::AngY, [-cone, cone])
                        .limits(JointAxis::AngZ, [-cone, cone]);
                }
                if let Some([lo, hi]) = options.twist {
                    joint = joint.limits(JointAxis::AngX, [lo.min(hi), lo.max(hi)]);
                }
                joint.build()
            }
            Joint::Hinge(axis) => {
                let (one, two) = frames(Vector::from_array(axis).try_normalize()?);
                let mut joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES)
                    .local_frame1(one)
                    .local_frame2(two)
                    .contacts_enabled(options.collide);
                if let Some([lo, hi]) = options.limits {
                    let range = [lo.min(hi).max(-3.1), lo.max(hi).min(3.1)];
                    joint = joint.limits(JointAxis::AngX, range);
                }
                joint.build()
            }
            Joint::Prismatic(axis) => {
                let (one, two) = frames(Vector::from_array(axis).try_normalize()?);
                GenericJointBuilder::new(JointAxesMask::LOCKED_PRISMATIC_AXES)
                    .local_frame1(one)
                    .local_frame2(two)
                    .build()
            }
            Joint::Cylindrical(axis) | Joint::Planar(axis) => {
                let (one, two) = frames(Vector::from_array(axis).try_normalize()?);
                let mask = if matches!(kind, Joint::Cylindrical(_)) {
                    JointAxesMask::LIN_Y
                        | JointAxesMask::LIN_Z
                        | JointAxesMask::ANG_Y
                        | JointAxesMask::ANG_Z
                } else {
                    JointAxesMask::LIN_X | JointAxesMask::ANG_Y | JointAxesMask::ANG_Z
                };
                GenericJointBuilder::new(mask)
                    .local_frame1(one)
                    .local_frame2(two)
                    .build()
            }
            Joint::Motor6D {
                offset,
                rotation,
                duration,
            } if valid(duration) && offset.into_iter().chain(rotation).all(f32::is_finite) => {
                GenericJointBuilder::new(JointAxesMask::LOCKED_FIXED_AXES)
                    .contacts_enabled(false)
                    .local_frame1(bindings::motor_frame(
                        u,
                        offset,
                        rotation,
                        if duration > 0. { 0. } else { 1. },
                    ))
                    .local_anchor2(v)
                    .build()
            }
            Joint::Rod(n) if valid(n) => GenericJointBuilder::new(JointAxesMask::FREE_FIXED_AXES)
                .coupled_axes(JointAxesMask::LIN_AXES)
                .limits(JointAxis::LinX, [n, n])
                .local_anchor1(u)
                .local_anchor2(v)
                .build(),
            Joint::Rope(n) if valid(n) => RopeJointBuilder::new(n)
                .local_anchor1(u)
                .local_anchor2(v)
                .into(),
            Joint::Spring {
                length,
                stiffness,
                damping,
            } if [length, stiffness, damping].into_iter().all(valid) => {
                SpringJointBuilder::new(length, stiffness, damping)
                    .local_anchor1(u)
                    .local_anchor2(v)
                    .into()
            }
            _ => return None,
        };
        Some(self.sim.insert_impulse_joint(x, y, joint))
    }
    pub fn detach(&mut self, h: ImpulseJointHandle) {
        self.sim.remove_impulse_joint(h);
    }
    pub fn raycast(&self, origin: [f32; 3], direction: [f32; 3]) -> Option<Hit> {
        self.raycast_filtered(origin, direction, "Default", &[])
    }
    pub fn raycast_filtered(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        group: &str,
        exclude: &[InstanceId],
    ) -> Option<Hit> {
        self.search_ray(
            origin,
            direction,
            &Search {
                group: group.into(),
                selected: exclude.iter().copied().collect(),
                ..Default::default()
            },
        )
    }
    pub fn search_ray(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        search: &Search,
    ) -> Option<Hit> {
        let accept = |h, c: &Collider| self.accepts(h, c, search);
        let dir = Vector::from_array(direction);
        let o = Vector::from_array(origin);
        if !o.is_finite() {
            return None;
        }
        let ray = Ray::new(o, dir.try_normalize()?);
        let (handle, hit) = self.sim.cast_ray_and_get_normal(
            &ray,
            dir.length(),
            true,
            QueryFilter::default()
                .groups(self.groups.filter(&search.group))
                .predicate(&accept),
        )?;
        Some(Hit {
            part: self.ids[&handle],
            position: ray.point_at(hit.time_of_impact).to_array(),
            normal: hit.normal.to_array(),
            distance: hit.time_of_impact,
        })
    }
    pub fn region(&self, center: [f32; 3], size: [f32; 3]) -> Vec<InstanceId> {
        let h = Vector::from_array(size) * 0.5;
        let c = Vector::from_array(center);
        if !c.is_finite() || !h.is_finite() || h.min_element() <= 0. {
            return vec![];
        }
        let mut ids: Vec<_> = self
            .sim
            .intersect_shape(
                Pose::from_translation(c),
                &Cuboid::new(h),
                QueryFilter::default()
                    .groups(self.groups.filter("Default"))
                    .predicate(&|h, _| self.links[&self.ids[&h]].query),
            )
            .map(|(h, _)| self.ids[&h])
            .collect();
        ids.sort();
        ids
    }
    /// Populate the query acceleration structure without advancing time.
    pub fn refresh_queries(&mut self, d: &DataModel) {
        self.sync(d);
        self.sim.detect_collisions(&(), &());
    }
    pub fn overlapping(&self, id: InstanceId) -> Vec<InstanceId> {
        let Some(link) = self.links.get(&id) else {
            return vec![];
        };
        let c = &self.sim.colliders[link.col];
        let mut ids: Vec<_> = self
            .sim
            .intersect_shape(
                *c.position(),
                c.shape(),
                QueryFilter::default().exclude_rigid_body(link.body),
            )
            .map(|(h, _)| self.ids[&h])
            .collect();
        ids.sort();
        ids
    }
    // Admit new Parts only when the result is identical to the full quota pass.
    // A previous refusal, hierarchy edit or saturated cell requires retrying all candidates.
    fn append_delta(&self, d: &DataModel) -> Option<BTreeSet<InstanceId>> {
        if self.admission_pending || !d.only_part_appends_since(self.hierarchy) {
            return None;
        }
        let mut changed = d.changed_since(self.cursor)?;
        let added = d
            .children(d.service(C::Workspace))
            .get(self.workspace_len..)?;
        if added.is_empty() || self.mobile.len() + added.len() > MAX_DYNAMIC {
            return None;
        }
        let cell = |p: [f32; 3]| p.map(|x| x.floor() as i32);
        let mut cells = HashMap::<[i32; 3], usize>::new();
        for &id in added {
            if d.class(id) != Some(C::Part) || self.links.contains_key(&id) {
                return None;
            }
            if d.property(id, "Anchored") != Some(&Value::Bool(true)) {
                let n = cells.entry(cell(vector(d, id, "Position"))).or_default();
                *n += 1;
                if *n > 64 {
                    return None;
                }
            }
        }
        if !cells.is_empty() {
            for (&id, link) in &self.links {
                if changed.contains(&id)
                    && self.mobile.contains(&id)
                        == (d.property(id, "Anchored") == Some(&Value::Bool(true)))
                {
                    return None;
                }
                if link.key.fixed {
                    continue;
                }
                let pos = if changed.contains(&id) {
                    vector(d, id, "Position")
                } else {
                    link.last?[0]
                };
                if let Some(n) = cells.get_mut(&cell(pos)) {
                    *n += 1;
                    if *n > 64 {
                        return None;
                    }
                }
            }
        }
        changed.extend(added.iter().copied());
        Some(changed)
    }

    fn sync(&mut self, d: &DataModel) {
        let appended = self.hierarchy != d.tree_revision();
        let delta = (if appended {
            self.append_delta(d)
        } else {
            d.changed_since(self.cursor)
        })
        // Voxel edits can add or remove the terrain collider: resync everything.
        .filter(|c| !c.iter().any(|&id| d.class(id) == Some(C::Terrain)));
        let mut bindings = delta.is_none();
        let live = if let Some(mut changes) = delta {
            bindings = changes
                .iter()
                .any(|&id| d.class(id).is_some_and(bindings::affects_bindings));
            changes.retain(|id| {
                self.links.contains_key(id)
                    || (appended
                        && d.class(*id) == Some(C::Part)
                        && d.parent(*id) == Some(d.service(C::Workspace)))
            });
            changes
        } else {
            // Admit stable IDs first; the spawn-cell quota only applies to new dynamic bodies.
            let mut cells = HashMap::<[i32; 3], usize>::new();
            let mut candidates = parts(d);
            candidates
                .sort_by_key(|id| (Some(*id) != self.player, !self.links.contains_key(id), *id));
            // The body limit counts unanchored parts only, so a large static world keeps all
            // of its collision.
            let candidate_count = candidates.len();
            let mut dynamic = 0;
            let all: BTreeSet<_> = candidates
                .into_iter()
                .filter(|&id| {
                    if d.property(id, "Anchored") == Some(&Value::Bool(true))
                        || matches!(d.class(id), Some(C::SpawnLocation | C::Terrain))
                    {
                        return true;
                    }
                    let key = vector(d, id, "Position").map(|n| n.floor() as i32);
                    let n = cells.entry(key).or_default();
                    *n += 1;
                    if *n > 64 && !self.links.contains_key(&id) {
                        return false;
                    }
                    dynamic += 1;
                    dynamic <= MAX_DYNAMIC
                })
                .collect();
            self.admission_pending = all.len() != candidate_count;
            self.humanoids = humanoids(d);
            self.water_ids = all
                .iter()
                .copied()
                .filter(|&id| d.class(id) == Some(C::Water))
                .collect();
            self.spread.retain(|id, _| self.water_ids.contains(id));
            self.mobile.retain(|id| all.contains(id));
            self.frozen.retain(|id| all.contains(id));
            self.links.retain(|id, l| {
                if all.contains(id) {
                    return true;
                }
                self.sim.remove_body(l.body);
                self.ids.remove(&l.col);
                false
            });
            all
        };
        self.workspace_len = d.children(d.service(C::Workspace)).len();
        self.hierarchy = d.tree_revision();
        self.cursor = d.revision();
        let dirty = !live.is_empty();
        for id in live {
            let flag = |k: &str, default| match d.property(id, k) {
                Some(Value::Bool(b)) => *b,
                _ => default,
            };
            let number = |k: &str, default| match d.property(id, k) {
                Some(Value::Number(n)) if n.is_finite() => *n as f32,
                _ => default,
            };
            let terrain = d.class(id) == Some(C::Terrain);
            let fixed = terrain || d.class(id) == Some(C::SpawnLocation) || flag("Anchored", false);
            if fixed {
                self.mobile.remove(&id);
                if self.frozen.remove(&id) {
                    if let Some(link) = self.links.get(&id) {
                        self.sim.bodies[link.body].set_enabled(true);
                    }
                }
            } else {
                self.mobile.insert(id);
            }
            let key = ShapeKey {
                half: if terrain {
                    // Terrain triangles are already in world space.
                    Vector::from_array([0.5; 3])
                } else {
                    Vector::from_array(vector(d, id, "Size").map(|x| x.clamp(0.01, 1e5) * 0.5))
                },
                kind: match d.property(id, "Shape") {
                    Some(Value::Enum(i)) => *i,
                    _ => 0,
                },
                mesh: if terrain {
                    Some(std::sync::Arc::new(terrain_mesh(d, id)))
                } else {
                    d.geometry(id).cloned()
                },
                fixed,
            };
            let me = Some(id) == self.player;
            let link = self.links.entry(id).or_insert_with(|| {
                let (body, col) = self.sim.insert(
                    RigidBodyBuilder::dynamic().ccd_enabled(true),
                    ColliderBuilder::new(key.build()),
                );
                self.ids.insert(col, id);
                Link {
                    body,
                    col,
                    key: ShapeKey {
                        half: key.half,
                        kind: key.kind,
                        mesh: key.mesh.clone(),
                        fixed,
                    },
                    query: true,
                    density: 1.,
                    touch: true,
                    break_impulse: 0.,
                    previous: None,
                    last: None,
                }
            });
            link.query = flag("CanQuery", true);
            link.touch = flag("CanTouch", true);
            link.break_impulse = if d.class(id) == Some(C::Part)
                && link.key.kind == 0
                && link.key.mesh.is_none()
                && !me
            {
                purna_core::gui::number(d, id, "BreakImpulse", 0.)
            } else {
                0.
            };
            let c = &mut self.sim.colliders[link.col];
            if link.key != key {
                c.set_shape(key.build());
                link.key = key;
                self.sim.bodies[link.body].wake_up(true);
            }
            let [density, friction, elasticity] = policy::material(d, id).unwrap_or_else(|| {
                [
                    number("Density", 1.).clamp(0.001, 1e4),
                    number("Friction", 0.5).clamp(0., 10.),
                    number("Elasticity", 0.).clamp(0., 1.),
                ]
            });
            link.density = density;
            if c.density() != density {
                c.set_density(density)
            }
            let group = match d.property(id, "CollisionGroup") {
                Some(Value::Text(name)) => name.as_str(),
                _ => "Default",
            };
            c.set_collision_groups(self.groups.filter(group));
            c.set_sensor(!flag("CanCollide", true));
            c.set_friction(if me { 0. } else { friction });
            c.set_restitution(elasticity);
            let rb = &mut self.sim.bodies[link.body];
            c.set_active_collision_types(if me {
                ActiveCollisionTypes::all()
            } else {
                ActiveCollisionTypes::default()
            });
            rb.set_body_type(
                if fixed {
                    RigidBodyType::Fixed
                } else if me {
                    RigidBodyType::KinematicPositionBased
                } else {
                    RigidBodyType::Dynamic
                },
                true,
            );
            rb.lock_rotations(me, true);
            let gravity = number("GravityScale", 1.).clamp(-10., 10.);
            if rb.gravity_scale() != gravity {
                rb.set_gravity_scale(gravity, true);
            }
            rb.set_linear_damping(number("LinearDamping", 0.).clamp(0., 100.));
            rb.set_angular_damping(number("AngularDamping", 0.).clamp(0., 100.));
            let state = KEYS.map(|k| vector(d, id, k).map(|v| if v.is_finite() { v } else { 0. }));
            let changed = |i: usize| link.last.is_none_or(|last| last[i] != state[i]);
            if changed(0) {
                rb.set_translation(state[0].into(), true)
            }
            if changed(1) {
                let [x, y, z] = state[1].map(f32::to_radians);
                rb.set_rotation(Rotation::from_euler(EulerRot::XYZ, x, y, z), true)
            }
            if changed(2) {
                rb.set_linvel(state[2].into(), true)
            }
            if changed(3) {
                rb.set_angvel(state[3].into(), true)
            }
            link.last = Some(state);
        }
        if bindings {
            self.sync_bindings(d);
        }
        if bindings || dirty {
            self.apply_massless(d)
        }
    }
    /// Install four suspension rays at local wheel mounts (front axle first).
    pub fn vehicle(
        &mut self,
        id: InstanceId,
        mounts: [[f32; 3]; 4],
        radius: f32,
        travel: f32,
    ) -> bool {
        let Some(l) = self.links.get(&id) else {
            return false;
        };
        if !self.sim.bodies[l.body].is_dynamic()
            || !mounts.iter().flatten().all(|v| v.is_finite())
            || !radius.is_finite()
            || !travel.is_finite()
            || radius <= 0.
            || travel <= 0.
        {
            return false;
        }
        let mut car = DynamicRayCastVehicleController::new(l.body);
        car.index_forward_axis = 2;
        let tuning = WheelTuning {
            suspension_stiffness: 220.,
            ..Default::default()
        };
        for p in mounts {
            car.add_wheel(
                p.into(),
                Vector::NEG_Y,
                Vector::NEG_X,
                travel,
                radius,
                &tuning,
            );
        }
        self.vehicles.insert(id, car);
        true
    }
    pub fn drive(&mut self, id: InstanceId, force: f32, steer: f32, brake: f32) {
        if let Some(car) = self.vehicles.get_mut(&id) {
            if ![force, steer, brake].into_iter().all(f32::is_finite) {
                return;
            }
            for (i, w) in car.wheels_mut().iter_mut().enumerate() {
                w.engine_force = force * 0.25;
                w.brake = brake.max(0.);
                if i < 2 {
                    w.steering = steer.clamp(-0.7, 0.7);
                }
            }
            self.sim.bodies[car.chassis].wake_up(true);
        }
    }
    fn wheels(&mut self) {
        let sim = &mut self.sim;
        self.vehicles
            .retain(|_, car| sim.bodies.contains(car.chassis));
        for car in self.vehicles.values_mut() {
            let filter = QueryFilter::default()
                .exclude_rigid_body(car.chassis)
                .exclude_sensors();
            let query = sim.broad_phase.as_query_pipeline_mut(
                sim.narrow_phase.query_dispatcher(),
                &mut sim.bodies,
                &mut sim.colliders,
                filter,
            );
            car.update_vehicle(STEP, query);
        }
    }
    fn collect(&mut self, fractures: &mut BTreeSet<InstanceId>) {
        let current = &mut self.contact_scratch;
        current.clear();
        let mut record = |x, y| {
            let a = self.ids[&x];
            let b = self.ids[&y];
            let left = &self.links[&a];
            let right = &self.links[&b];
            if left.touch && right.touch {
                current.push((a.min(b), a.max(b)));
            }
            [(a, left.break_impulse), (b, right.break_impulse)]
        };
        for pair in self
            .sim
            .contact_pairs()
            .filter(|p| p.has_any_active_contact())
        {
            for (id, threshold) in record(pair.collider1, pair.collider2) {
                if threshold > 0. && pair.total_impulse_magnitude() >= threshold {
                    fractures.insert(id);
                }
            }
        }
        for (a, _, b, _, hit) in self.sim.intersection_pairs() {
            if hit {
                record(a, b);
            }
        }
        current.sort_unstable();
        current.dedup();
        self.events
            .extend(new_pairs(current, &self.contacts).map(Touch::Touched));
        self.events
            .extend(new_pairs(&self.contacts, current).map(Touch::TouchEnded));
        std::mem::swap(&mut self.contacts, current);
    }
    fn posture(&mut self, d: &mut DataModel, id: InstanceId) {
        if self.crouch == self.standing.is_some() {
            return;
        }
        let mut size = vector(d, id, "Size");
        let mut pos = vector(d, id, "Position");
        if let Some(height) = self.standing {
            let Some(l) = self.links.get(&id) else { return };
            let clearance = (height - size[1]) * 0.5;
            if clearance > 0. {
                let center = Vector::from_array(pos) + Vector::Y * (size[1] * 0.5 + clearance);
                let head = Cuboid::new(Vector::new(size[0] * 0.5, clearance, size[2] * 0.5));
                let filter = QueryFilter::default()
                    .exclude_rigid_body(l.body)
                    .exclude_sensors();
                if self
                    .sim
                    .intersect_shape(Pose::from_translation(center), &head, filter)
                    .next()
                    .is_some()
                {
                    return;
                }
            }
            pos[1] += clearance;
            size[1] = height;
            self.standing = None;
        } else {
            self.standing = Some(size[1]);
            pos[1] -= size[1] * 0.25;
            size[1] *= 0.5;
        }
        let _ = d.set_property(id, "Size", Value::Vector3(size));
        let _ = d.set_property(id, "Position", Value::Vector3(pos));
    }
    /// Floats loose parts in Water, after the sample-point model of AntiPedro/water:
    /// eight points per part each get their share of lift and drag, so parts tilt and settle.
    fn buoyancy(&mut self, d: &mut DataModel) {
        d.water.advance(STEP);
        if self.mobile.is_empty() {
            return;
        }
        if self.water_ids.is_empty() {
            return;
        }
        let waters: Vec<_> = self
            .water_ids
            .iter()
            .map(|&id| {
                let l = &self.links[&id];
                let n = |key, default| purna_core::gui::number(d, id, key, default);
                (
                    id,
                    self.sim.colliders[l.col].compute_aabb(),
                    n("WaterDensity", 1.5).clamp(0., 20.),
                    n("WaterDrag", 1.).clamp(0., 20.),
                    n("ImpactStrength", 1.).clamp(0., 10.),
                    n("RippleSpeed", 12.).clamp(0., 60.),
                    n("RippleDamping", 1.5).clamp(0., 10.),
                    purna_core::water::swell(d, id, d.water.seconds),
                    Vector::from_array(purna_core::water::current(d, id)),
                )
            })
            .collect();
        if waters.is_empty() {
            return;
        }
        for id in &self.mobile {
            let Some(link) = self.links.get(id) else {
                continue;
            };
            let c = &self.sim.colliders[link.col];
            let (volume, mass, pose) = (c.volume(), c.mass(), *c.position());
            let local = c.shape().compute_local_aabb();
            let half = local.half_extents();
            let r = (half.x.min(half.y).min(half.z) * 0.5).max(0.05);
            let rb = &mut self.sim.bodies[link.body];
            let velocity = if self.player == Some(*id) {
                self.velocity
            } else {
                rb.velocity_at_point(pose.translation)
            };
            let bounds = c.compute_aabb();
            for &(water, mut w, _, _, gain, ..) in &waters {
                if let Some(g) = d.water.flows.get(&water) {
                    let Some((floor, top, _)) = g.sample(pose.translation.x, pose.translation.z)
                    else {
                        continue;
                    };
                    w.mins = Vector::new(g.origin[0], floor, g.origin[1]);
                    w.maxs = Vector::new(
                        g.origin[0] + g.width as f32 * g.step[0],
                        top,
                        g.origin[1] + (g.depth.len() / g.width) as f32 * g.step[1],
                    );
                }
                if bounds.mins.y <= w.maxs.y
                    && bounds.maxs.y >= w.maxs.y
                    && bounds.mins.x <= w.maxs.x
                    && bounds.maxs.x >= w.mins.x
                    && bounds.mins.z <= w.maxs.z
                    && bounds.maxs.z >= w.mins.z
                {
                    let speed = velocity.y.abs() + 0.28 * velocity.x.hypot(velocity.z);
                    d.water.strike(
                        water,
                        *id,
                        [
                            pose.translation.x.clamp(w.mins.x, w.maxs.x),
                            pose.translation.z.clamp(w.mins.z, w.maxs.z),
                        ],
                        speed,
                        mass,
                        gain,
                    );
                }
            }
            if !rb.is_dynamic() {
                continue;
            }
            for i in 0..8 {
                let side = |bit: u32| if i & bit == 0 { -0.5 } else { 0.5 };
                let offset = Vector::new(half.x * side(1), half.y * side(2), half.z * side(4));
                let p = pose * (local.center() + offset);
                let Some((wid, water, density, resistance, _, speed, decay, swell, current)) =
                    waters.iter().copied().find_map(|mut entry| {
                        let w = &mut entry.1;
                        if let Some(g) = d.water.flows.get(&entry.0) {
                            let (floor, top, [vx, vz]) = g.sample(p.x, p.z)?;
                            w.mins = Vector::new(g.origin[0], floor, g.origin[1]);
                            w.maxs = Vector::new(
                                g.origin[0] + g.width as f32 * g.step[0],
                                top,
                                g.origin[1] + (g.depth.len() / g.width) as f32 * g.step[1],
                            );
                            entry.8 += Vector::new(vx, 0., vz);
                        }
                        (p.x >= w.mins.x
                            && p.x <= w.maxs.x
                            && p.z >= w.mins.z
                            && p.z <= w.maxs.z
                            && p.y >= w.mins.y - r
                            && p.y <= w.maxs.y + r + 4.)
                            .then_some(entry)
                    })
                else {
                    continue;
                };
                let span = water.maxs - water.mins;
                let uv = (p - water.mins) / span.max(Vector::splat(0.001));
                let edge = uv.x.min(uv.z).min(1. - uv.x).min(1. - uv.z);
                let t = (edge / 0.06).clamp(0., 1.);
                let surge = purna_core::water::sample_swell(swell, p.x, p.z);
                let wave = ((surge + d.water.height(wid, [p.x, p.z], speed, decay))
                    * t
                    * t
                    * (3. - 2. * t))
                    .clamp(-span.y * 0.42, span.y * 0.42);
                let sub = ((water.maxs.y + wave - p.y + r) / (2. * r)).clamp(0., 1.);
                let v = rb.velocity_at_point(p) - current;
                let drag =
                    Vector::new(v.x * 1.1, v.y * 2.4, v.z * 1.1) * (mass * resistance * sub / 8.);
                // Water is 1.5 here, so default parts float and dense materials still sink.
                let lift = Vector::Y * (volume * density * 90. * sub / 8.);
                rb.apply_impulse_at_point((lift - drag) * STEP, p, true);
            }
        }
    }
    /// One substep of the kinematic player: walking, climbing, steps, slopes and platforms.
    fn walk(
        &mut self,
        d: &DataModel,
        (body, col, half): (RigidBodyHandle, ColliderHandle, Vector),
        motion: Motion,
    ) {
        let rb = &self.sim.bodies[body];
        let mut pose = *rb.position();
        // Ride the body under the feet: scripted, physical and rotating platforms alike.
        if let Some((ground, last)) = self.platform {
            if let Some(platform) = self.sim.bodies.get(ground) {
                let local = last.inverse() * Pose::from_translation(pose.translation);
                let carried = (*platform.position() * local).translation;
                // A longer jump is a teleport, not a ride.
                if carried.distance(pose.translation) < 4. {
                    pose.translation = carried;
                }
            }
        }
        let point = pose.translation;
        let flowing = d.water.flows.iter().find_map(|(&id, g)| {
            let (bottom, top, [x, z]) = g.sample(point.x, point.z)?;
            (point.y >= bottom && point.y <= top).then_some((id, Vector::new(x, 0., z)))
        });
        let water = flowing.map(|f| f.0).or_else(|| {
            self.sim
                .query_pipeline_with_filter(QueryFilter::default().exclude_rigid_body(body))
                .intersect_point(point)
                .filter_map(|(h, _)| self.ids.get(&h).copied())
                .find(|id| self.water_ids.contains(id) && !d.water.flows.contains_key(id))
        });
        let swimming = water.is_some();
        let current = flowing.map_or(Vector::ZERO, |f| f.1)
            + water.map_or(Vector::ZERO, |id| {
                Vector::from_array(purna_core::water::current(d, id))
            });
        self.swimming = swimming;
        if self.jump && self.ground && !swimming {
            self.vertical = motion.jump_power;
            self.platform = None;
        }
        self.vertical = if !swimming {
            (self.vertical - 90. * STEP).max(-125.)
        } else if self.jump {
            // Strong enough to hop out over an edge at the surface.
            24.
        } else {
            // Water drag eases into a slow sink.
            self.vertical + (-4. - self.vertical) * 0.1
        };
        let climbing = self.climb_axis != 0.
            && self
                .region(
                    pose.translation.to_array(),
                    (half * 2. + Vector::splat(0.45)).to_array(),
                )
                .into_iter()
                .any(|id| d.tags(id).is_ok_and(|tags| tags.contains("Ladder")));
        let desired = if climbing {
            self.vertical = self.climb_axis.clamp(-1., 1.) * 10.;
            Vector::Y * self.vertical
        } else {
            let speed = if self.standing.is_some() {
                motion.walk_speed.min(8.)
            } else {
                motion.walk_speed
            };
            let speed = if swimming { speed * 0.65 } else { speed };
            Vector::new(motion.dir[0], 0., motion.dir[1]).clamp_length_max(1.) * speed
                + Vector::Y * self.vertical
                + current
        };
        self.velocity = desired;
        let controller = KinematicCharacterController {
            offset: CharacterLength::Absolute(0.008),
            autostep: (motion.step_height > 0.).then_some(CharacterAutostep {
                max_height: CharacterLength::Absolute(motion.step_height),
                min_width: CharacterLength::Absolute(0.2),
                include_dynamic_bodies: false,
            }),
            // Walkable slopes never slide; steeper ones cannot be climbed and slide off.
            max_slope_climb_angle: motion.slope,
            min_slope_slide_angle: motion.slope + 0.02,
            snap_to_ground: (!swimming).then_some(CharacterLength::Absolute(0.3)),
            ..Default::default()
        };
        let filter = QueryFilter::default()
            .exclude_sensors()
            .exclude_rigid_body(body);
        let movement = controller.move_shape(
            STEP,
            &self.sim.query_pipeline_with_filter(filter),
            self.sim.colliders[col].shape(),
            &pose,
            desired * STEP,
            |_| {},
        );
        self.ground = movement.grounded;
        if (self.ground && self.vertical < 0.)
            || (self.vertical > 0. && movement.translation.y < 0.0001)
        {
            self.vertical = 0.;
        }
        let next = pose.translation + movement.translation;
        self.platform = None;
        if self.ground && self.vertical <= 0. {
            let filter = QueryFilter::default()
                .exclude_sensors()
                .exclude_rigid_body(body);
            let ray = Ray::new(next, Vector::NEG_Y);
            if let Some((hit, _)) = self.sim.cast_ray(&ray, half.y + 0.6, true, filter) {
                if let Some(ground) = self.sim.colliders[hit].parent() {
                    self.platform = Some((ground, *self.sim.bodies[ground].position()));
                }
            }
        }
        self.sim.bodies[body].set_next_kinematic_translation(next);
    }
    /// Read-only poses from the last two simulation samples. Never feed back into the solver.
    /// Freeze unanchored bodies far from the player and resume them when the player returns.
    /// Frozen bodies keep their velocity and take no part in contacts or queries.
    fn stream(&mut self, d: &DataModel, player: Option<InstanceId>) {
        let workspace = d.service(C::Workspace);
        let center = player
            .filter(|_| d.property(workspace, "StreamingEnabled") == Some(&Value::Bool(true)))
            .and_then(|id| Some((id, self.sim.bodies[self.links.get(&id)?.body].translation())));
        let Some((player, center)) = center else {
            for id in std::mem::take(&mut self.frozen) {
                if let Some(link) = self.links.get(&id) {
                    self.sim.bodies[link.body].set_enabled(true);
                }
            }
            return;
        };
        let radius = match d.property(workspace, "StreamingTargetRadius") {
            Some(Value::Number(n)) if n.is_finite() => n.clamp(64., 1e6) as f32,
            _ => 1024.,
        };
        for &id in &self.mobile {
            let Some(link) = self.links.get(&id) else {
                continue;
            };
            let body = &mut self.sim.bodies[link.body];
            let distance_sq = body.translation().distance_squared(center);
            if distance_sq > radius * radius && id != player {
                if body.is_enabled() {
                    body.set_enabled(false);
                    self.frozen.insert(id);
                }
            } else if (distance_sq < (radius * 0.9).powi(2) || id == player)
                && !body.is_enabled()
                && self.frozen.remove(&id)
            {
                body.set_enabled(true);
            }
        }
    }
    pub fn presentation(
        &self,
        alpha: f32,
    ) -> impl Iterator<Item = (InstanceId, [f32; 3], [f32; 4])> + '_ {
        let t = alpha.clamp(0., 1.);
        self.mobile.iter().filter_map(move |id| {
            let link = self.links.get(id)?;
            let (pos, rot) = link.previous?;
            let rb = &self.sim.bodies[link.body];
            if rb.is_sleeping() || rb.is_fixed() {
                return None;
            }
            Some((
                *id,
                pos.lerp(rb.translation(), t).to_array(),
                rot.slerp(*rb.rotation(), t).to_array(),
            ))
        })
    }
    /// Whether the player's root was inside a Water volume on the last substep.
    pub fn swimming(&self) -> bool {
        self.swimming
    }
    pub fn advance(
        &mut self,
        d: &mut DataModel,
        player: Option<InstanceId>,
        dt: f32,
        dir: [f32; 2],
        jump: bool,
    ) {
        let mut stamp = std::time::Instant::now();
        self.phase_ms = [0.; 5];
        self.events.clear();
        if !dt.is_finite() {
            return;
        }
        if self.player != player {
            self.hierarchy = 0;
            self.standing = None;
            self.dead_steps = 0;
            self.player = player;
            self.ground = false;
            self.vertical = 0.;
            self.jump = false;
            self.platform = None;
            self.velocity = Vector::ZERO;
            if let Some(id) = player {
                self.respawn = vector(d, id, "Position")
            }
        }
        // Keep fractional ticks even when discarding excess backlog.
        self.acc += f64::from(dt.max(0.)) * f64::from(STEP_HZ);
        let count = (self.acc.floor() as u32).min(MAX_SUBSTEPS);
        self.acc = self.acc.fract();
        self.jump |= jump;
        if count == 0 {
            return;
        }
        if let Some(id) = player {
            self.posture(d, id);
        }
        let humanoid = player.and_then(|p| {
            let owner = d
                .parent(p)
                .filter(|&i| d.class(i) == Some(C::Model))
                .unwrap_or(p);
            d.children(owner)
                .iter()
                .copied()
                .find(|&i| d.class(i) == Some(C::Humanoid))
        });
        let stat = |key: &str, default| match humanoid.and_then(|h| d.property(h, key)) {
            Some(Value::Number(n)) if n.is_finite() => n.clamp(0., 10000.) as f32,
            _ => default,
        };
        let walk_speed = stat("WalkSpeed", 16.) * if self.running { 1.625 } else { 1. };
        let jump_power = stat("JumpPower", 32.);
        let mut killed = stat("Health", 100.) == 0.;
        let step_height = stat("StepHeight", 0.8).min(20.);
        let slope = stat("MaxSlopeAngle", 45.).min(89.).to_radians();
        let ragdoll_death = humanoid.is_some_and(|h| {
            d.property(h, "RagdollOnDeath") != Some(&Value::Bool(false)) && Self::has_rig(d, h)
        });
        if self.hierarchy != d.tree_revision() && !d.only_part_appends_since(self.hierarchy) {
            self.humanoids = humanoids(d);
        }
        self.update_ragdolls(d);
        self.sync(d);
        if (!self.water_ids.is_empty() || !d.water.flows.is_empty())
            && self.spread_water(d, count as f32 * STEP)
        {
            self.sync(d);
        }
        self.join_ragdolls(d);
        self.stream(d, player);
        let mut fractures = BTreeSet::new();
        self.phase_ms[0] = stamp.elapsed().as_secs_f64() * 1000.;
        for substep in 0..count {
            stamp = std::time::Instant::now();
            if let Some(l) = player.and_then(|id| self.links.get(&id)) {
                let rb = &self.sim.bodies[l.body];
                if self.dead_steps == 0 && (killed || rb.translation().y < -80.) {
                    self.dead_steps = if ragdoll_death { STEP_HZ * 3 } else { STEP_HZ };
                    self.vertical = 0.;
                    self.ground = false;
                    self.platform = None;
                    if let Some(h) = humanoid {
                        let _ = d.set_property(h, "Health", Value::Number(0.));
                        self.events.push(Touch::Died(h));
                    }
                }
                let (body, col, half) = (l.body, l.col, l.key.half);
                let torso = player
                    .and_then(|p| self.ragdoll_torso(p))
                    .and_then(|t| self.links.get(&t))
                    .map(|t| self.sim.bodies[t.body].translation());
                if let Some(at) = torso {
                    // The camera and scripts keep following the body through the root.
                    self.sim.bodies[body].set_next_kinematic_translation(at + Vector::Y * 0.12);
                }
                if self.dead_steps > 0 {
                    self.dead_steps -= 1;
                    if self.dead_steps == 0 {
                        killed = false;
                        self.sim.bodies[body].set_translation(self.respawn.into(), true);
                        self.sim.bodies[body].set_next_kinematic_translation(self.respawn.into());
                        if let Some(h) = humanoid {
                            let _ = d.set_property(h, "Health", Value::Number(100.));
                            if let Some(r) = self.ragdolls.get_mut(&h) {
                                // Restored by `update_ragdolls` on the next advance.
                                r.respawned = true;
                                let _ = d.set_property(h, "Ragdoll", Value::Bool(false));
                            }
                        }
                    }
                } else if torso.is_none() && self.sim.bodies[body].is_kinematic() {
                    self.walk(
                        d,
                        (body, col, half),
                        Motion {
                            dir,
                            walk_speed,
                            jump_power,
                            step_height,
                            slope,
                        },
                    );
                }
            }
            self.walk_npcs(d, player);
            self.animate_motors();
            self.apply_movers(d);
            self.control_vehicles(d);
            self.wheels();
            self.buoyancy(d);
            self.jump = false;
            if substep == 0 {
                for id in &self.mobile {
                    if let Some(link) = self.links.get_mut(id) {
                        let rb = &self.sim.bodies[link.body];
                        if rb.is_enabled() {
                            link.previous = Some((rb.translation(), *rb.rotation()));
                        }
                    }
                }
            }
            self.phase_ms[1] += stamp.elapsed().as_secs_f64() * 1000.;
            stamp = std::time::Instant::now();
            self.sim
                .step_with_events(&ragdoll::SelfCollision(&self.limb_owner), &());
            self.completed_steps += 1;
            self.phase_ms[2] += stamp.elapsed().as_secs_f64() * 1000.;
            stamp = std::time::Instant::now();
            self.collect(&mut fractures);
            self.phase_ms[3] += stamp.elapsed().as_secs_f64() * 1000.;
        }
        stamp = std::time::Instant::now();
        for &id in &self.mobile {
            let Some(l) = self.links.get_mut(&id) else {
                continue;
            };
            let rb = &self.sim.bodies[l.body];
            if rb.is_fixed() || rb.is_sleeping() || !rb.is_enabled() {
                continue;
            }
            let (x, y, z) = rb.rotation().to_euler(EulerRot::XYZ);
            let state = [
                rb.translation().to_array(),
                [x, y, z].map(f32::to_degrees),
                rb.linvel().to_array(),
                rb.angvel().to_array(),
            ];
            for (i, k) in KEYS.iter().enumerate() {
                if l.last.is_none_or(|old| old[i] != state[i]) {
                    let _ = d.set_property(id, k, Value::Vector3(state[i]));
                }
            }
            l.last = Some(state);
        }
        self.phase_ms[4] = stamp.elapsed().as_secs_f64() * 1000.;
        self.show_wheels(d);
        // Do not feed simulation output back into Rapier as external edits.
        self.cursor = d.revision();
        for id in fractures {
            if let Some(link) = self.links.get(&id) {
                let rb = &self.sim.bodies[link.body];
                let _ = split_block(d, id, *rb.rotation(), rb.linvel(), rb.angvel());
            }
        }
    }
}
/// Keep the original identity on one shard. Never duplicate scripts or joints.
fn split_block(
    d: &mut DataModel,
    id: InstanceId,
    rotation: Rotation,
    velocity: Vector,
    spin: Vector,
) -> Result<(), purna_core::CoreError> {
    let Some(parent) = d.parent(id) else {
        return Ok(());
    };
    let size = Vector::from_array(vector(d, id, "Size")) * 0.5;
    if size.min_element() < 0.05
        || !d.children(id).is_empty()
        || d.property(id, "Archivable") == Some(&Value::Bool(false))
    {
        return Ok(());
    }
    let center = Vector::from_array(vector(d, id, "Position"));
    let mut next = d.clone();
    next.set_property(id, "BreakImpulse", Value::Number(0.))?;
    next.set_property(id, "Size", Value::Vector3(size.to_array()))?;
    next.set_property(id, "Anchored", Value::Bool(false))?;
    for i in 0..8 {
        let shard = if i == 0 {
            id
        } else {
            let copy = next.clone_tree(id)?;
            next.reparent(copy, parent)?;
            copy
        };
        let sign = |bit| if i & bit == 0 { -0.5 } else { 0.5 };
        let offset = rotation * (size * Vector::new(sign(1), sign(2), sign(4)));
        let speed = velocity + spin.cross(offset) + offset.normalize() * 2.;
        next.set_property(
            shard,
            "Position",
            Value::Vector3((center + offset).to_array()),
        )?;
        next.set_property(
            shard,
            "AssemblyLinearVelocity",
            Value::Vector3(speed.to_array()),
        )?;
    }
    *d = next;
    Ok(())
}

#[cfg(test)]
mod tests;
