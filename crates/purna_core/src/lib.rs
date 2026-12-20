//! Purna Engine core: the Instance tree (Roblox-style DataModel), services and typed properties.
//!
//! This crate is engine-agnostic: it holds the data model only. Bevy ECS sync lives in the editor/runtime.

pub mod world;

/// Engine facade: upstream ECS/app crates under Purna names, so Purna code never names them directly.
pub mod engine {
    pub use bevy_app as app;
    pub use bevy_ecs as ecs;
    pub use bevy_math as math;
    pub use bevy_reflect as reflect;
    pub use bevy_transform as transform;
}

use std::collections::BTreeMap;

use thiserror::Error;

/// Names of the top-level services shown in the Explorer, in display order.
pub const SERVICES: &[&str] = &[
    "Workspace",
    "Players",
    "Lighting",
    "ReplicatedFirst",
    "ReplicatedStorage",
    "ServerScriptService",
    "ServerStorage",
    "StarterGui",
    "StarterPack",
];

/// Errors produced by [`DataModel`] operations.
#[derive(Debug, Error, PartialEq)]
pub enum CoreError {
    /// The id does not refer to a live instance.
    #[error("instance {0:?} does not exist")]
    NoSuchInstance(InstanceId),
    /// Services and the root cannot be destroyed or reparented.
    #[error("services cannot be destroyed or moved")]
    ProtectedInstance,
    /// Reparenting would make an instance its own ancestor.
    #[error("cannot parent an instance to itself or its descendant")]
    Cycle,
    /// The class has no such property.
    #[error("class {class} has no property {name}")]
    NoSuchProperty { class: &'static str, name: String },
    /// The value type does not match the property type.
    #[error("property {0} expects a different value type")]
    TypeMismatch(String),
}

/// Handle to an instance inside a [`DataModel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceId(usize);

/// The class of an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassName {
    DataModel,
    Workspace,
    Players,
    Lighting,
    ReplicatedFirst,
    ReplicatedStorage,
    ServerScriptService,
    ServerStorage,
    StarterGui,
    StarterPack,
    Folder,
    Model,
    Part,
    SpawnLocation,
    Camera,
    Terrain,
    Script,
}

impl ClassName {
    /// Classes users can insert from the Explorer context menu.
    pub const INSERTABLE: &'static [ClassName] = &[
        ClassName::Part,
        ClassName::Model,
        ClassName::Folder,
        ClassName::Script,
    ];

    /// The class name as shown to users.
    pub fn name(self) -> &'static str {
        match self {
            ClassName::DataModel => "DataModel",
            ClassName::Workspace => "Workspace",
            ClassName::Players => "Players",
            ClassName::Lighting => "Lighting",
            ClassName::ReplicatedFirst => "ReplicatedFirst",
            ClassName::ReplicatedStorage => "ReplicatedStorage",
            ClassName::ServerScriptService => "ServerScriptService",
            ClassName::ServerStorage => "ServerStorage",
            ClassName::StarterGui => "StarterGui",
            ClassName::StarterPack => "StarterPack",
            ClassName::Folder => "Folder",
            ClassName::Model => "Model",
            ClassName::Part => "Part",
            ClassName::SpawnLocation => "SpawnLocation",
            ClassName::Camera => "Camera",
            ClassName::Terrain => "Terrain",
            ClassName::Script => "Script",
        }
    }

    /// Whether this class is a service (or the root) that cannot be destroyed.
    pub fn is_service(self) -> bool {
        matches!(
            self,
            ClassName::DataModel
                | ClassName::Workspace
                | ClassName::Players
                | ClassName::Lighting
                | ClassName::ReplicatedFirst
                | ClassName::ReplicatedStorage
                | ClassName::ServerScriptService
                | ClassName::ServerStorage
                | ClassName::StarterGui
                | ClassName::StarterPack
        )
    }

    /// The editable properties of this class, in display order.
    pub fn schema(self) -> &'static [PropDef] {
        match self {
            ClassName::Part => PART_PROPS,
            ClassName::SpawnLocation => SPAWN_PROPS,
            ClassName::Camera => CAMERA_PROPS,
            ClassName::Script => SCRIPT_PROPS,
            ClassName::Lighting => LIGHTING_PROPS,
            _ => &[],
        }
    }
}

/// Type (and default) of a property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    Bool(bool),
    Number(f64),
    Text(&'static str),
    Vector3([f32; 3]),
    Color3([f32; 3]),
    /// Options and the default option index.
    Enum(&'static [&'static str], usize),
}

/// A property definition: the single source of truth the Properties panel is generated from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropDef {
    pub name: &'static str,
    pub category: &'static str,
    pub kind: PropKind,
}

impl PropDef {
    /// The default value for this property.
    pub fn default_value(&self) -> Value {
        match self.kind {
            PropKind::Bool(b) => Value::Bool(b),
            PropKind::Number(n) => Value::Number(n),
            PropKind::Text(s) => Value::Text(s.to_owned()),
            PropKind::Vector3(v) => Value::Vector3(v),
            PropKind::Color3(c) => Value::Color3(c),
            PropKind::Enum(_, i) => Value::Enum(i),
        }
    }

    fn accepts(&self, v: &Value) -> bool {
        match (&self.kind, v) {
            (PropKind::Bool(_), Value::Bool(_))
            | (PropKind::Number(_), Value::Number(_))
            | (PropKind::Text(_), Value::Text(_))
            | (PropKind::Vector3(_), Value::Vector3(_))
            | (PropKind::Color3(_), Value::Color3(_)) => true,
            (PropKind::Enum(opts, _), Value::Enum(i)) => *i < opts.len(),
            _ => false,
        }
    }
}

/// A property value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
    Vector3([f32; 3]),
    Color3([f32; 3]),
    /// Index into the property's option list.
    Enum(usize),
}

const MATERIALS: &[&str] = &[
    "Plastic", "Wood", "Metal", "Concrete", "Grass", "Glass", "Neon", "Brick", "Marble",
];
const SHAPES: &[&str] = &["Block", "Sphere", "Cylinder", "Wedge", "CornerWedge"];

const fn p(name: &'static str, category: &'static str, kind: PropKind) -> PropDef {
    PropDef {
        name,
        category,
        kind,
    }
}

const PART_PROPS: &[PropDef] = &[
    p("Color", "Appearance", PropKind::Color3([0.63, 0.65, 0.68])),
    p("Material", "Appearance", PropKind::Enum(MATERIALS, 0)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Rotation", "Transform", PropKind::Vector3([0.0, 0.0, 0.0])),
    p("Size", "Transform", PropKind::Vector3([4.0, 1.2, 2.0])),
    p("Shape", "Data", PropKind::Enum(SHAPES, 0)),
    p("Anchored", "Behavior", PropKind::Bool(false)),
    p("CanCollide", "Behavior", PropKind::Bool(true)),
];
const SPAWN_PROPS: &[PropDef] = &[
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Size", "Transform", PropKind::Vector3([6.0, 1.0, 6.0])),
    p("Enabled", "Behavior", PropKind::Bool(true)),
];
const CAMERA_PROPS: &[PropDef] = &[p("FieldOfView", "Camera", PropKind::Number(70.0))];
const SCRIPT_PROPS: &[PropDef] = &[
    p("Disabled", "Behavior", PropKind::Bool(false)),
    p("Source", "Data", PropKind::Text("print(\"Hello, Purna!\")")),
];
const LIGHTING_PROPS: &[PropDef] = &[
    p("Brightness", "Appearance", PropKind::Number(2.0)),
    p("ClockTime", "Appearance", PropKind::Number(14.0)),
    p(
        "Ambient",
        "Appearance",
        PropKind::Color3([0.27, 0.27, 0.27]),
    ),
    p("FogEnd", "Appearance", PropKind::Number(100_000.0)),
];

#[derive(Debug)]
struct Node {
    class: ClassName,
    name: String,
    parent: Option<InstanceId>,
    children: Vec<InstanceId>,
    props: BTreeMap<&'static str, Value>,
}

/// The tree of all instances (Roblox `game`).
#[derive(Debug)]
pub struct DataModel {
    nodes: Vec<Option<Node>>,
}

impl Default for DataModel {
    fn default() -> Self {
        Self::new()
    }
}

impl DataModel {
    /// Creates a model with all services plus a default Baseplate, SpawnLocation, Camera and Terrain.
    pub fn new() -> Self {
        let mut m = DataModel { nodes: Vec::new() };
        let root = m.alloc(ClassName::DataModel, "game", None);
        for class in [
            ClassName::Workspace,
            ClassName::Players,
            ClassName::Lighting,
            ClassName::ReplicatedFirst,
            ClassName::ReplicatedStorage,
            ClassName::ServerScriptService,
            ClassName::ServerStorage,
            ClassName::StarterGui,
            ClassName::StarterPack,
        ] {
            m.alloc(class, class.name(), Some(root));
        }
        let ws = m.service(ClassName::Workspace);
        for class in [
            ClassName::Camera,
            ClassName::Terrain,
            ClassName::SpawnLocation,
        ] {
            let _ = m.create(class, ws);
        }
        if let Ok(base) = m.create(ClassName::Part, ws) {
            let _ = m.set_name(base, "Baseplate");
            let _ = m.set_property(base, "Size", Value::Vector3([512.0, 20.0, 512.0]));
            let _ = m.set_property(base, "Position", Value::Vector3([0.0, -10.0, 0.0]));
            let _ = m.set_property(base, "Anchored", Value::Bool(true));
        }
        let sss = m.service(ClassName::ServerScriptService);
        let _ = m.create(ClassName::Script, sss);
        m
    }

    fn alloc(&mut self, class: ClassName, name: &str, parent: Option<InstanceId>) -> InstanceId {
        let id = InstanceId(self.nodes.len());
        let props = class
            .schema()
            .iter()
            .map(|d| (d.name, d.default_value()))
            .collect();
        self.nodes.push(Some(Node {
            class,
            name: name.to_owned(),
            parent,
            children: Vec::new(),
            props,
        }));
        if let Some(Some(pn)) = parent.and_then(|p| self.nodes.get_mut(p.0)) {
            pn.children.push(id);
        }
        id
    }

    fn node(&self, id: InstanceId) -> Result<&Node, CoreError> {
        self.nodes
            .get(id.0)
            .and_then(Option::as_ref)
            .ok_or(CoreError::NoSuchInstance(id))
    }

    fn node_mut(&mut self, id: InstanceId) -> Result<&mut Node, CoreError> {
        self.nodes
            .get_mut(id.0)
            .and_then(Option::as_mut)
            .ok_or(CoreError::NoSuchInstance(id))
    }

    /// The root (`game`).
    pub fn root(&self) -> InstanceId {
        InstanceId(0)
    }

    /// Finds the service instance of the given class.
    ///
    /// # Panics
    /// Panics if `class` is not a service (programmer error).
    pub fn service(&self, class: ClassName) -> InstanceId {
        assert!(class.is_service(), "{} is not a service", class.name());
        self.children(self.root())
            .iter()
            .copied()
            .find(|c| self.class(*c) == Some(class))
            .expect("all services are created in DataModel::new")
    }

    /// Creates a new instance with default properties under `parent`.
    pub fn create(
        &mut self,
        class: ClassName,
        parent: InstanceId,
    ) -> Result<InstanceId, CoreError> {
        self.node(parent)?;
        Ok(self.alloc(class, class.name(), Some(parent)))
    }

    /// Destroys an instance and all its descendants.
    pub fn destroy(&mut self, id: InstanceId) -> Result<(), CoreError> {
        let node = self.node(id)?;
        if node.class.is_service() {
            return Err(CoreError::ProtectedInstance);
        }
        if let Some(parent) = node.parent {
            self.node_mut(parent)?.children.retain(|c| *c != id);
        }
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(n) = self.nodes.get_mut(cur.0).and_then(Option::take) {
                stack.extend(n.children);
            }
        }
        Ok(())
    }

    /// Moves `id` under `new_parent`.
    pub fn reparent(&mut self, id: InstanceId, new_parent: InstanceId) -> Result<(), CoreError> {
        if self.node(id)?.class.is_service() {
            return Err(CoreError::ProtectedInstance);
        }
        self.node(new_parent)?;
        let mut cur = Some(new_parent);
        while let Some(c) = cur {
            if c == id {
                return Err(CoreError::Cycle);
            }
            cur = self.node(c)?.parent;
        }
        if let Some(old) = self.node(id)?.parent {
            self.node_mut(old)?.children.retain(|c| *c != id);
        }
        self.node_mut(new_parent)?.children.push(id);
        self.node_mut(id)?.parent = Some(new_parent);
        Ok(())
    }

    /// Children in order (empty for unknown ids).
    pub fn children(&self, id: InstanceId) -> &[InstanceId] {
        self.node(id).map(|n| n.children.as_slice()).unwrap_or(&[])
    }

    /// Parent of `id`.
    pub fn parent(&self, id: InstanceId) -> Option<InstanceId> {
        self.node(id).ok().and_then(|n| n.parent)
    }

    /// Class of `id`.
    pub fn class(&self, id: InstanceId) -> Option<ClassName> {
        self.node(id).ok().map(|n| n.class)
    }

    /// Name of `id`.
    pub fn name(&self, id: InstanceId) -> Option<&str> {
        self.node(id).ok().map(|n| n.name.as_str())
    }

    /// Renames an instance.
    pub fn set_name(&mut self, id: InstanceId, name: &str) -> Result<(), CoreError> {
        self.node_mut(id)?.name = name.to_owned();
        Ok(())
    }

    /// Reads a property.
    pub fn property(&self, id: InstanceId, name: &str) -> Option<&Value> {
        self.node(id).ok().and_then(|n| n.props.get(name))
    }

    /// Writes a property after checking name and type against the class schema.
    pub fn set_property(
        &mut self,
        id: InstanceId,
        name: &str,
        value: Value,
    ) -> Result<(), CoreError> {
        let node = self.node_mut(id)?;
        let def = node
            .class
            .schema()
            .iter()
            .find(|d| d.name == name)
            .ok_or_else(|| CoreError::NoSuchProperty {
                class: node.class.name(),
                name: name.to_owned(),
            })?;
        if !def.accepts(&value) {
            return Err(CoreError::TypeMismatch(name.to_owned()));
        }
        node.props.insert(def.name, value);
        Ok(())
    }

    /// Number of live instances (including the root).
    pub fn len(&self) -> usize {
        self.nodes.iter().flatten().count()
    }

    /// Always false: the root and services always exist.
    pub fn is_empty(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_exist_in_order() {
        let m = DataModel::new();
        let names: Vec<_> = m
            .children(m.root())
            .iter()
            .filter_map(|c| m.name(*c))
            .collect();
        assert_eq!(names, SERVICES);
    }

    #[test]
    fn default_workspace_content() {
        let m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let names: Vec<_> = m.children(ws).iter().filter_map(|c| m.name(*c)).collect();
        assert_eq!(names, ["Camera", "Terrain", "SpawnLocation", "Baseplate"]);
    }

    #[test]
    fn destroy_removes_descendants_and_protects_services() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let model = m.create(ClassName::Model, ws).unwrap();
        let part = m.create(ClassName::Part, model).unwrap();
        m.destroy(model).unwrap();
        assert_eq!(m.class(part), None);
        assert_eq!(m.destroy(ws), Err(CoreError::ProtectedInstance));
    }

    #[test]
    fn reparent_rejects_cycles() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let a = m.create(ClassName::Model, ws).unwrap();
        let b = m.create(ClassName::Model, a).unwrap();
        assert_eq!(m.reparent(a, b), Err(CoreError::Cycle));
        m.reparent(b, ws).unwrap();
        assert_eq!(m.parent(b), Some(ws));
        assert!(!m.children(a).contains(&b));
    }

    #[test]
    fn properties_are_validated_against_schema() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let part = m.create(ClassName::Part, ws).unwrap();
        assert_eq!(
            m.property(part, "Size"),
            Some(&Value::Vector3([4.0, 1.2, 2.0]))
        );
        m.set_property(part, "Anchored", Value::Bool(true)).unwrap();
        assert_eq!(
            m.set_property(part, "Anchored", Value::Number(1.0)),
            Err(CoreError::TypeMismatch("Anchored".into()))
        );
        assert!(matches!(
            m.set_property(part, "Nope", Value::Bool(true)),
            Err(CoreError::NoSuchProperty { .. })
        ));
        assert_eq!(
            m.set_property(part, "Material", Value::Enum(99)),
            Err(CoreError::TypeMismatch("Material".into()))
        );
    }
}
