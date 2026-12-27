// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Purna Engine core: the Instance tree (Roblox-style DataModel), services and typed properties.
//!
//! This crate is engine-agnostic: it holds the data model only.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;
pub mod anim;
pub mod asset;
pub mod games;
pub mod gui;
pub mod gui_edit;
mod project;
mod refs;
pub mod water;
pub use refs::Refs;
pub mod schema;
mod starter;
pub mod templates;
pub mod terrain;
pub use project::ProjectError;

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
    "StarterPlayer",
    "Teams",
    "SoundService",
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
    #[error("{parent:?} cannot contain {child:?}")]
    InvalidParent { parent: ClassName, child: ClassName },
    /// Reparenting would make an instance its own ancestor.
    #[error("cannot parent an instance to itself or its descendant")]
    Cycle,
    #[error("metadata names must contain 1–100 non-control characters")]
    InvalidKey,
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

mod classes;
pub use classes::{ClassName, PropDef, PropKind, Value, MATERIALS};
mod clipboard;
pub use clipboard::Subtree;

/// Most live instances a running script may bring the model up to, by `Instance.new` or `Clone`.
/// A runaway script must not be able to exhaust memory. Scenes loaded from disk may exceed it;
/// they just cannot grow further from script. The previous limits were 10,000 for `Instance.new` and
/// 5,000 (whole model, not the cloned subtree) for `Clone`.
pub const MAX_SCRIPT_INSTANCES: usize = 20_000;
#[derive(Clone, Debug, PartialEq)]
struct Node {
    mesh: Option<Geometry>,
    /// UVs, materials and images of an imported MeshPart.
    asset: Option<std::sync::Arc<asset::MeshAsset>>,
    texture_image: Option<std::sync::Arc<Vec<u8>>>,
    class: ClassName,
    name: String,
    parent: Option<InstanceId>,
    children: Vec<InstanceId>,
    attributes: BTreeMap<String, Value>,
    tags: BTreeSet<String>,
    props: BTreeMap<&'static str, Value>,
}

/// The tree of all instances (Roblox `game`).
#[derive(Clone, Debug)]
pub struct DataModel {
    pub water: water::SurfaceEvents,
    nodes: Vec<Option<Node>>,
    /// Number of `Some` slots in `nodes`, kept in step with every insert, removal and patch swap
    /// so that `len()` is O(1) instead of a scan of the whole arena.
    live: usize,
    revision: u64,
    tree_revision: u64,
    last_non_append: u64,
    changes: std::collections::VecDeque<(u64, InstanceId)>,
    versions: Vec<u64>,
    // A renderer can reuse material columns only across pure physics writes.
    last_edit: Vec<u64>,
    journal: Option<BTreeMap<usize, Option<Node>>>,
}

impl Default for DataModel {
    fn default() -> Self {
        Self::new()
    }
}

impl DataModel {
    /// Creates a model with all services plus a default Baseplate, SpawnLocation, Camera and Terrain.
    pub fn new() -> Self {
        let mut m = DataModel {
            water: Default::default(),
            nodes: Vec::new(),
            live: 0,
            revision: 0,
            tree_revision: 0,
            last_non_append: 0,
            versions: Vec::new(),
            last_edit: Vec::new(),
            changes: Default::default(),
            journal: None,
        };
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
            ClassName::StarterPlayer,
            ClassName::Teams,
            ClassName::SoundService,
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
        starter::install(&mut m);
        m
    }

    /// Globally unique change token, safe across snapshots and project swaps.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Hierarchy or name change token, independent of motion.
    pub fn tree_revision(&self) -> u64 {
        self.tree_revision
    }
    /// Whether all hierarchy edits after this tree revision appended direct Workspace Parts.
    pub fn only_part_appends_since(&self, tree: u64) -> bool {
        tree != 0 && tree >= self.last_non_append && tree < self.tree_revision
    }
    /// Last mutation of this arena slot (including deletion).
    pub fn version(&self, id: InstanceId) -> Option<u64> {
        self.versions.get(id.0).copied()
    }
    /// Requires a valid change cursor from changed_since.
    pub fn motion_only_since(&self, id: InstanceId, token: u64) -> bool {
        self.version(id)
            .is_some_and(|v| v > token && self.last_edit[id.0] <= token)
    }
    /// Unique slots changed after a consumer token. None requires a full resync
    /// (history overflow or a different snapshot lineage).
    pub fn changed_since(&self, token: u64) -> Option<BTreeSet<InstanceId>> {
        let start = self.changes.binary_search_by_key(&token, |e| e.0).ok()?;
        Some(self.changes.range(start + 1..).map(|e| e.1).collect())
    }
    fn touch(&mut self, id: InstanceId, structure: bool) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CLOCK: AtomicU64 = AtomicU64::new(1);
        if let Some(log) = &mut self.journal {
            log.entry(id.0)
                .or_insert_with(|| self.nodes.get(id.0).cloned().flatten());
        }
        self.revision = CLOCK.fetch_add(1, Ordering::Relaxed);
        if structure {
            self.tree_revision = self.revision;
            self.last_non_append = self.revision;
        }
        if self.versions.len() <= id.0 {
            self.versions.resize(id.0 + 1, 0);
            self.last_edit.resize(id.0 + 1, 0);
        }
        self.versions[id.0] = self.revision;
        self.last_edit[id.0] = self.revision;
        if self.changes.len() == 16384 {
            self.changes.pop_front();
        }
        self.changes.push_back((self.revision, id));
    }
    /// Begin a reversible edit; repeated calls during drag keep the original state.
    pub fn begin_edit(&mut self) {
        self.journal.get_or_insert_with(BTreeMap::new);
    }
    /// Return only slots changed since begin_edit.
    pub fn end_edit(&mut self) -> Patch {
        Patch(
            self.journal
                .take()
                .unwrap_or_default()
                .into_iter()
                .filter(|(i, old)| self.nodes.get(*i).and_then(Option::as_ref) != old.as_ref())
                .collect(),
        )
    }
    fn alloc(&mut self, class: ClassName, name: &str, parent: Option<InstanceId>) -> InstanceId {
        let id = InstanceId(self.nodes.len());
        let props = class
            .properties()
            .map(|d| (d.name, d.default_value()))
            .collect();
        let previous = self.last_non_append;
        self.touch(id, true);
        if let Some(p) = parent {
            self.touch(p, true);
        }
        if class == ClassName::Part
            && parent.and_then(|p| self.class(p)) == Some(ClassName::Workspace)
        {
            self.last_non_append = previous;
        }
        self.live += 1;
        self.nodes.push(Some(Node {
            mesh: None,
            asset: None,
            texture_image: None,
            class,
            name: name.to_owned(),
            parent,
            children: Vec::new(),
            attributes: BTreeMap::new(),
            tags: BTreeSet::new(),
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
        if id.0 < self.nodes.len() {
            self.touch(id, false);
        }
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
        self.validate_parent(class, parent)?;
        // One Terrain per Workspace, as in Roblox.
        if class == ClassName::Terrain
            && self
                .children(parent)
                .iter()
                .any(|&c| self.class(c) == Some(class))
        {
            return Err(CoreError::InvalidParent {
                parent: ClassName::Workspace,
                child: class,
            });
        }
        let id = self.alloc(class, class.name(), Some(parent));
        // Shape indices follow `SHAPES` in classes.rs.
        let shape = match class {
            ClassName::WedgePart => Some(3),
            ClassName::CornerWedgePart => Some(4),
            _ => None,
        };
        if let Some(shape) = shape {
            self.set_property(id, "Shape", Value::Enum(shape))?;
        }
        if class == ClassName::Water {
            self.set_property(id, "Size", Value::Vector3([16., 4., 16.]))?;
            self.set_property(id, "Color", Value::Color3([0.05, 0.35, 0.5]))?;
            self.set_property(id, "Transparency", Value::Number(0.35))?;
            for (key, on) in [
                ("Anchored", true),
                ("CanCollide", false),
                ("CastShadow", false),
            ] {
                self.set_property(id, key, Value::Bool(on))?;
            }
        }
        Ok(id)
    }

    fn validate_parent(&self, child: ClassName, id: InstanceId) -> Result<(), CoreError> {
        let parent = self.node(id)?.class;
        if !parent.accepts_child(child) {
            return Err(CoreError::InvalidParent { parent, child });
        }
        Ok(())
    }

    /// Dotted full name below the root (`Workspace.Door.Hinge`), or `None` for the root itself
    /// and removed instances. Names may contain dots; see [`DataModel::resolve_path`].
    pub fn path_of(&self, id: InstanceId) -> Option<String> {
        let mut names = Vec::new();
        let mut cur = id;
        while cur != self.root() {
            names.push(self.node(cur).ok()?.name.as_str());
            cur = self.node(cur).ok()?.parent?;
        }
        names.reverse();
        (!names.is_empty()).then(|| names.join("."))
    }

    /// Finds the instance a [`DataModel::path_of`] string names. The first match wins when
    /// siblings share a name; dots inside names are matched by backtracking.
    pub fn resolve_path(&self, path: &str) -> Option<InstanceId> {
        fn walk(d: &DataModel, at: InstanceId, rest: &str) -> Option<InstanceId> {
            for &child in d.children(at) {
                let Some(name) = d.name(child) else { continue };
                let Some(tail) = rest.strip_prefix(name) else {
                    continue;
                };
                if tail.is_empty() {
                    return Some(child);
                }
                if let Some(tail) = tail.strip_prefix('.') {
                    if let Some(found) = walk(d, child, tail) {
                        return Some(found);
                    }
                }
            }
            None
        }
        (!path.is_empty())
            .then(|| walk(self, self.root(), path))
            .flatten()
    }

    pub fn child(&self, id: InstanceId, name: &str) -> Option<InstanceId> {
        self.children(id)
            .iter()
            .copied()
            .find(|&i| self.name(i) == Some(name))
    }
    /// Clone a detached subtree, skipping non-archivable descendants.
    pub fn clone_tree(&mut self, id: InstanceId) -> Result<InstanceId, CoreError> {
        let original = self.node(id)?;
        if original.class.is_service()
            || self.property(id, "Archivable") == Some(&Value::Bool(false))
        {
            return Err(CoreError::ProtectedInstance);
        }
        let root = InstanceId(self.nodes.len());
        let mut queue = vec![(id, None)];
        while let Some((source, parent)) = queue.pop() {
            let mut node = self.node(source)?.clone();
            let next = InstanceId(self.nodes.len());
            if let Some(p) = parent {
                self.node_mut(p)?.children.push(next);
            }
            for child in node.children.drain(..).rev() {
                if self.property(child, "Archivable") != Some(&Value::Bool(false)) {
                    queue.push((child, Some(next)));
                }
            }
            node.parent = parent;
            self.touch(next, true);
            self.live += 1;
            self.nodes.push(Some(node));
        }
        Ok(root)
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
            self.touch(cur, true);
            if let Some(n) = self.nodes.get_mut(cur.0).and_then(Option::take) {
                self.live -= 1;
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
        self.validate_parent(self.node(id)?.class, new_parent)?;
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
        self.tree_revision = self.revision;
        self.last_non_append = self.revision;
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
        self.tree_revision = self.revision;
        self.last_non_append = self.revision;
        Ok(())
    }

    pub fn attributes(&self, id: InstanceId) -> Result<&BTreeMap<String, Value>, CoreError> {
        Ok(&self.node(id)?.attributes)
    }
    pub fn tags(&self, id: InstanceId) -> Result<&BTreeSet<String>, CoreError> {
        Ok(&self.node(id)?.tags)
    }

    fn metadata_key(key: &str) -> Result<&str, CoreError> {
        let key = key.trim();
        if key.is_empty() || key.chars().count() > 100 || key.chars().any(char::is_control) {
            return Err(CoreError::InvalidKey);
        }
        Ok(key)
    }
    /// Passing None removes the attribute.
    pub fn set_attribute(
        &mut self,
        id: InstanceId,
        key: &str,
        value: Option<Value>,
    ) -> Result<(), CoreError> {
        let key = Self::metadata_key(key)?;
        let attributes = &mut self.node_mut(id)?.attributes;
        if let Some(value) = value {
            attributes.insert(key.to_owned(), value);
        } else {
            attributes.remove(key);
        }
        Ok(())
    }
    pub fn set_tag(&mut self, id: InstanceId, key: &str, active: bool) -> Result<(), CoreError> {
        let key = Self::metadata_key(key)?;
        let tags = &mut self.node_mut(id)?.tags;
        if active {
            tags.insert(key.to_owned());
        } else {
            tags.remove(key);
        }
        Ok(())
    }
    pub fn tagged(&self, key: &str) -> Vec<InstanceId> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, node)| node.as_ref()?.tags.contains(key).then_some(InstanceId(i)))
            .collect()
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
        if name == "PhysicsHz" && !matches!(value,Value::Number(n) if [60.,120.,240.].contains(&n))
        {
            return Err(CoreError::TypeMismatch(name.to_owned()));
        }
        if self.property(id, name) == Some(&value) {
            return Ok(());
        }
        let node = self.node(id)?;
        let def = node
            .class
            .properties()
            .find(|d| d.name == name)
            .ok_or_else(|| CoreError::NoSuchProperty {
                class: node.class.name(),
                name: name.to_owned(),
            })?;
        if !def.accepts(&value) {
            return Err(CoreError::TypeMismatch(name.to_owned()));
        }
        if matches!(
            node.class,
            ClassName::IntConstrainedValue | ClassName::DoubleConstrainedValue
        ) && matches!(name, "MinValue" | "MaxValue" | "Value")
        {
            let Value::Number(n) = value else {
                return Err(CoreError::TypeMismatch(name.to_owned()));
            };
            let n = if node.class == ClassName::IntConstrainedValue {
                n.round()
            } else {
                n
            };
            let read = |key: &str| match self.property(id, key) {
                Some(Value::Number(v)) => *v,
                _ => unreachable!(),
            };
            let (mut min, mut max, mut actual) =
                (read("MinValue"), read("MaxValue"), read("Value"));
            match name {
                "MinValue" => {
                    min = n;
                    max = max.max(n);
                }
                "MaxValue" => {
                    max = n;
                    min = min.min(n);
                }
                _ => actual = n,
            }
            let props = &mut self.node_mut(id)?.props;
            props.insert("MinValue", Value::Number(min));
            props.insert("MaxValue", Value::Number(max));
            props.insert("Value", Value::Number(actual.clamp(min, max)));
            return Ok(());
        }
        // IntValue stores whole numbers only, whoever writes it (editor, AI, C++).
        let value = match value {
            Value::Number(n) if node.class == ClassName::IntValue && name == "Value" => {
                Value::Number(n.round())
            }
            other => other,
        };
        let node = self.node_mut(id)?;
        if matches!(name, "TextureId" | "ColorMap" | "Texture") {
            node.texture_image = None;
        }
        node.props.insert(def.name, value);
        Ok(())
    }

    pub fn physics_hz(&self) -> u16 {
        match self.property(self.service(ClassName::Workspace), "PhysicsHz") {
            Some(Value::Number(60.)) => 60,
            Some(Value::Number(120.)) => 120,
            _ => 240,
        }
    }

    /// Publish a single physics snapshot, tracking one reversible edit per entity.
    pub fn publish_motion(&mut self, id: InstanceId, state: [[f32; 3]; 4]) {
        const FIELDS: [&str; 4] = [
            "Position",
            "Rotation",
            "AssemblyLinearVelocity",
            "AssemblyAngularVelocity",
        ];
        let Ok(node) = self.node(id) else { return };
        if !node.class.is_base_part() {
            return;
        }
        // During Play there is no undo journal. Update each property in one
        // lookup and publish one revision after the complete row is visible.
        if self.journal.is_none() {
            let Some(node) = self.nodes[id.0].as_mut() else {
                return;
            };
            let mut wrote = false;
            for (key, value) in FIELDS.into_iter().zip(state) {
                if value.iter().all(|v| v.is_finite()) {
                    if let Some(Value::Vector3(old)) = node.props.get_mut(key) {
                        if *old != value {
                            *old = value;
                            wrote = true;
                        }
                    }
                }
            }
            if wrote {
                let edit = self.last_edit[id.0];
                self.touch(id, false);
                self.last_edit[id.0] = edit;
            }
            return;
        }
        let mut changed = 0u8;
        for (i, &key) in FIELDS.iter().enumerate() {
            if state[i].iter().all(|v| v.is_finite())
                && matches!(node.props.get(key),Some(Value::Vector3(old)) if *old!=state[i])
            {
                changed |= 1 << i;
            }
        }
        if changed == 0 {
            return;
        }
        let edit = self.last_edit[id.0];
        if let Ok(node) = self.node_mut(id) {
            for (i, &key) in FIELDS.iter().enumerate() {
                if changed & (1 << i) != 0 {
                    node.props.insert(key, Value::Vector3(state[i]));
                }
            }
            self.last_edit[id.0] = edit;
        }
    }

    /// Number of live instances (including the root). O(1).
    pub fn len(&self) -> usize {
        self.live
    }

    /// Number of instances in the subtree rooted at `id`, including `id` itself; 0 if `id` is gone.
    pub fn subtree_len(&self, id: InstanceId) -> usize {
        let mut count = 0;
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(Some(n)) = self.nodes.get(cur.0) {
                count += 1;
                stack.extend_from_slice(&n.children);
            }
        }
        count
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
    fn paths_round_trip_even_with_dots_in_names() {
        let mut d = DataModel::new();
        let ws = d.service(ClassName::Workspace);
        let model = d.create(ClassName::Model, ws).unwrap();
        d.set_name(model, "Door.Frame").unwrap();
        let part = d.create(ClassName::Part, model).unwrap();
        d.set_name(part, "Hinge").unwrap();
        let path = d.path_of(part).unwrap();
        assert_eq!(path, "Workspace.Door.Frame.Hinge");
        assert_eq!(d.resolve_path(&path), Some(part));
        assert_eq!(d.resolve_path("Workspace.Nope"), None);
        assert_eq!(d.resolve_path(""), None);
        assert_eq!(d.path_of(d.root()), None);
        d.destroy(part).unwrap();
        assert_eq!(d.path_of(part), None);
        assert_eq!(d.resolve_path(&path), None);
    }

    #[test]
    fn weld_prompt_and_click_classes_have_properties() {
        let mut d = DataModel::new();
        let ws = d.service(ClassName::Workspace);
        let part = d.create(ClassName::Part, ws).unwrap();
        let weld = d.create(ClassName::WeldConstraint, part).unwrap();
        d.set_property(weld, "Part0", Value::Text("Workspace.Part".into()))
            .unwrap();
        let prompt = d.create(ClassName::ProximityPrompt, part).unwrap();
        assert_eq!(
            d.property(prompt, "MaxActivationDistance"),
            Some(&Value::Number(10.))
        );
        let click = d.create(ClassName::ClickDetector, part).unwrap();
        assert_eq!(
            d.property(click, "MaxActivationDistance"),
            Some(&Value::Number(32.))
        );
    }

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
    fn tags_are_unique_and_removed_with_descendants() {
        let mut m = DataModel::new();
        let folder = m
            .create(ClassName::Folder, m.service(ClassName::Workspace))
            .unwrap();
        let id = m.create(ClassName::Part, folder).unwrap();
        m.set_tag(id, "Goal", true).unwrap();
        m.set_tag(id, " Goal ", true).unwrap();
        assert_eq!(m.tagged("Goal"), [id]);
        assert_eq!(m.set_tag(id, "  ", true), Err(CoreError::InvalidKey));
        m.destroy(folder).unwrap();
        assert!(m.tagged("Goal").is_empty());
    }

    #[test]
    fn session_copy_is_independent() {
        let model = DataModel::new();
        let mut session = model.clone();
        let gui = session
            .create(ClassName::ScreenGui, session.service(ClassName::StarterGui))
            .unwrap();
        assert_eq!(session.property(gui, "Enabled"), Some(&Value::Bool(true)));
        assert_eq!(model.class(gui), None);
    }

    #[test]
    fn invalid_parents_leave_tree_intact() {
        use ClassName::*;
        let mut m = crate::DataModel::new();
        let ws = m.service(Workspace);
        let script = m.create(Script, ws).unwrap();
        let part = m.create(Part, ws).unwrap();
        let before = m.children(ws).to_vec();
        let count = m.len();
        for &child in ClassName::INSERTABLE {
            assert_eq!(
                m.create(child, script),
                Err(CoreError::InvalidParent {
                    parent: Script,
                    child
                })
            );
        }
        assert!(m.reparent(part, script).is_err());
        assert!(m.create(Workspace, ws).is_err());
        assert!(m.create(Folder, m.root()).is_err());
        assert_eq!(m.children(ws), before);
        assert_eq!(m.parent(part), Some(ws));
        assert_eq!(m.len(), count);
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
            Some(&Value::Vector3([4.0, 1.0, 2.0]))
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

/// A reversible command stores only touched arena slots, including parent links.
pub struct Patch(Vec<(usize, Option<Node>)>);
impl Patch {
    pub fn between(before: DataModel, after: &DataModel) -> Self {
        let n = before.nodes.len().max(after.nodes.len());
        Self(
            before
                .nodes
                .into_iter()
                .chain(std::iter::repeat_with(|| None))
                .take(n)
                .enumerate()
                .filter(|(i, v)| v.as_ref() != after.nodes.get(*i).and_then(Option::as_ref))
                .collect(),
        )
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn apply(&mut self, d: &mut DataModel) {
        for (i, old) in &mut self.0 {
            if *i >= d.nodes.len() {
                d.nodes.resize(*i + 1, None)
            }
            d.touch(InstanceId(*i), true);
            std::mem::swap(old, &mut d.nodes[*i]);
            // `old` now holds the slot's previous content, `d.nodes[*i]` the restored one.
            d.live = d.live + usize::from(d.nodes[*i].is_some()) - usize::from(old.is_some());
        }
    }
}
impl DataModel {
    pub fn locked(&self, id: InstanceId) -> bool {
        self.property(id, "Locked") == Some(&Value::Bool(true))
            || self.parent(id).is_some_and(|p| self.locked(p))
    }
    pub fn protected_tree(&self, id: InstanceId) -> bool {
        self.locked(id) || self.children(id).iter().any(|&i| self.protected_tree(i))
    }
    pub fn place_new(&mut self, id: InstanceId) {
        if !self.class(id).is_some_and(|c| c.is_base_part()) {
            return;
        }
        let Some(Value::Vector3(size)) = self.property(id, "Size").cloned() else {
            return;
        };
        let _ = self.set_property(id, "Position", Value::Vector3([0., size[1] * 0.5, 0.]));
    }
}
#[test]
fn patch_roundtrip() {
    let mut d = DataModel::new();
    let before = d.clone();
    let id = d
        .create(ClassName::Part, d.service(ClassName::Workspace))
        .unwrap();
    d.place_new(id);
    let mut patch = Patch::between(before.clone(), &d);
    patch.apply(&mut d);
    assert_eq!(d.to_purna().unwrap(), before.to_purna().unwrap());
    patch.apply(&mut d);
    assert_eq!(
        d.property(id, "Position"),
        Some(&Value::Vector3([0., 0.5, 0.]))
    );
}

pub type Geometry = std::sync::Arc<Vec<[f32; 3]>>;
impl DataModel {
    pub fn texture_image(&self, id: InstanceId) -> Option<&std::sync::Arc<Vec<u8>>> {
        self.node(id).ok()?.texture_image.as_ref()
    }
    pub fn set_texture_image(
        &mut self,
        id: InstanceId,
        bytes: std::sync::Arc<Vec<u8>>,
    ) -> Result<(), CoreError> {
        let key = match self.class(id) {
            Some(ClassName::SurfaceAppearance) => "ColorMap",
            Some(ClassName::Texture | ClassName::Decal) => "Texture",
            _ => "TextureId",
        };
        if bytes.is_empty()
            || !matches!(self.property(id,key),Some(Value::Text(t)) if !t.is_empty())
        {
            return Err(CoreError::TypeMismatch("Texture image".into()));
        }
        self.node_mut(id)?.texture_image = Some(bytes);
        Ok(())
    }
    pub fn asset(&self, id: InstanceId) -> Option<&std::sync::Arc<asset::MeshAsset>> {
        self.node(id).ok()?.asset.as_ref()
    }
    /// Attaches imported data to a MeshPart that already has matching geometry.
    pub fn set_asset(&mut self, id: InstanceId, v: asset::MeshAsset) -> Result<(), CoreError> {
        let vertices = self.geometry(id).map_or(0, |g| g.len());
        if vertices == 0 || !v.validate(vertices) {
            return Err(CoreError::TypeMismatch("MeshPart asset".into()));
        }
        self.node_mut(id)?.asset = Some(std::sync::Arc::new(v));
        Ok(())
    }
    pub fn geometry(&self, id: InstanceId) -> Option<&Geometry> {
        self.node(id).ok()?.mesh.as_ref()
    }
    pub fn set_geometry(&mut self, id: InstanceId, v: Geometry) -> Result<(), CoreError> {
        if self.class(id) != Some(ClassName::MeshPart)
            || v.len() > u32::MAX as usize
            || v.is_empty()
            || !v.len().is_multiple_of(3)
            || !v.iter().flatten().all(|x| x.is_finite())
        {
            return Err(CoreError::TypeMismatch("MeshPart vertices".into()));
        }
        let node = self.node_mut(id)?;
        node.mesh = Some(v);
        // Texture coordinates and ranges belong to the old triangles.
        node.asset = None;
        Ok(())
    }
}
#[test]
fn mesh_roundtrip() {
    let mut d = DataModel::new();
    let id = d
        .create(ClassName::MeshPart, d.service(ClassName::Workspace))
        .unwrap();
    d.set_geometry(id, vec![[0.; 3]; 3].into()).unwrap();
    let s = d.to_purna().unwrap();
    assert_eq!(DataModel::from_purna(&s).unwrap().to_purna().unwrap(), s);
}

#[test]
fn live_count_matches_arena_scan() -> Result<(), CoreError> {
    fn scan(d: &DataModel) -> usize {
        d.nodes.iter().flatten().count()
    }
    let mut d = DataModel::new();
    assert_eq!(d.len(), scan(&d));
    let ws = d.service(ClassName::Workspace);
    let folder = d.create(ClassName::Folder, ws)?;
    for _ in 0..5 {
        d.create(ClassName::Part, folder)?;
    }
    assert_eq!(d.len(), scan(&d));
    assert_eq!(d.subtree_len(folder), 6);
    let copy = d.clone_tree(folder)?;
    assert_eq!(d.subtree_len(copy), 6);
    assert_eq!(d.len(), scan(&d));
    let snapshot = d.copy_subtree(folder)?;
    d.paste_subtree(ws, &snapshot)?;
    assert_eq!(d.len(), scan(&d));
    d.begin_edit();
    d.destroy(folder)?;
    let mut patch = d.end_edit();
    assert_eq!(d.subtree_len(folder), 0);
    assert_eq!(d.len(), scan(&d));
    patch.apply(&mut d);
    assert_eq!(d.len(), scan(&d));
    assert_eq!(d.subtree_len(folder), 6);
    patch.apply(&mut d);
    assert_eq!(d.len(), scan(&d));
    let reloaded = DataModel::from_purna(&d.to_purna().unwrap()).unwrap();
    assert_eq!(reloaded.len(), scan(&reloaded));
    // `clone_tree` yields a detached copy, which is not reachable from the root and is not saved.
    assert_eq!(reloaded.len(), d.len() - d.subtree_len(copy));
    Ok(())
}

#[test]
fn journal_is_sparse_and_reversible() -> Result<(), CoreError> {
    let mut m = DataModel::new();
    let ws = m.service(ClassName::Workspace);
    m.begin_edit();
    let id = m.create(ClassName::Part, ws)?;
    let tree = m.tree_revision();
    m.set_name(id, "sample")?;
    assert_ne!(tree, m.tree_revision());
    let mut patch = m.end_edit();
    assert_eq!(patch.0.len(), 2);
    patch.apply(&mut m);
    assert_eq!(m.child(ws, "sample"), None);
    patch.apply(&mut m);
    assert_eq!(m.child(ws, "sample"), Some(id));
    let rev = m.revision();
    m.begin_edit();
    m.set_property(id, "Position", Value::Vector3([3.; 3]))?;
    assert_ne!(m.revision(), rev);
    assert_eq!(m.end_edit().0.len(), 1);
    Ok(())
}

#[test]
fn revision_overflow_and_coalescing() -> Result<(), CoreError> {
    let mut m = DataModel::new();
    let id = m.create(ClassName::Part, m.service(ClassName::Workspace))?;
    let initial = m.revision();
    for i in 1..=16385 {
        m.set_property(id, "Position", Value::Vector3([i as f32, 0., 0.]))?;
    }
    assert!(m.changed_since(initial).is_none());
    let recent = m.revision();
    for x in [1., 2.] {
        m.set_property(id, "Position", Value::Vector3([x, 0., 0.]))?;
    }
    assert_eq!(m.changed_since(recent), Some(BTreeSet::from([id])));
    Ok(())
}

#[test]
fn gameplay_batch_survives_reopen_and_clone() {
    use ClassName as C;
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let model = d.create(C::Model, ws).unwrap();
    let part = d.create(C::Part, model).unwrap();
    for c in [
        C::BodyVelocity,
        C::BodyAngularVelocity,
        C::BodyForce,
        C::BodyPosition,
        C::BodyThrust,
        C::BodyGyro,
    ] {
        let id = d.create(c, part).unwrap();
        d.set_property(id, "Enabled", Value::Bool(false)).unwrap();
    }
    for c in [C::Highlight, C::ForceField, C::BodyColors] {
        d.create(c, model).unwrap();
    }
    let copy = d.clone_tree(model).unwrap();
    d.set_name(copy, "Copy").unwrap();
    d.reparent(copy, ws).unwrap();
    let blast = d.create(C::Explosion, ws).unwrap();
    d.set_property(blast, "BlastRadius", Value::Number(3.))
        .unwrap();
    let saved = d.to_purna().unwrap();
    let loaded = DataModel::from_purna(&saved).unwrap();
    assert_eq!(loaded.to_purna().unwrap(), saved);
    let ws = loaded.service(C::Workspace);
    let copy = loaded.child(ws, "Copy").unwrap();
    let part = loaded.child(copy, "Part").unwrap();
    assert_eq!(loaded.children(part).len(), 6);
    for &mover in loaded.children(part) {
        assert_eq!(loaded.property(mover, "Enabled"), Some(&Value::Bool(false)));
    }
}

#[test]
fn part_texture_is_embedded_cloned_and_released_when_reassigned() {
    let mut m = DataModel::new();
    let id = m
        .create(ClassName::Part, m.service(ClassName::Workspace))
        .unwrap();
    m.set_name(id, "Mural").unwrap();
    m.set_property(id, "TextureId", Value::Text("wall.png".into()))
        .unwrap();
    m.set_texture_image(id, vec![12, 34, 56].into()).unwrap();
    let clone = m.clone_tree(id).unwrap();
    assert_eq!(m.texture_image(clone), m.texture_image(id));
    let mut loaded = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    let part = loaded
        .child(loaded.service(ClassName::Workspace), "Mural")
        .unwrap();
    assert_eq!(loaded.texture_image(part).unwrap().as_slice(), [12, 34, 56]);
    loaded.begin_edit();
    loaded
        .set_property(part, "TextureId", Value::Text("other.png".into()))
        .unwrap();
    assert!(loaded.texture_image(part).is_none());
    loaded.end_edit().apply(&mut loaded);
    assert!(loaded.texture_image(part).is_some());
}

#[test]
fn mesh_above_old_corner_limit_reopens() {
    let mut m = DataModel::new();
    let id = m
        .create(ClassName::MeshPart, m.service(ClassName::Workspace))
        .unwrap();
    m.set_geometry(id, vec![[0.; 3]; 300_003].into()).unwrap();
    let saved = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    let mesh = saved
        .child(saved.service(ClassName::Workspace), "MeshPart")
        .unwrap();
    assert_eq!(saved.geometry(mesh).unwrap().len(), 300_003);
}

#[test]
fn motion_publication_is_reversible_and_skips_invalid_vectors() {
    let mut m = DataModel::new();
    let id = m
        .create(ClassName::Part, m.service(ClassName::Workspace))
        .unwrap();
    let old = m.property(id, "Position").cloned();
    let rotation = m.property(id, "Rotation").cloned();
    let tree = m.tree_revision();
    let state = [[4., 5., 6.], [f32::NAN; 3], [1.; 3], [0.; 3]];
    m.begin_edit();
    m.publish_motion(id, state);
    assert_eq!(m.property(id, "Position"), Some(&Value::Vector3(state[0])));
    assert_eq!(m.property(id, "Rotation"), rotation.as_ref());
    let revision = m.revision();
    m.publish_motion(id, state);
    assert_eq!(m.revision(), revision);
    assert_eq!(m.tree_revision(), tree);
    m.end_edit().apply(&mut m);
    assert_eq!(m.property(id, "Position"), old.as_ref());
}

#[test]
fn play_motion_has_same_values_and_change_tracking_as_edit() {
    let mut play = DataModel::new();
    let id = play
        .create(ClassName::Part, play.service(ClassName::Workspace))
        .unwrap();
    let mut edit = play.clone();
    edit.begin_edit();
    for m in [&mut play, &mut edit] {
        let start = m.revision();
        let state = [[0.5; 3], [f32::INFINITY; 3], [1.; 3], [2.; 3]];
        m.publish_motion(id, state);
        let revision = m.revision();
        assert!(m.motion_only_since(id, start));
        m.publish_motion(id, state);
        assert_eq!(revision, m.revision());
        assert_eq!(m.changed_since(start), Some(BTreeSet::from([id])));
    }
    for field in [
        "Position",
        "Rotation",
        "AssemblyLinearVelocity",
        "AssemblyAngularVelocity",
    ] {
        assert_eq!(play.property(id, field), edit.property(id, field));
    }
}
