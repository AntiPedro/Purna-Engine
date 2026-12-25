// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
/// Detached clipboard snapshot independent of live arena slot indices.
pub struct Subtree(
    Vec<(usize, Node)>,
    /// References between rows: (referrer row, property, target row).
    Vec<(usize, &'static str, usize)>,
);
impl DataModel {
    /// Copy an archivable subtree in parent-before-child order.
    pub fn copy_subtree(&self, id: InstanceId) -> Result<Subtree, CoreError> {
        if self.node(id)?.class.is_service()
            || self.property(id, "Archivable") == Some(&Value::Bool(false))
        {
            return Err(CoreError::ProtectedInstance);
        }
        let mut stack = vec![(id, 0)];
        let mut rows = Vec::new();
        let mut order = Vec::new();
        while let Some((current, parent)) = stack.pop() {
            let mut node = self.node(current)?.clone();
            for child in node.children.drain(..).rev() {
                if self.property(child, "Archivable") != Some(&Value::Bool(false)) {
                    stack.push((child, rows.len()));
                }
            }
            node.parent = None;
            order.push(current);
            rows.push((parent, node));
        }
        let mut links = Vec::new();
        for (row, &source) in order.iter().enumerate() {
            for prop in refs::REF_PROPS {
                if let Some(Value::Text(path)) = self.property(source, prop) {
                    let target = self.resolve_path(path);
                    if let Some(to) = target.and_then(|t| order.iter().position(|&o| o == t)) {
                        links.push((row, prop, to));
                    }
                }
            }
        }
        Ok(Subtree(rows, links))
    }
    /// Paste a saved subtree under a schema-compatible parent, assigning fresh IDs.
    pub fn paste_subtree(
        &mut self,
        parent: InstanceId,
        snapshot: &Subtree,
    ) -> Result<InstanceId, CoreError> {
        if self.locked(parent) {
            return Err(CoreError::ProtectedInstance);
        }
        let root = InstanceId(self.nodes.len());
        self.validate_parent(snapshot.0[0].1.class, parent)?;
        for (index, (offset, original)) in snapshot.0.iter().enumerate() {
            let target = if index == 0 {
                parent
            } else {
                InstanceId(root.0 + offset)
            };
            let id = InstanceId(self.nodes.len());
            let mut copy = original.clone();
            copy.parent = Some(target);
            if index == 0 {
                let base = copy
                    .name
                    .trim_end_matches(|c: char| c.is_ascii_digit())
                    .to_string();
                let mut n = 2;
                let names: std::collections::HashSet<_> = self
                    .children(target)
                    .iter()
                    .filter_map(|&i| self.name(i))
                    .collect();
                while names.contains(copy.name.as_str()) {
                    copy.name = format!("{base}{n}");
                    n += 1;
                }
            }
            self.node_mut(target)?.children.push(id);
            self.touch(id, true);
            self.live += 1;
            self.nodes.push(Some(copy));
        }
        for &(row, prop, to) in &snapshot.1 {
            if let Some(path) = self.path_of(InstanceId(root.0 + to)) {
                self.set_property(InstanceId(root.0 + row), prop, Value::Text(path))?;
            }
        }
        Ok(root)
    }
}
#[test]
fn clipboard_survives_source_deletion() -> Result<(), CoreError> {
    let mut m = DataModel::new();
    let ws = m.service(ClassName::Workspace);
    let folder = m.create(ClassName::Folder, ws)?;
    m.create(ClassName::Part, folder)?;
    let snapshot = m.copy_subtree(folder)?;
    m.destroy(folder)?;
    let pasted = m.paste_subtree(ws, &snapshot)?;
    assert!(m.child(pasted, "Part").is_some());
    Ok(())
}
