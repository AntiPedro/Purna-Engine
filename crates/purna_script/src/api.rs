// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Native DataModel API shared by all scripts in a session.
use super::*;
use glam::{EulerRot, Quat, Vec3};
use purna_physics::{Search, Volume};
pub type ApiResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub type Id = InstanceId;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame(pub Vec3, pub Quat);
impl Frame {
    pub fn read(d: &DataModel, id: InstanceId) -> Option<Self> {
        let Some(Value::Vector3(p)) = d.property(id, "Position") else {
            return None;
        };
        let Some(Value::Vector3(r)) = d.property(id, "Rotation") else {
            return None;
        };
        let [x, y, z] = r.map(f32::to_radians);
        Some(Self(
            Vec3::from_array(*p),
            Quat::from_euler(EulerRot::XYZ, x, y, z),
        ))
    }
    pub fn write(self, d: &mut DataModel, id: InstanceId) -> ApiResult<()> {
        if Self::read(d, id).is_none() || !self.0.is_finite() || !self.1.is_finite() {
            return Err("invalid CFrame or target".into());
        }
        let (x, y, z) = self.1.to_euler(EulerRot::XYZ);
        d.set_property(
            id,
            "Rotation",
            Value::Vector3([x, y, z].map(f32::to_degrees)),
        )?;
        d.set_property(id, "Position", Value::Vector3(self.0.to_array()))?;
        Ok(())
    }
}
/// Properties stored as dotted full names that scripts see as Instances, with the classes they accept.
/// Reference properties stored as instance paths, with the classes each one accepts.
/// An empty name means "any BasePart".
pub fn ref_targets(class: C, key: &str) -> Option<&'static str> {
    match (class, key) {
        (
            C::WeldConstraint | C::Weld | C::ManualWeld | C::ManualGlue | C::Glue | C::Snap,
            "Part0" | "Part1",
        ) => Some(""),
        (
            C::Beam
            | C::Trail
            | C::HingeConstraint
            | C::BallSocketConstraint
            | C::PrismaticConstraint
            | C::SpringConstraint
            | C::RopeConstraint
            | C::RodConstraint
            | C::RigidConstraint
            | C::CylindricalConstraint
            | C::PlaneConstraint,
            "Attachment0" | "Attachment1",
        ) => Some("Attachment"),
        (C::Sound, "SoundGroup") => Some("SoundGroup"),
        (C::Player, "Team") => Some("Team"),
        (C::BillboardGui | C::SurfaceGui, "Adornee") => Some(""),
        _ => None,
    }
}
pub fn descendants(d: &DataModel, id: InstanceId, deep: bool) -> Vec<InstanceId> {
    let mut ids = d.children(id).to_vec();
    if deep {
        let mut i = 0;
        while i < ids.len() {
            ids.extend_from_slice(d.children(ids[i]));
            i += 1;
        }
    }
    ids
}
fn ancestors(d: &DataModel, id: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
    std::iter::successors(d.parent(id), |&p| d.parent(p))
}
fn is_a(d: &DataModel, id: InstanceId, base: &str) -> bool {
    d.class(id)
        .is_some_and(|c| c.name() == base || purna_core::schema::API.is_a(c.name(), base))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Obj(Id),
    Service(String),
    Property(Id, String),
    Virtual(u64),
    Reply(u64),
}
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ScriptValue {
    #[default]
    Nil,
    Boolean(bool),
    Number(f64),
    String(String),
    Vector([f32; 3]),
    Frame(Frame),
    Ref(Key),
    List(Vec<ScriptValue>),
    Map(HashMap<String, ScriptValue>),
}
impl ScriptValue {
    pub fn obj(id: Id) -> Self {
        Self::Ref(Key::Obj(id))
    }
    pub fn id(&self) -> ApiResult<Id> {
        if let Self::Ref(Key::Obj(i)) = self {
            Ok(*i)
        } else {
            Err("expected instance".into())
        }
    }
    pub fn key(&self) -> ApiResult<Key> {
        if let Self::Ref(k) = self {
            Ok(k.clone())
        } else {
            Err("expected reference".into())
        }
    }
    pub fn text(&self) -> ApiResult<&str> {
        if let Self::String(s) = self {
            Ok(s)
        } else {
            Err("expected string".into())
        }
    }
    pub fn num(&self) -> ApiResult<f64> {
        if let Self::Number(n) = self {
            if n.is_finite() {
                return Ok(*n);
            }
        }
        Err("expected finite number".into())
    }
    pub fn vec(&self) -> ApiResult<[f32; 3]> {
        if let Self::Vector(v) = self {
            if v.iter().all(|x| x.is_finite()) {
                return Ok(*v);
            }
        }
        Err("expected vector".into())
    }
    pub fn value(&self, old: Option<&Value>) -> ApiResult<Value> {
        Ok(match self {
            Self::Boolean(b) => Value::Bool(*b),
            Self::Number(n)
                if matches!(old, Some(Value::Enum(_))) && *n >= 0. && n.fract() == 0. =>
            {
                Value::Enum(*n as usize)
            }
            Self::Number(_) => Value::Number(self.num()?),
            Self::String(s) if s.len() <= 4096 => Value::Text(s.clone()),
            // `UDim2` and `UDim` cross the ABI as arrays of four or two numbers.
            Self::List(items) if matches!(old, Some(Value::UDim2(_))) => {
                if !matches!(items.len(), 2 | 4) {
                    return Err("expected UDim2 or UDim".into());
                }
                let mut v = [0.; 4];
                for (slot, item) in v.iter_mut().zip(items) {
                    *slot = item.num()? as f32;
                }
                Value::UDim2(v)
            }
            Self::Vector(_) if matches!(old, Some(Value::Color3(_))) => Value::Color3(self.vec()?),
            Self::Vector(_) => Value::Vector3(self.vec()?),
            _ => return Err("invalid property value".into()),
        })
    }
    pub fn field(&self, k: &str) -> &Self {
        if let Self::Map(m) = self {
            m.get(k).unwrap_or(&Self::Nil)
        } else {
            &Self::Nil
        }
    }
}
impl From<&Value> for ScriptValue {
    fn from(v: &Value) -> Self {
        match v {
            Value::Bool(b) => Self::Boolean(*b),
            Value::Text(s) => Self::String(s.clone()),
            Value::Number(n) => Self::Number(*n),
            Value::Enum(i) => Self::Number(*i as f64),
            Value::Vector3(a) | Value::Color3(a) => Self::Vector(*a),
            Value::UDim2(a) => Self::List(a.iter().map(|&n| Self::Number(n.into())).collect()),
        }
    }
}
pub fn arg(a: &[ScriptValue], i: usize) -> &ScriptValue {
    a.get(i).unwrap_or(&ScriptValue::Nil)
}
pub fn obj(i: Option<Id>) -> ScriptValue {
    i.map_or(ScriptValue::Nil, ScriptValue::obj)
}
fn list(ids: impl IntoIterator<Item = Id>) -> ScriptValue {
    ScriptValue::List(ids.into_iter().map(ScriptValue::obj).collect())
}
impl Api {
    pub fn construct(
        &mut self,
        space: &str,
        name: &str,
        a: &[ScriptValue],
    ) -> ApiResult<ScriptValue> {
        let x = arg(a, 0);
        let y = arg(a, 1);
        match (space, name) {
            ("Instance", "new") => {
                let kind = x.text()?;
                let d = &mut self.d;
                let class = if kind == "Player" {
                    C::Player
                } else {
                    C::INSERTABLE
                        .iter()
                        .copied()
                        .find(|c| {
                            c.name() == kind
                                && !matches!(c, C::Script | C::LocalScript | C::ModuleScript)
                                && purna_core::schema::support(c.name())
                                    != purna_core::schema::Support::Placeholder
                        })
                        .ok_or_else(|| format!("Unable to create an Instance of type \"{kind}\""))?
                };
                let parent = if *y == ScriptValue::Nil {
                    d.service(if class == C::ScreenGui {
                        C::StarterGui
                    } else {
                        C::Workspace
                    })
                } else {
                    y.id()?
                };
                if d.locked(parent) || d.len() >= purna_core::MAX_SCRIPT_INSTANCES {
                    return Err("Locked parent or instance limit".into());
                }
                if ancestors(d, parent).take(256).count() >= 256 {
                    return Err("Hierarchy limit".into());
                }
                let id = d.create(class, parent)?;
                d.place_new(id);
                Ok(ScriptValue::obj(id))
            }
            ("CFrame", "Angles") => Ok(ScriptValue::Frame(Frame(
                Vec3::ZERO,
                Quat::from_euler(
                    EulerRot::XYZ,
                    x.num()? as f32,
                    y.num()? as f32,
                    arg(a, 2).num()? as f32,
                ),
            ))),
            _ => Err(format!("unknown constructor {space}.{name}").into()),
        }
    }
    fn service(&self, k: &str) -> Option<ScriptValue> {
        if matches!(
            k,
            "RunService"
                | "UserInputService"
                | "TweenService"
                | "CollectionService"
                | "Debris"
                | "HttpService"
                | "PathfindingService"
        ) {
            return Some(ScriptValue::Ref(Key::Service(k.into())));
        }
        self.d
            .children(self.d.root())
            .iter()
            .find(|&&i| self.d.class(i).is_some_and(|c| c.name() == k))
            .copied()
            .map(ScriptValue::obj)
    }
    pub fn get(&self, t: &ScriptValue, k: &str) -> ApiResult<ScriptValue> {
        if let ScriptValue::Map(m) = t {
            return Ok(m.get(k).cloned().unwrap_or_default());
        }
        if let Some(v) = self.member(t, k) {
            return Ok(v);
        }
        let id = t.id()?;
        let d = &self.d;
        if k == "Parent" {
            return Ok(obj(d.parent(id)));
        }
        let c = d.class(id).ok_or("removed instance")?;
        if k == "Name" {
            return Ok(ScriptValue::String(d.name(id).unwrap_or_default().into()));
        }
        if k == "ClassName" {
            return Ok(ScriptValue::String(c.name().into()));
        }
        if id == d.root() {
            if let Some(s) = self.service(k) {
                return Ok(s);
            }
        }
        if ref_targets(c, k).is_some() {
            return Ok(if let Some(Value::Text(p)) = d.property(id, k) {
                obj(d.resolve_path(p))
            } else {
                ScriptValue::Nil
            });
        }
        if k == "CFrame" {
            if let Some(f) = Frame::read(d, id) {
                return Ok(ScriptValue::Frame(f));
            }
        }
        if matches!(
            (c, k),
            (C::Camera, "CameraSubject") | (C::ObjectValue | C::CFrameValue, "Value")
        ) {
            let v = self.held.get(&id).cloned().unwrap_or_else(|| {
                if c == C::CFrameValue {
                    ScriptValue::Frame(Frame(Vec3::ZERO, Quat::IDENTITY))
                } else {
                    ScriptValue::Nil
                }
            });
            return Ok(if v.id().is_ok_and(|i| d.class(i).is_none()) {
                ScriptValue::Nil
            } else {
                v
            });
        }
        if let Some(i) = d.child(id, k) {
            return Ok(ScriptValue::obj(i));
        }
        if let Some(v) = d.property(id, k) {
            return Ok(v.into());
        }
        if k == "HumanoidRootPart" && c == C::Part && d.name(id) == Some("Player") {
            return Ok(ScriptValue::Nil);
        }
        Err(format!(
            "{k} is not a valid member of {} \"{}\"",
            c.name(),
            d.name(id).unwrap_or_default()
        )
        .into())
    }
    pub fn set(&mut self, t: &ScriptValue, k: &str, v: ScriptValue) -> ApiResult<()> {
        if let ScriptValue::Ref(Key::Virtual(i)) = t {
            return self.virtual_set(*i, k, v);
        }
        if matches!(t, ScriptValue::Ref(Key::Service(s)) if s == "LocalPlayer")
            && matches!(k, "Team" | "TeamColor" | "Neutral")
        {
            let player = self.player_instance().ok_or("no player")?;
            return self.set(&ScriptValue::obj(player), k, v);
        }
        let id = t.id()?;
        let d = &mut self.d;
        let c = d.class(id).ok_or("removed instance")?;
        if d.locked(id) || matches!(k, "Source" | "Locked") {
            return Err("read-only".into());
        }
        if let Some(want) = ref_targets(c, k) {
            let path = if v == ScriptValue::Nil {
                String::new()
            } else {
                let target = v.id()?;
                if !d.class(target).is_some_and(|cls| {
                    if want.is_empty() {
                        cls.is_base_part()
                    } else {
                        cls.name() == want
                    }
                }) {
                    return Err(format!(
                        "{k} expects a {}",
                        if want.is_empty() { "BasePart" } else { want }
                    )
                    .into());
                }
                d.path_of(target).ok_or("removed instance")?
            };
            if d.property(id, k) == Some(&Value::Text(path.clone())) {
                return Ok(());
            }
            let previous = match d.property(id, k) {
                Some(Value::Text(p)) => d.resolve_path(p),
                _ => None,
            };
            d.set_property(id, k, Value::Text(path))?;
            if c == C::Player && k == "Team" {
                self.joined_team(id, previous)?;
            }
        } else if matches!(
            (c, k),
            (C::Camera, "CameraSubject") | (C::ObjectValue | C::CFrameValue, "Value")
        ) {
            if c == C::CFrameValue {
                if !matches!(v, ScriptValue::Frame(_)) {
                    return Err("expected CFrame".into());
                }
            } else if v != ScriptValue::Nil {
                v.id()?;
            }
            if self.get(t, k)? == v {
                return Ok(());
            }
            self.held.insert(id, v);
        } else if k == "Parent" {
            let p = v.id()?;
            if d.locked(p) || d.protected_tree(id) {
                return Err("read-only".into());
            }
            if ancestors(d, p).take(255).count() >= 255 {
                return Err("parent nesting limit".into());
            }
            d.reparent(id, p)?;
        } else if k == "Name" {
            let s = v.text()?;
            if s.len() >= 256 {
                return Err("name too long".into());
            }
            if d.name(id) == Some(s) {
                return Ok(());
            }
            d.set_name(id, s)?;
        } else if k == "CFrame" {
            let ScriptValue::Frame(f) = v else {
                return Err("expected CFrame".into());
            };
            f.write(d, id)?;
        } else {
            let old = d.property(id, k);
            let next = if c == C::IntValue && k == "Value" {
                Value::Number(v.num()?.round())
            } else {
                v.value(old)?
            };
            if old == Some(&next) {
                return Ok(());
            }
            if matches!(c, C::IntConstrainedValue | C::DoubleConstrainedValue)
                && matches!(k, "MinValue" | "MaxValue" | "Value")
            {
                let keys = ["MinValue", "MaxValue", "Value"];
                let before = keys.map(|key| d.property(id, key).cloned());
                d.set_property(id, k, next)?;
                let changed = keys.map(|key| d.property(id, key).cloned());
                for ((key, from), to) in keys.into_iter().zip(before).zip(changed) {
                    if from != to {
                        self.changed(id, key);
                    }
                }
                return Ok(());
            }
            d.set_property(id, k, next)?;
        }
        self.changed(id, k);
        Ok(())
    }

    pub fn call(&mut self, t: &ScriptValue, k: &str, a: &[ScriptValue]) -> ApiResult<ScriptValue> {
        let x = arg(a, 0);
        let y = arg(a, 1);
        if let Some(method) = k.strip_prefix("?") {
            let result = match method {
                "set" => self.set(t, x.text()?, y.clone()).map(|_| ScriptValue::Nil),
                "get" => self.get(t, x.text()?),
                "new" => self.construct("Instance", "new", a),
                _ if !method.starts_with('?') => self.call(t, method, a),
                _ => return Err("invalid method".into()),
            };
            return Ok(ScriptValue::Boolean(result.is_ok()));
        }
        if !matches!(t, ScriptValue::Ref(Key::Obj(_))) {
            return self.system(t, k, a);
        }
        let i = t.id()?;
        let d = &mut self.d;
        let c = d.class(i).ok_or("removed instance")?;
        Ok(match k {
            "IsA" => ScriptValue::Boolean(is_a(d, i, x.text()?)),
            "GetPropertyChangedSignal" => {
                let key = x.text()?;
                if key != "Name"
                    && d.property(i, key).is_none()
                    && !(key == "Value" && c.is_value_object())
                {
                    return Err(format!("{key} is not a valid property").into());
                }
                ScriptValue::Ref(Key::Property(i, key.into()))
            }
            "GetService" if i == d.root() => self.service(x.text()?).ok_or("Unknown service")?,
            "GetChildren" | "GetDescendants" => list(descendants(d, i, k == "GetDescendants")),
            "FindFirstChild"
            | "FindFirstChildOfClass"
            | "FindFirstChildWhichIsA"
            | "FindFirstAncestor"
            | "FindFirstAncestorOfClass"
            | "FindFirstAncestorWhichIsA"
            | "WaitForChild" => {
                let s = x.text()?;
                let test = |&id: &Id| {
                    if k.ends_with("WhichIsA") {
                        is_a(d, id, s)
                    } else if k.ends_with("OfClass") {
                        d.class(id).is_some_and(|v| v.name() == s)
                    } else {
                        d.name(id) == Some(s)
                    }
                };
                obj(if k.contains("Ancestor") {
                    ancestors(d, i).find(test)
                } else {
                    descendants(d, i, *y == ScriptValue::Boolean(true))
                        .into_iter()
                        .find(test)
                })
            }
            "IsDescendantOf" => {
                let id = x.id()?;
                ScriptValue::Boolean(ancestors(d, i).any(|p| p == id))
            }
            "IsAncestorOf" => ScriptValue::Boolean(ancestors(d, x.id()?).any(|p| p == i)),
            "GetFullName" => {
                let mut names: Vec<_> = std::iter::once(i)
                    .chain(ancestors(d, i))
                    .take_while(|&id| id != d.root())
                    .filter_map(|id| d.name(id))
                    .collect();
                names.reverse();
                ScriptValue::String(names.join("."))
            }
            "Clone" => {
                if d.locked(i) || d.len() + d.subtree_len(i) > purna_core::MAX_SCRIPT_INSTANCES {
                    return Err("cannot clone locked or oversized tree".into());
                }
                ScriptValue::obj(d.clone_tree(i)?)
            }
            "Destroy" => {
                if d.protected_tree(i) {
                    return Err("read-only".into());
                }
                d.destroy(i)?;
                self.prune_removed();
                ScriptValue::Nil
            }
            "AddTag" | "RemoveTag" => {
                let s = x.text()?;
                let on = k == "AddTag";
                let tags = d.tags(i)?;
                if d.locked(i) || (on && tags.len() >= 256 && !tags.contains(s.trim())) {
                    return Err("read-only or tag limit".into());
                }
                d.set_tag(i, s, on)?;
                ScriptValue::Nil
            }
            "HasTag" => ScriptValue::Boolean(d.tags(i)?.contains(x.text()?.trim())),
            "GetTags" => ScriptValue::List(
                d.tags(i)?
                    .iter()
                    .cloned()
                    .map(ScriptValue::String)
                    .collect(),
            ),
            "GetAttributes" => ScriptValue::Map(
                d.attributes(i)?
                    .iter()
                    .map(|(k, v)| (k.clone(), v.into()))
                    .collect(),
            ),
            "GetAttribute" => d
                .attributes(i)?
                .get(x.text()?.trim())
                .map(ScriptValue::from)
                .unwrap_or_default(),
            "SetAttribute" => {
                let s = x.text()?.trim();
                let m = d.attributes(i)?;
                if d.locked(i) || s.starts_with("RBX") || (m.len() >= 256 && !m.contains_key(s)) {
                    return Err("read-only or attribute limit".into());
                }
                d.set_attribute(
                    i,
                    s,
                    if *y == ScriptValue::Nil {
                        None
                    } else {
                        Some(y.value(None)?)
                    },
                )?;
                ScriptValue::Nil
            }
            "ApplyImpulse" | "ApplyAngularImpulse" | "ApplyImpulseAtPosition" => {
                self.world.impulse(
                    d,
                    i,
                    x.vec()?,
                    if k == "ApplyImpulseAtPosition" {
                        Some(y.vec()?)
                    } else {
                        None
                    },
                    k == "ApplyAngularImpulse",
                )?;
                ScriptValue::Nil
            }
            "GetMass" | "GetVelocityAtPosition" => {
                self.world.refresh_queries(d);
                if k == "GetMass" {
                    ScriptValue::Number(
                        self.world
                            .part_mass(i)
                            .ok_or("expected BasePart in Workspace")?
                            as f64,
                    )
                } else {
                    ScriptValue::Vector(
                        self.world
                            .point_velocity(i, x.vec()?)
                            .ok_or("expected BasePart in Workspace")?,
                    )
                }
            }
            "Raycast"
            | "Spherecast"
            | "Blockcast"
            | "Shapecast"
            | "GetPartsInPart"
            | "GetPartBoundsInBox"
            | "GetPartBoundsInRadius"
                if c == C::Workspace =>
            {
                self.query(k, a)?
            }
            _ => return self.system(t, k, a),
        })
    }
    fn query(&mut self, k: &str, a: &[ScriptValue]) -> ApiResult<ScriptValue> {
        let x = arg(a, 0);
        let y = arg(a, 1);
        let (vol, n) = match k {
            "Raycast" => (None, 1),
            "Shapecast" | "GetPartsInPart" => (Some(Volume::Part(x.id()?)), 1),
            "Spherecast" | "GetPartBoundsInRadius" => {
                (Some(Volume::Sphere(x.vec()?, y.num()? as f32)), 2)
            }
            _ => {
                let f = match x {
                    ScriptValue::Frame(f) => *f,
                    _ => Frame(Vec3::from_array(x.vec()?), Quat::IDENTITY),
                };
                (
                    Some(Volume::Block(f.0.to_array(), f.1.to_array(), y.vec()?)),
                    2,
                )
            }
        };
        let parts = k.starts_with("Get");
        let p = arg(a, n + usize::from(!parts));
        let mut s = Search::default();
        if let ScriptValue::Map(_) = p {
            if let ScriptValue::String(group) = p.field("CollisionGroup") {
                s.group = group.clone()
            }
            s.include = match p.field("FilterType") {
                ScriptValue::Nil | ScriptValue::Number(0.) => false,
                ScriptValue::Number(1.) => true,
                _ => return Err("invalid FilterType".into()),
            };
            s.respect_collide = *p.field("RespectCanCollide") == ScriptValue::Boolean(true);
            s.limit = p.field("MaxParts").num().unwrap_or_default() as usize;
            if let ScriptValue::List(items) = p.field("FilterDescendantsInstances") {
                for item in items {
                    let id = item.id()?;
                    if s.selected.insert(id) {
                        s.selected.extend(descendants(&self.d, id, true))
                    }
                }
            }
        }
        // A post-step callback may change the scene between two casts.
        let world = if self.post_world.queries_current(&self.d)
            || (vol.is_none()
                && self
                    .post_world
                    .ray_tree_valid(&self.d, x.vec()?, y.vec()?, &s))
        {
            self.post_world.as_ref()
        } else {
            if !self.world.queries_current(&self.d) {
                self.world.refresh_queries(&self.d);
            }
            &self.world
        };
        if parts {
            return Ok(list(world.find_parts(vol.ok_or("missing volume")?, &s)));
        }
        let dir = arg(a, n).vec()?;
        let Some(h) = (match vol {
            Some(v) => world.cast(v, dir, &s),
            None => world.search_ray(x.vec()?, dir, &s),
        }) else {
            return Ok(ScriptValue::Nil);
        };
        Ok(ScriptValue::Map(HashMap::from([
            ("Instance".into(), ScriptValue::obj(h.part)),
            ("Position".into(), ScriptValue::Vector(h.position)),
            ("Normal".into(), ScriptValue::Vector(h.normal)),
            ("Distance".into(), ScriptValue::Number(h.distance as f64)),
            (
                "Material".into(),
                self.d
                    .property(h.part, "Material")
                    .map(ScriptValue::from)
                    .unwrap_or_default(),
            ),
        ])))
    }
}

#[test]
fn post_rays_reuse_live_broad_phase_until_scene_changes() -> ApiResult<()> {
    let mut api = Api::default();
    let id = api.d.create(C::Part, api.d.service(C::Workspace))?;
    api.d.set_property(id, "Anchored", Value::Bool(true))?;
    api.d
        .set_property(id, "Position", Value::Vector3([42., 8., 0.]))?;
    api.post_world.refresh_queries(&api.d);
    let ray = [
        ScriptValue::Vector([42., 10., 0.]),
        ScriptValue::Vector([0., -4., 0.]),
    ];
    assert!(matches!(api.query("Raycast", &ray)?, ScriptValue::Map(_)));
    assert!(!api.world.queries_current(&api.d));
    api.d
        .set_property(id, "Position", Value::Vector3([70., 8., 0.]))?;
    assert!(matches!(api.query("Raycast", &ray)?, ScriptValue::Nil));
    assert!(api.world.queries_current(&api.d));
    Ok(())
}

#[test]
fn post_ray_checks_new_blocks_between_solver_ticks() -> ApiResult<()> {
    let mut api = Api::default();
    let ws = api.d.service(C::Workspace);
    api.post_world.refresh_queries(&api.d);
    let ray = [
        ScriptValue::Vector([80., 10., 0.]),
        ScriptValue::Vector([0., -4., 0.]),
    ];
    let id = api.d.create(C::Part, ws)?;
    assert!(matches!(api.query("Raycast", &ray)?, ScriptValue::Nil));
    assert!(!api.world.queries_current(&api.d));
    api.d
        .set_property(id, "Position", Value::Vector3([80., 8., 0.]))?;
    assert!(matches!(api.query("Raycast", &ray)?, ScriptValue::Map(_)));
    Ok(())
}
