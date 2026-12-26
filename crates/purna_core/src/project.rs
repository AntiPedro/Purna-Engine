use super::{ClassName, CoreError, DataModel, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("invalid project structure or unsupported version")]
    Invalid,
    #[error(transparent)]
    Schema(#[from] CoreError),
    #[error(transparent)]
    Read(#[from] ron::error::SpannedError),
    #[error(transparent)]
    Write(#[from] ron::Error),
}

#[derive(Serialize, Deserialize)]
struct Project {
    version: u32,
    objects: Vec<Object>,
}

#[derive(Serialize, Deserialize)]
struct Object {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mesh: Option<Vec<[f32; 3]>>,
    /// Compact RON of the MeshPart's imported materials, images and rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    texture_image: Option<String>,
    parent: usize,
    class: ClassName,
    name: String,
    properties: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    attributes: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
}

impl DataModel {
    /// Index zero is the implicit root. Breadth-first ordering preserves sibling order.
    pub fn to_purna(&self) -> Result<String, ProjectError> {
        let mut objects = Vec::new();
        let mut queue = vec![self.root()];
        let mut parent = 0;
        while parent < queue.len() {
            for &child in self.children(queue[parent]) {
                let node = self.node(child)?;
                objects.push(Object {
                    texture_image: node
                        .texture_image
                        .as_ref()
                        .map(|bytes| super::asset::base64_images::encode(bytes)),
                    mesh: node.mesh.as_deref().cloned(),
                    asset: node.asset.as_deref().map(ron::to_string).transpose()?,
                    parent,
                    class: node.class,
                    name: node.name.clone(),
                    attributes: node.attributes.clone(),
                    tags: node.tags.iter().cloned().collect(),
                    properties: node
                        .props
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.clone()))
                        .collect(),
                });
                queue.push(child);
            }
            parent += 1;
        }
        Ok(ron::ser::to_string_pretty(
            &Project {
                version: 1,
                objects,
            },
            Default::default(),
        )?)
    }

    /// Rebuild through normal mutations. Do not replace the live scene on error.
    pub fn from_purna(text: &str) -> Result<Self, ProjectError> {
        let project: Project = ron::de::from_str(text)?;
        if project.version != 1 {
            return Err(ProjectError::Invalid);
        }
        let mut model = Self::new();
        let root = model.root();
        let services = model.children(root).to_vec();
        for &service in &services {
            for child in model.children(service).to_vec() {
                model.destroy(child)?;
            }
        }
        let mut ids = vec![(root, 0usize)];
        let mut seen = Vec::new();
        for object in project.objects {
            let (parent, depth) = *ids.get(object.parent).ok_or(ProjectError::Invalid)?;
            if depth >= 256 {
                return Err(ProjectError::Invalid);
            }
            let id = if object.class.is_service() {
                if parent != root
                    || object.class == ClassName::DataModel
                    || seen.contains(&object.class)
                {
                    return Err(ProjectError::Invalid);
                }
                seen.push(object.class);
                model.service(object.class)
            } else {
                model.create(object.class, parent)?
            };
            model.set_name(id, &object.name)?;
            if let Some(vertices) = object.mesh {
                model.set_geometry(id, vertices.into())?;
            }
            if let Some(text) = object.asset {
                model.set_asset(id, ron::de::from_str(&text)?)?;
            }
            for (key, value) in object.properties {
                model.set_property(id, &key, value)?;
            }
            if let Some(encoded) = object.texture_image {
                if encoded.len() > 23_000_000 {
                    return Err(ProjectError::Invalid);
                }
                let bytes =
                    super::asset::base64_images::decode(&encoded).ok_or(ProjectError::Invalid)?;
                model.set_texture_image(id, bytes.into())?;
            }
            for (key, value) in object.attributes {
                model.set_attribute(id, &key, Some(value))?;
            }
            for tag in object.tags {
                model.set_tag(id, &tag, true)?;
            }
            ids.push((id, depth + 1));
        }
        if services.iter().filter_map(|&id| model.class(id)).any(|c| {
            !seen.contains(&c)
                && !matches!(
                    c,
                    ClassName::StarterPlayer | ClassName::Teams | ClassName::SoundService
                )
        }) {
            return Err(ProjectError::Invalid);
        }
        if !seen.contains(&ClassName::StarterPlayer) {
            super::starter::install(&mut model);
        }
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_preserves_edits_and_deleted_defaults() {
        let mut model = DataModel::new();
        let ws = model.service(ClassName::Workspace);
        model.destroy(model.children(ws)[0]).unwrap();
        let folder = model.create(ClassName::Folder, ws).unwrap();
        let part = model.create(ClassName::Part, folder).unwrap();
        model.set_name(part, "Köprü").unwrap();
        model
            .set_property(part, "Locked", Value::Bool(true))
            .unwrap();
        model.set_tag(part, "Bridge", true).unwrap();
        model
            .set_attribute(part, "Speed", Some(Value::Number(3.5)))
            .unwrap();
        let text = model.to_purna().unwrap();
        assert_eq!(
            DataModel::from_purna(&text).unwrap().to_purna().unwrap(),
            text
        );
        assert!(DataModel::from_purna(&text.replacen("parent: 0", "parent: 999", 1)).is_err());
        assert!(DataModel::from_purna(&text.replace("Locked", "UnknownProperty")).is_err());
    }
}

#[test]
fn legacy_starter_migration_is_idempotent() {
    let mut project: Project = ron::from_str(&DataModel::new().to_purna().unwrap()).unwrap();
    // Reproduce the original v1 service prefix. No default Workspace objects required.
    project.objects.retain(|o| {
        o.parent == 0
            && !matches!(
                o.class,
                ClassName::StarterPlayer | ClassName::Teams | ClassName::SoundService
            )
    });
    let upgraded = DataModel::from_purna(&ron::to_string(&project).unwrap()).unwrap();
    let starter = upgraded.service(ClassName::StarterPlayer);
    assert_eq!(upgraded.children(starter).len(), 3);
    let template = upgraded.child(starter, "StarterCharacter").unwrap();
    assert_eq!(upgraded.class(template), Some(ClassName::Model));
    assert!(upgraded.child(template, "LeftFoot").is_some());
    let text = upgraded.to_purna().unwrap();
    let mut saved = DataModel::from_purna(&text).unwrap();
    assert_eq!(text, saved.to_purna().unwrap());
    let modules = saved.child(starter, "StarterPlayerScripts").unwrap();
    saved.destroy(modules).unwrap();
    let reopened = DataModel::from_purna(&saved.to_purna().unwrap()).unwrap();
    assert!(reopened.child(starter, "StarterPlayerScripts").is_none());
}
