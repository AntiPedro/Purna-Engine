//! Path references (`Part0`, `Attachment1`, `Adornee` …) that must keep pointing at the
//! same instance while the editor renames, moves or copies parts of the tree.
use super::{DataModel, InstanceId, Value};

/// Properties that hold the dotted full name of another instance.
pub(crate) const REF_PROPS: [&str; 5] = ["Part0", "Part1", "Attachment0", "Attachment1", "Adornee"];

/// Resolved references, captured before an edit changes instance paths.
pub struct Refs(Vec<(InstanceId, &'static str, InstanceId)>);

impl DataModel {
    fn subtree_ids(&self, id: InstanceId) -> Vec<InstanceId> {
        let mut out = vec![id];
        let mut next = 0;
        while next < out.len() {
            out.extend_from_slice(self.children(out[next]));
            next += 1;
        }
        out
    }
    fn inside(&self, mut id: InstanceId, ancestor: InstanceId) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            match self.parent(id) {
                Some(p) => id = p,
                None => return false,
            }
        }
    }
    /// Every reference, anywhere in the tree, whose target is `target` or below it.
    pub fn refs_into(&self, target: InstanceId) -> Refs {
        let mut found = Vec::new();
        for id in self.subtree_ids(self.root()) {
            for prop in REF_PROPS {
                if let Some(Value::Text(path)) = self.property(id, prop) {
                    if let Some(to) = self.resolve_path(path) {
                        if self.inside(to, target) {
                            found.push((id, prop, to));
                        }
                    }
                }
            }
        }
        Refs(found)
    }
    /// Rewrites captured references with the current path of their targets.
    pub fn restore_refs(&mut self, refs: &Refs) {
        for &(id, prop, target) in &refs.0 {
            if let Some(path) = self.path_of(target) {
                // The referrer may have been destroyed by the same edit.
                let _ = self.set_property(id, prop, Value::Text(path));
            }
        }
    }
    /// After `copy` was cloned from `original`, points references that stayed inside the
    /// original at the matching instances of the copy.
    pub fn relink_copy(&mut self, original: InstanceId, copy: InstanceId) {
        for id in self.subtree_ids(copy) {
            for prop in REF_PROPS {
                let Some(Value::Text(path)) = self.property(id, prop) else {
                    continue;
                };
                let Some(mut at) = self.resolve_path(path) else {
                    continue;
                };
                if !self.inside(at, original) {
                    continue;
                }
                let mut names = Vec::new();
                while at != original {
                    names.push(self.name(at).unwrap_or_default().to_owned());
                    let Some(parent) = self.parent(at) else { break };
                    at = parent;
                }
                let twin = names
                    .iter()
                    .rev()
                    .try_fold(copy, |node, name| self.child(node, name));
                if let Some(new) = twin.and_then(|t| self.path_of(t)) {
                    let _ = self.set_property(id, prop, Value::Text(new));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClassName as C;

    fn welded() -> (DataModel, InstanceId, InstanceId) {
        let mut d = DataModel::new();
        let ws = d.service(C::Workspace);
        let car = d.create(C::Model, ws).unwrap();
        d.set_name(car, "Car").unwrap();
        for name in ["A", "B"] {
            let part = d.create(C::Part, car).unwrap();
            d.set_name(part, name).unwrap();
        }
        let weld = d.create(C::WeldConstraint, car).unwrap();
        for (prop, path) in [("Part0", "Workspace.Car.A"), ("Part1", "Workspace.Car.B")] {
            d.set_property(weld, prop, Value::Text(path.into()))
                .unwrap();
        }
        (d, car, weld)
    }
    fn text(d: &DataModel, id: InstanceId, prop: &str) -> String {
        match d.property(id, prop) {
            Some(Value::Text(s)) => s.clone(),
            _ => String::new(),
        }
    }

    #[test]
    fn rename_keeps_welds_attached() {
        let (mut d, car, weld) = welded();
        let refs = d.refs_into(car);
        d.set_name(car, "Truck").unwrap();
        d.restore_refs(&refs);
        assert_eq!(text(&d, weld, "Part0"), "Workspace.Truck.A");
        assert_eq!(text(&d, weld, "Part1"), "Workspace.Truck.B");
    }

    #[test]
    fn duplicated_model_welds_its_own_parts() {
        let (mut d, car, weld) = welded();
        let ws = d.service(C::Workspace);
        let copy = d.clone_tree(car).unwrap();
        d.set_name(copy, "Car2").unwrap();
        d.reparent(copy, ws).unwrap();
        d.relink_copy(car, copy);
        let new_weld = d.child(copy, "WeldConstraint").unwrap();
        assert_eq!(text(&d, new_weld, "Part0"), "Workspace.Car2.A");
        assert_eq!(text(&d, weld, "Part0"), "Workspace.Car.A");
    }

    #[test]
    fn pasted_model_welds_its_own_parts_even_after_cut() {
        let (mut d, car, _) = welded();
        let ws = d.service(C::Workspace);
        let clip = d.copy_subtree(car).unwrap();
        d.destroy(car).unwrap();
        d.create(C::Folder, ws)
            .and_then(|f| d.set_name(f, "Car"))
            .unwrap();
        let pasted = d.paste_subtree(ws, &clip).unwrap();
        let weld = d.child(pasted, "WeldConstraint").unwrap();
        let part = d.resolve_path(&text(&d, weld, "Part0")).unwrap();
        assert_eq!(d.parent(part), Some(pasted));
    }
}
