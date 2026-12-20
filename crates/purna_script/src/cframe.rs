use super::*;
use glam::{EulerRot, Quat, Vec3};
use mlua::{AnyUserData, UserDataFields};

#[derive(Clone, Copy)]
pub(super) struct Frame(pub Vec3, pub Quat);
fn vec(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}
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
    pub fn write(self, d: &mut DataModel, id: InstanceId) -> Result<()> {
        if Self::read(d, id).is_none() || !self.0.is_finite() || !self.1.is_finite() {
            return Err(Error::runtime("invalid CFrame or target"));
        }
        let (x, y, z) = self.1.to_euler(EulerRot::XYZ);
        d.set_property(
            id,
            "Rotation",
            Value::Vector3([x, y, z].map(f32::to_degrees)),
        )
        .map_err(Error::external)?;
        d.set_property(id, "Position", Value::Vector3(self.0.to_array()))
            .map_err(Error::external)
    }
}
impl UserData for Frame {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("Position", |_, s| Ok(vec(s.0)));
        f.add_field_method_get("LookVector", |_, s| Ok(vec(s.1 * Vec3::NEG_Z)));
        f.add_field_method_get("UpVector", |_, s| Ok(vec(s.1 * Vec3::Y)));
        f.add_field_method_get("RightVector", |_, s| Ok(vec(s.1 * Vec3::X)));
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Inverse", |_, s, ()| {
            let q = s.1.conjugate();
            Ok(Frame(q * (-s.0), q))
        });
        m.add_method("Lerp", |_, s, (to, t): (AnyUserData, f32)| {
            let b = to.borrow::<Frame>()?;
            Ok(Frame(s.0.lerp(b.0, t), s.1.slerp(b.1, t)))
        });
        m.add_meta_method(MetaMethod::Mul, |l, s, r: L| match r {
            L::Vector(v) => Ok(L::Vector(vec(s.0 + s.1 * Vec3::from_array(xyz(v))))),
            L::UserData(b) => {
                let t = b.borrow::<Frame>()?;
                Ok(L::UserData(l.create_userdata(Frame(
                    s.0 + s.1 * t.0,
                    (s.1 * t.1).normalize(),
                ))?))
            }
            _ => Err(Error::runtime("expected CFrame or Vector3")),
        });
    }
}
pub(super) fn install(lua: &Lua) -> Result<()> {
    let api = lua.create_table()?;
    api.set(
        "new",
        lua.create_function(|_, args: MultiValue| {
            let number = |i: usize| match args.get(i) {
                Some(L::Integer(n)) => Ok(*n as f32),
                Some(L::Number(n)) => Ok(*n as f32),
                _ => Err(Error::runtime("expected coordinate")),
            };
            let p = match (args.len(), args.front()) {
                (0, _) => Vec3::ZERO,
                (1, Some(L::Vector(v))) => Vec3::from_array(xyz(*v)),
                (3, _) => Vec3::new(number(0)?, number(1)?, number(2)?),
                _ => return Err(Error::runtime("expected x,y,z or Vector3")),
            };
            Ok(Frame(p, Quat::IDENTITY))
        })?,
    )?;
    api.set(
        "Angles",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| {
            Ok(Frame(Vec3::ZERO, Quat::from_euler(EulerRot::XYZ, x, y, z)))
        })?,
    )?;
    lua.globals().set("CFrame", api)
}

#[test]
fn transforms_round_trip() {
    let mut d = DataModel::new();
    let mut vm = Runtime::new().unwrap();
    assert_eq!(
        vm.run(
            &mut d,
            None,
            r#"
        local p=Instance.new('Part',workspace)
        p.CFrame=CFrame.new(1,2,3)*CFrame.Angles(0,math.pi/2,0)
        local cf=p.CFrame
        assert(p.Position==Vector3.new(1,2,3))
        assert(vector.magnitude(cf.LookVector+Vector3.xAxis)<0.001)
        assert(vector.magnitude(cf:Inverse()*(cf*Vector3.one)-Vector3.one)<0.001)
    "#
        ),
        vec![]
    );
}
