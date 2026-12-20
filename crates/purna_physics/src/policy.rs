// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
use std::sync::LazyLock;
static POLICY: LazyLock<toml::Value> =
    LazyLock::new(|| toml::from_str(include_str!("../../../data/config/physics.toml")).unwrap());
pub(super) fn material(d: &DataModel, id: InstanceId) -> Option<[f32; 3]> {
    if d.property(id, "UseMaterialPhysics") != Some(&Value::Bool(true)) {
        return None;
    }
    let Value::Enum(index) = d.property(id, "Material")? else {
        return None;
    };
    let entry = POLICY["material"]
        .get(*purna_core::MATERIALS.get(*index)?)
        .unwrap_or(&POLICY["default_material"]);
    Some(["density", "friction", "elasticity"].map(|k| entry[k].as_float().unwrap() as f32))
}
pub(super) struct Groups {
    names: HashMap<String, usize>,
    masks: [u32; 32],
}
impl Default for Groups {
    fn default() -> Self {
        Self {
            names: HashMap::from([("Default".to_owned(), 0)]),
            masks: [u32::MAX; 32],
        }
    }
}
impl Groups {
    pub(super) fn filter(&self, name: &str) -> InteractionGroups {
        let i = self.names.get(name).copied().unwrap_or(0);
        InteractionGroups::new(
            Group::from_bits_retain(1 << i),
            Group::from_bits_retain(self.masks[i]),
            InteractionTestMode::And,
        )
    }
}
impl World {
    pub fn register_group(&mut self, name: &str) -> bool {
        let i = self.groups.names.len();
        if name.is_empty() || i >= 32 || self.groups.names.contains_key(name) {
            return false;
        }
        self.groups.names.insert(name.into(), i);
        self.hierarchy = 0;
        true
    }
    pub fn set_collidable(&mut self, a: &str, b: &str, on: bool) -> bool {
        let (Some(&i), Some(&j)) = (self.groups.names.get(a), self.groups.names.get(b)) else {
            return false;
        };
        for (x, y) in [(i, j), (j, i)] {
            if on {
                self.groups.masks[x] |= 1 << y
            } else {
                self.groups.masks[x] &= !(1 << y)
            }
        }
        self.hierarchy = 0;
        true
    }
}
#[test]
fn group_and_query_filter() {
    let mut w = World::default();
    assert!(w.register_group("Props"));
    assert!(w.set_collidable("Default", "Props", false));
    let mut d = DataModel::new();
    let id = d.create(C::Part, d.service(C::Workspace)).unwrap();
    d.set_property(id, "Position", Value::Vector3([0., 9., 0.]))
        .unwrap();
    d.set_property(id, "CollisionGroup", Value::Text("Props".into()))
        .unwrap();
    d.set_property(id, "UseMaterialPhysics", Value::Bool(true))
        .unwrap();
    assert_eq!(material(&d, id).unwrap()[0], 0.7);
    w.refresh_queries(&d);
    let o = [0., 11., 0.];
    let dir = [0., -4., 0.];
    assert!(w.raycast(o, dir).is_none());
    assert_eq!(w.raycast_filtered(o, dir, "Props", &[]).unwrap().part, id);
    assert!(w.raycast_filtered(o, dir, "Props", &[id]).is_none());
}
