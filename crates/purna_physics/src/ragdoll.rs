//! Humanoid ragdolls. `Humanoid.Ragdoll` is the single source of truth: while it is true the
//! rig's limbs are dynamic bodies held together by limited joints and the root follows the torso.
use super::*;

/// (child, parent, anchor on parent, anchor on child, limits). Anchors are fractions of each
/// part's size. X is the character's right axis, so a positive X angle swings a hanging limb
/// forward (-Z).
type Bone = (&'static str, &'static str, [f32; 3], [f32; 3], Limit);
/// Limits in degrees.
#[derive(Clone, Copy)]
enum Limit {
    Hinge([f32; 2]),
    Ball([f32; 2], [f32; 2], [f32; 2]),
}
use Limit::{Ball, Hinge};
const DOWN: [f32; 3] = [0., -0.5, 0.];
const UP: [f32; 3] = [0., 0.5, 0.];
const SOLE: [f32; 3] = [0., 0.5, 0.13];
const WRIST: Limit = Ball([-45., 45.], [-30., 30.], [-30., 30.]);
const ANKLE: Limit = Ball([-30., 30.], [-15., 15.], [-15., 15.]);
const HIP: Limit = Ball([-30., 100.], [-20., 20.], [-30., 30.]);
const WAIST: Limit = Ball([-45., 20.], [-30., 30.], [-20., 20.]);
const NECK: Limit = Ball([-30., 30.], [-50., 50.], [-25., 25.]);
const LEFT_ARM: Limit = Ball([-60., 120.], [-40., 40.], [-90., 10.]);
const RIGHT_ARM: Limit = Ball([-60., 120.], [-40., 40.], [-10., 90.]);
const ELBOW: Limit = Hinge([-2., 140.]);
const KNEE: Limit = Hinge([-140., 2.]);
const L_SHOULDER: [f32; 3] = [-0.58, 0.39, 0.];
const R_SHOULDER: [f32; 3] = [0.58, 0.39, 0.];
const L_SOCKET: [f32; 3] = [0.22, 0.33, 0.];
const R_SOCKET: [f32; 3] = [-0.22, 0.33, 0.];
const L_HIP: [f32; 3] = [-0.26, -0.5, 0.];
const R_HIP: [f32; 3] = [0.26, -0.5, 0.];
const BONES: [Bone; 14] = [
    ("UpperTorso", "LowerTorso", UP, DOWN, WAIST),
    ("Head", "UpperTorso", UP, DOWN, NECK),
    ("LeftUpperArm", "UpperTorso", L_SHOULDER, L_SOCKET, LEFT_ARM),
    (
        "RightUpperArm",
        "UpperTorso",
        R_SHOULDER,
        R_SOCKET,
        RIGHT_ARM,
    ),
    ("LeftLowerArm", "LeftUpperArm", DOWN, UP, ELBOW),
    ("RightLowerArm", "RightUpperArm", DOWN, UP, ELBOW),
    ("LeftHand", "LeftLowerArm", DOWN, UP, WRIST),
    ("RightHand", "RightLowerArm", DOWN, UP, WRIST),
    ("LeftUpperLeg", "LowerTorso", L_HIP, UP, HIP),
    ("RightUpperLeg", "LowerTorso", R_HIP, UP, HIP),
    ("LeftLowerLeg", "LeftUpperLeg", DOWN, UP, KNEE),
    ("RightLowerLeg", "RightUpperLeg", DOWN, UP, KNEE),
    ("LeftFoot", "LeftLowerLeg", DOWN, SOLE, ANKLE),
    ("RightFoot", "RightLowerLeg", DOWN, SOLE, ANKLE),
];
const SAVED: [&str; 4] = ["Anchored", "CanCollide", "LinearDamping", "AngularDamping"];
const ROOT_SAVED: [&str; 2] = ["Anchored", "CanCollide"];

struct Limb {
    id: InstanceId,
    saved: [Option<Value>; 4],
    /// Pose relative to the root when the ragdoll started, restored on stand-up.
    offset: Vector,
    rotation: [f32; 3],
}
pub(super) struct Ragdoll {
    root: InstanceId,
    torso: InstanceId,
    limbs: Vec<Limb>,
    saved_root: [Option<Value>; 2],
    joints: Vec<ImpulseJointHandle>,
    pending: bool,
    /// Set when the player respawns: stand up where the root already is.
    pub(super) respawned: bool,
}

/// Contacts between two limbs of one ragdoll are ignored so limbs never push each other apart.
pub(super) struct SelfCollision<'a>(pub(super) &'a HashMap<ColliderHandle, InstanceId>);
impl PhysicsHooks for SelfCollision<'_> {
    fn filter_contact_pair(&self, c: &PairFilterContext) -> Option<SolverFlags> {
        match (self.0.get(&c.collider1), self.0.get(&c.collider2)) {
            (Some(a), Some(b)) if a == b => None,
            _ => Some(SolverFlags::COMPUTE_RIGID_IMPULSES),
        }
    }
}

/// Root and limbs of a standard rig, or `None` when the model has no torso to ragdoll.
fn rig(d: &DataModel, humanoid: InstanceId) -> Option<(InstanceId, Vec<InstanceId>)> {
    let model = d.parent(humanoid)?;
    let part = |name: &str| {
        d.child(model, name)
            .filter(|&i| d.class(i).is_some_and(|c| c.is_base_part()))
    };
    let root = part("HumanoidRootPart")?;
    let mut limbs = vec![part("LowerTorso")?];
    limbs.extend(BONES.iter().filter_map(|b| part(b.0)));
    Some((root, limbs))
}

impl World {
    /// Whether this rig can ragdoll at all (used to choose the respawn delay).
    pub(super) fn has_rig(d: &DataModel, humanoid: InstanceId) -> bool {
        rig(d, humanoid).is_some()
    }
    /// The torso the root of `player` must follow while ragdolled.
    pub(super) fn ragdoll_torso(&self, player: InstanceId) -> Option<InstanceId> {
        self.ragdolls
            .values()
            .find(|r| r.root == player && !r.respawned)
            .map(|r| r.torso)
    }
    /// Whether the humanoid currently has live ragdoll joints.
    pub fn is_ragdolled(&self, humanoid: InstanceId) -> bool {
        self.ragdolls.contains_key(&humanoid)
    }
    /// Scene edits for ragdolls that start or end. Must run before `sync`.
    pub(super) fn update_ragdolls(&mut self, d: &mut DataModel) {
        let mut humanoids = self.humanoids.clone();
        humanoids.extend(self.ragdolls.keys().copied());
        humanoids.sort();
        humanoids.dedup();
        for h in humanoids {
            let active = self.ragdolls.contains_key(&h);
            if d.class(h) != Some(C::Humanoid) {
                // Destroyed humanoids leave no joints behind.
                if active {
                    self.stand(d, h);
                }
                continue;
            }
            let dead = matches!(d.property(h, "Health"), Some(Value::Number(n)) if *n <= 0.);
            let respawned = self.ragdolls.get(&h).is_some_and(|r| r.respawned);
            let on_death = d.property(h, "RagdollOnDeath") != Some(&Value::Bool(false));
            let mut wanted = d.property(h, "Ragdoll") == Some(&Value::Bool(true));
            if dead && !respawned && on_death && !wanted && rig(d, h).is_some() {
                wanted = d.set_property(h, "Ragdoll", Value::Bool(true)).is_ok();
            }
            if wanted && !active {
                self.fall(d, h);
            } else if !wanted && active {
                self.stand(d, h);
            }
        }
    }
    fn fall(&mut self, d: &mut DataModel, h: InstanceId) {
        let Some((root, parts)) = rig(d, h) else {
            return;
        };
        let origin = Vector::from_array(vector(d, root, "Position"));
        let velocity = if Some(root) == self.player {
            self.velocity.to_array()
        } else {
            vector(d, root, "AssemblyLinearVelocity")
        };
        let limbs: Vec<_> = parts
            .iter()
            .map(|&id| Limb {
                id,
                saved: SAVED.map(|k| d.property(id, k).cloned()),
                offset: Vector::from_array(vector(d, id, "Position")) - origin,
                rotation: vector(d, id, "Rotation"),
            })
            .collect();
        for &id in &parts {
            let _ = d.set_property(id, "Anchored", Value::Bool(false));
            let _ = d.set_property(id, "CanCollide", Value::Bool(true));
            let _ = d.set_property(id, "LinearDamping", Value::Number(0.2));
            let _ = d.set_property(id, "AngularDamping", Value::Number(3.));
            let _ = d.set_property(id, "AssemblyLinearVelocity", Value::Vector3(velocity));
        }
        let saved_root = ROOT_SAVED.map(|k| d.property(root, k).cloned());
        let _ = d.set_property(root, "CanCollide", Value::Bool(false));
        if Some(root) != self.player {
            let _ = d.set_property(root, "Anchored", Value::Bool(true));
        }
        self.ragdolls.insert(
            h,
            Ragdoll {
                root,
                torso: parts[0],
                limbs,
                saved_root,
                joints: vec![],
                pending: true,
                respawned: false,
            },
        );
    }
    fn stand(&mut self, d: &mut DataModel, h: InstanceId) {
        let Some(r) = self.ragdolls.remove(&h) else {
            return;
        };
        for j in r.joints {
            self.sim.remove_impulse_joint(j);
        }
        for limb in &r.limbs {
            if let Some(link) = self.links.get(&limb.id) {
                self.limb_owner.remove(&link.col);
                self.sim.bodies[link.body].set_additional_solver_iterations(0);
            }
        }
        let mut origin = Vector::from_array(vector(d, r.root, "Position"));
        if !r.respawned {
            // Put the feet back on whatever is under the torso.
            let torso = Vector::from_array(vector(d, r.torso, "Position"));
            let half = vector(d, r.root, "Size")[1] * 0.5;
            let search = Search {
                group: "Default".into(),
                selected: r.limbs.iter().map(|l| l.id).chain([r.root]).collect(),
                ..Default::default()
            };
            let ground = self.search_ray(
                (torso + Vector::Y * 0.5).to_array(),
                [0., -(half * 2. + 2.), 0.],
                &search,
            );
            origin = match ground {
                Some(hit) => Vector::new(torso.x, hit.position[1] + half + 0.05, torso.z),
                None => torso + Vector::Y * half,
            };
            let _ = d.set_property(r.root, "Position", Value::Vector3(origin.to_array()));
        }
        for (key, value) in ROOT_SAVED.into_iter().zip(r.saved_root) {
            if let Some(value) = value {
                let _ = d.set_property(r.root, key, value);
            }
        }
        for limb in r.limbs {
            for (key, value) in SAVED.into_iter().zip(limb.saved) {
                if let Some(value) = value {
                    let _ = d.set_property(limb.id, key, value);
                }
            }
            let position = (origin + limb.offset).to_array();
            let _ = d.set_property(limb.id, "Position", Value::Vector3(position));
            let _ = d.set_property(limb.id, "Rotation", Value::Vector3(limb.rotation));
            for key in ["AssemblyLinearVelocity", "AssemblyAngularVelocity"] {
                let _ = d.set_property(limb.id, key, Value::Vector3([0.; 3]));
            }
        }
        if Some(r.root) == self.player {
            self.vertical = 0.;
            self.ground = false;
            self.platform = None;
        }
    }
    /// Create the joints of new ragdolls once `sync` has made their bodies dynamic.
    pub(super) fn join_ragdolls(&mut self, d: &DataModel) {
        let pending: Vec<_> = self
            .ragdolls
            .iter()
            .filter(|(_, r)| r.pending)
            .map(|(h, _)| *h)
            .collect();
        for h in pending {
            let Some(model) = d.parent(h) else { continue };
            let mut joints = vec![];
            for (child, parent, at_parent, at_child, limit) in BONES {
                let (Some(a), Some(b)) = (d.child(model, parent), d.child(model, child)) else {
                    continue;
                };
                let (Some(x), Some(y)) = (self.links.get(&a), self.links.get(&b)) else {
                    continue;
                };
                let (x, y) = (x.body, y.body);
                let anchor = |id, f: [f32; 3]| {
                    Vector::from_array(vector(d, id, "Size")) * Vector::from_array(f)
                };
                let (u, v) = (anchor(a, at_parent), anchor(b, at_child));
                let range = |r: [f32; 2]| r.map(f32::to_radians);
                let joint: GenericJoint = match limit {
                    Hinge(r) => RevoluteJointBuilder::new(Vector::X)
                        .local_anchor1(u)
                        .local_anchor2(v)
                        .limits(range(r))
                        .contacts_enabled(false)
                        .into(),
                    Ball(rx, ry, rz) => {
                        GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
                            .local_anchor1(u)
                            .local_anchor2(v)
                            .limits(JointAxis::AngX, range(rx))
                            .limits(JointAxis::AngY, range(ry))
                            .limits(JointAxis::AngZ, range(rz))
                            .contacts_enabled(false)
                            .build()
                    }
                };
                joints.push(self.sim.insert_impulse_joint(x, y, joint));
            }
            let Some(r) = self.ragdolls.get_mut(&h) else {
                continue;
            };
            r.joints = joints;
            r.pending = false;
            for limb in &r.limbs {
                if let Some(link) = self.links.get(&limb.id) {
                    self.limb_owner.insert(link.col, h);
                    self.sim.colliders[link.col]
                        .set_active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS);
                    let body = &mut self.sim.bodies[link.body];
                    body.set_additional_solver_iterations(8);
                    body.wake_up(true);
                }
            }
        }
    }
}
