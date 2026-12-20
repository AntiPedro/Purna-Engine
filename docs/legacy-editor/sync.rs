//! Bridge Workspace geometry and Bevy without duplicating scene ownership.
use crate::state::{Scene, UiState};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo};
use purna_core::{ClassName, DataModel, InstanceId, Value};
use std::collections::BTreeMap;

#[derive(Component)]
struct LinkedPart {
    geometry: Option<purna_core::Geometry>,
    id: InstanceId,
    last: Transform,
    appearance: Appearance,
    name: String,
}

#[derive(Clone, Copy, PartialEq)]
struct Appearance {
    color: [f32; 3],
    alpha: f32,
    material: usize,
    shape: usize,
    visible: bool,
}

impl Appearance {
    fn read(model: &DataModel, id: InstanceId) -> Self {
        let value = |name| model.property(id, name);
        Self {
            color: match value("Color") {
                Some(Value::Color3(c)) => *c,
                _ => [0.8; 3],
            },
            alpha: match value("Transparency") {
                Some(Value::Number(t)) => 1.0 - (*t as f32).clamp(0., 1.),
                _ => 1.,
            },
            material: match value("Material") {
                Some(Value::Enum(i)) => *i,
                _ => 0,
            },
            shape: match value("Shape") {
                Some(Value::Enum(i)) => *i,
                _ => 0,
            },
            visible: value("Visible") != Some(&Value::Bool(false)),
        }
    }
    fn render(self, shapes: &Shapes, materials: &mut Assets<StandardMaterial>) -> impl Bundle {
        let [r, g, b] = self.color;
        let mesh = match self.shape {
            1 => &shapes.sphere,
            2 => &shapes.cylinder,
            3 => &shapes.wedge,
            4 => &shapes.corner,
            _ => &shapes.block,
        };
        let material = StandardMaterial {
            base_color: Color::srgba(r, g, b, self.alpha),
            metallic: if self.material == 2 { 0.9 } else { 0.0 },
            perceptual_roughness: match self.material {
                2 => 0.3,
                5 => 0.12,
                _ => 0.75,
            },
            unlit: self.material == 6,
            alpha_mode: if self.alpha < 1. {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            ..default()
        };
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(material)),
            if self.visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        )
    }
}

#[derive(Resource)]
struct Shapes {
    block: Handle<Mesh>,
    wedge: Handle<Mesh>,
    corner: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    gpu: Option<Res<RenderAdapterInfo>>,
    mut state: ResMut<UiState>,
) {
    commands.insert_resource(Shapes {
        wedge: meshes.add(purna_render::wedge(false)),
        corner: meshes.add(purna_render::wedge(true)),
        block: meshes.add(Cuboid::new(1., 1., 1.)),
        sphere: meshes.add(Sphere::new(0.5)),
        cylinder: meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(32)),
    });
    state.gpu = gpu
        .map(|info| info.name.clone())
        .unwrap_or_else(|| "Unavailable".into());
}

pub struct SceneBridge;
impl Plugin for SceneBridge {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (sync, sun));
    }
}

pub fn transform(model: &DataModel, id: InstanceId) -> Transform {
    let vector = |key| match model.property(id, key) {
        Some(Value::Vector3(v)) => *v,
        _ => [0.; 3],
    };
    let [x, y, z] = vector("Rotation").map(f32::to_radians);
    Transform {
        translation: Vec3::from_array(vector("Position")),
        rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
        scale: Vec3::from_array(vector("Size")).max(Vec3::splat(0.001)),
    }
}

/// Scene edits win conflicts. Only propagate actual ECS changes to avoid Euler drift.
fn reconcile(model: &mut DataModel, id: InstanceId, last: Transform, current: &mut Transform) {
    let desired = transform(model, id);
    if desired != last || model.property(id, "Locked") == Some(&Value::Bool(true)) {
        if *current != desired {
            *current = desired;
        }
    } else if *current != last {
        let (x, y, z) = current.rotation.to_euler(EulerRot::XYZ);
        let mut write = |key, vec| {
            let _ = model.set_property(id, key, Value::Vector3(vec));
        };
        if current.translation != last.translation {
            write("Position", current.translation.to_array());
        }
        if current.scale != last.scale {
            write("Size", current.scale.max(Vec3::splat(0.001)).to_array());
        }
        if current.rotation != last.rotation {
            write("Rotation", [x, y, z].map(f32::to_degrees));
        }
        *current = transform(model, id);
    }
}

type LinkRow = (
    Entity,
    &'static mut LinkedPart,
    &'static mut Transform,
    &'static Name,
    &'static MeshMaterial3d<StandardMaterial>,
    &'static Mesh3d,
);
fn sync(
    mut commands: Commands,
    mut scene: ResMut<Scene>,
    mut state: ResMut<UiState>,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut links: Query<LinkRow>,
) {
    let model = &mut scene.0;
    let mut pending = BTreeMap::new();
    let mut stack = vec![model.service(ClassName::Workspace)];
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(model.children(id));
        if matches!(
            model.class(id),
            Some(ClassName::Part | ClassName::MeshPart | ClassName::SpawnLocation)
        ) {
            pending.insert(id, Appearance::read(model, id));
        }
    }
    state.parts = pending.len();
    state.triangles = 0;
    for (entity, mut link, mut current, ecs_name, mat, mesh) in &mut links {
        let id = link.id;
        let Some(mut appearance) = pending.remove(&id) else {
            commands.entity(entity).despawn();
            continue;
        };
        let locked = model.locked(id);
        if appearance.visible {
            if let Some(mesh) = meshes.get(&mesh.0) {
                state.triangles += mesh
                    .indices()
                    .map(|i| i.len())
                    .unwrap_or_else(|| mesh.count_vertices())
                    / 3;
            }
        }
        if ecs_name.as_str() != link.name && !locked && model.name(id) == Some(link.name.as_str()) {
            let _ = model.set_name(id, ecs_name.as_str());
            link.name = ecs_name.as_str().to_owned();
        }
        if appearance == link.appearance
            && matches!(model.class(id), Some(ClassName::Part | ClassName::MeshPart))
        {
            if let Some(m) = materials.get(&mat.0) {
                let c = m.base_color.to_srgba();
                let rgb = [c.red, c.green, c.blue];
                let material = if m.unlit {
                    6
                } else if m.metallic > 0.5 {
                    2
                } else if m.perceptual_roughness < 0.2 {
                    5
                } else if matches!(appearance.material, 2 | 5 | 6) {
                    0
                } else {
                    appearance.material
                };
                if rgb != appearance.color
                    || c.alpha != appearance.alpha
                    || material != appearance.material
                {
                    if !locked {
                        let _ = model.set_property(id, "Color", Value::Color3(rgb));
                        let _ = model.set_property(
                            id,
                            "Transparency",
                            Value::Number((1. - c.alpha) as f64),
                        );
                        let _ = model.set_property(id, "Material", Value::Enum(material));
                        appearance = Appearance::read(model, id);
                    } else {
                        link.appearance.alpha = -1.;
                    }
                }
            }
        }
        let name = model.name(id).unwrap_or_default();
        if link.name != name || ecs_name.as_str() != name {
            link.name = name.to_owned();
            commands.entity(entity).insert(Name::new(link.name.clone()));
        }
        let changed = link.geometry.as_ref() != model.geometry(id);
        if changed || appearance != link.appearance {
            commands
                .entity(entity)
                .insert(appearance.render(&shapes, &mut materials));
            link.appearance = appearance;
            link.geometry = model.geometry(id).cloned();
            if let Some(g) = &link.geometry {
                commands.entity(entity).insert(custom(&mut meshes, g));
            }
        }
        if *current != link.last || transform(model, id) != link.last {
            reconcile(model, id, link.last, &mut current);
            link.last = *current;
        }
    }
    for (id, appearance) in pending {
        let name = model.name(id).unwrap_or_default().to_owned();
        let last = transform(model, id);
        let mut entity = commands.spawn((
            Name::new(name.clone()),
            last,
            appearance.render(&shapes, &mut materials),
            LinkedPart {
                geometry: model.geometry(id).cloned(),
                id,
                last,
                appearance,
                name,
            },
        ));
        if let Some(g) = model.geometry(id) {
            entity.insert(custom(&mut meshes, g));
        }
    }
}
fn custom(meshes: &mut Assets<Mesh>, g: &purna_core::Geometry) -> Mesh3d {
    Mesh3d(
        meshes.add(
            Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.as_ref().clone())
                .with_computed_flat_normals(),
        ),
    )
}
#[test]
fn model_wins_conflicts_and_locks_block_entity_edits() {
    let mut model = DataModel::new();
    let id = model
        .create(ClassName::Part, model.service(ClassName::Workspace))
        .unwrap();
    let last = transform(&model, id);
    let mut current = last;
    current.translation.x = 7.;
    reconcile(&mut model, id, last, &mut current);
    assert_eq!(
        model.property(id, "Position"),
        Some(&Value::Vector3([7., 0.6, 0.]))
    );
    let last = current;
    model
        .set_property(id, "Position", Value::Vector3([3.; 3]))
        .unwrap();
    current.translation.x = 8.;
    reconcile(&mut model, id, last, &mut current);
    assert_eq!(current.translation, Vec3::splat(3.));
    model.set_property(id, "Locked", Value::Bool(true)).unwrap();
    let last = current;
    current.translation.y = 12.;
    reconcile(&mut model, id, last, &mut current);
    assert_eq!(current, last);
}

#[test]
fn headless_workspace_entity_lifecycle() {
    let mut app = App::new();
    app.init_resource::<Scene>()
        .init_resource::<UiState>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(SceneBridge);
    app.update();
    let mut query = app.world_mut().query::<(Entity, &LinkedPart, &Transform)>();
    assert_eq!(
        query
            .iter(app.world())
            .filter(|(_, p, _)| p.name == "Baseplate")
            .count(),
        1
    );
    let initial = query.iter(app.world()).count();
    let id = {
        let model = &mut app.world_mut().resource_mut::<Scene>().into_inner().0;
        model
            .create(ClassName::Part, model.service(ClassName::Workspace))
            .unwrap()
    };
    app.update();
    assert_eq!(query.iter(app.world()).count(), initial + 1);
    let (entity, _, _) = query
        .iter(app.world())
        .find(|(_, p, _)| p.id == id)
        .unwrap();
    app.world_mut()
        .get_mut::<Transform>(entity)
        .unwrap()
        .translation
        .y = 8.;
    app.update();
    assert_eq!(
        app.world().resource::<Scene>().0.property(id, "Position"),
        Some(&Value::Vector3([0., 8., 0.]))
    );
    app.world_mut()
        .resource_mut::<Scene>()
        .0
        .set_property(id, "Position", Value::Vector3([2., 4., 6.]))
        .unwrap();
    app.update();
    let (_, _, current) = query
        .iter(app.world())
        .find(|(_, p, _)| p.id == id)
        .unwrap();
    assert_eq!(current.translation, Vec3::new(2., 4., 6.));
    app.world_mut()
        .resource_mut::<Scene>()
        .0
        .destroy(id)
        .unwrap();
    app.update();
    assert_eq!(query.iter(app.world()).count(), initial);
}

fn sun(scene: Res<Scene>, mut lights: Query<(&mut DirectionalLight, &mut Transform)>) {
    let d = &scene.0;
    let id = d.service(ClassName::Lighting);
    let Some(Value::Number(clock)) = d.property(id, "ClockTime") else {
        return;
    };
    let Some(Value::Number(bright)) = d.property(id, "Brightness") else {
        return;
    };
    let angle = (*clock as f32 - 6.) * std::f32::consts::PI / 12.;
    let height = angle.sin().max(0.);
    for (mut light, mut pose) in &mut lights {
        let value = (*bright as f32).clamp(0., 20.) * 5500. * height;
        let target =
            Transform::from_xyz(-angle.cos(), height, 0.35).looking_at(Vec3::ZERO, Vec3::Y);
        if light.illuminance != value {
            light.illuminance = value;
        }
        if pose.rotation != target.rotation {
            *pose = target;
        }
    }
}
