// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use crate::{ClassName as C, CoreError, DataModel, Value};
#[derive(Clone, Copy, Debug)]
pub enum Template {
    Baseplate,
    Classic,
    Flat,
    Empty,
}
pub const ALL: [(&str, Template); 4] = [
    ("Baseplate", Template::Baseplate),
    ("Classic Baseplate", Template::Classic),
    ("Flat Terrain", Template::Flat),
    ("Empty", Template::Empty),
];
impl Template {
    pub fn instantiate(self) -> Result<DataModel, CoreError> {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let light = m.service(C::Lighting);
        if matches!(self, Self::Baseplate) {
            m.set_property(light, "Brightness", Value::Number(3.))?;
            m.set_property(light, "Ambient", Value::Color3([70. / 255.; 3]))?;
        }
        if matches!(self, Self::Classic) {
            m.set_property(light, "Ambient", Value::Color3([138. / 255.; 3]))?;
        }
        for id in m.children(ws).to_vec() {
            match (self, m.class(id)) {
                (Self::Empty, _)
                | (Self::Flat, Some(C::Part | C::SpawnLocation))
                | (Self::Classic, Some(C::SpawnLocation)) => m.destroy(id)?,
                (Self::Baseplate, Some(C::SpawnLocation)) => {
                    m.set_property(id, "Size", Value::Vector3([12., 1., 12.]))?;
                    m.set_property(id, "Position", Value::Vector3([0., 0.5, 0.]))?;
                }
                (Self::Baseplate, Some(C::Part)) => {
                    m.set_property(id, "Size", Value::Vector3([2048., 16., 2048.]))?;
                    m.set_property(id, "Position", Value::Vector3([0., -8., 0.]))?;
                    m.set_property(id, "Color", Value::Color3([91. / 255.; 3]))?;
                }
                (Self::Classic, Some(C::Part)) => m.set_property(
                    id,
                    "Color",
                    Value::Color3([99., 95., 98.].map(|x| x / 255.)),
                )?,
                _ => (),
            }
        }
        Ok(m)
    }
}
#[test]
fn workspace_counts() {
    for ((_, t), count) in ALL.into_iter().zip([4, 3, 2, 0]) {
        let source = t.instantiate().unwrap();
        let m = DataModel::from_purna(&source.to_purna().unwrap()).unwrap();
        assert_eq!(m.children(m.service(C::Workspace)).len(), count);
    }
}
