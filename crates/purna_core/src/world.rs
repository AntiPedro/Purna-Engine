//! ECS-native Instance model: every Instance is a Bevy entity.
//!
//! Why: change detection means systems only touch instances that changed, hierarchy comes from
//! `ChildOf`/`Children`, and the Properties panel reads components through reflection.

use crate::engine::app::{App, Plugin, Startup};
use crate::engine::ecs::{hierarchy::ChildOf, name::Name, prelude::*};
use crate::engine::math::Vec3;
use crate::engine::reflect::Reflect;
use crate::engine::transform::components::Transform;

/// Marks an entity as a Purna Instance (what Explorer lists).
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component)]
pub struct Instance;

/// Marks a service (cannot be destroyed or moved).
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component)]
pub struct Service;

/// The class of an Instance.
#[derive(Component, Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[reflect(Component)]
pub enum Class {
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
    Script,
}

impl Class {
    /// Services created under the (implicit) game root, in Explorer order.
    pub const SERVICES: [Class; 9] = [
        Class::Workspace,
        Class::Players,
        Class::Lighting,
        Class::ReplicatedFirst,
        Class::ReplicatedStorage,
        Class::ServerScriptService,
        Class::ServerStorage,
        Class::StarterGui,
        Class::StarterPack,
    ];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            Class::Workspace => "Workspace",
            Class::Players => "Players",
            Class::Lighting => "Lighting",
            Class::ReplicatedFirst => "ReplicatedFirst",
            Class::ReplicatedStorage => "ReplicatedStorage",
            Class::ServerScriptService => "ServerScriptService",
            Class::ServerStorage => "ServerStorage",
            Class::StarterGui => "StarterGui",
            Class::StarterPack => "StarterPack",
            Class::Folder => "Folder",
            Class::Model => "Model",
            Class::Part => "Part",
            Class::Script => "Script",
        }
    }
}

/// Surface material.
#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartMaterial {
    #[default]
    Plastic,
    Wood,
    Metal,
    Concrete,
    Grass,
    Glass,
    Neon,
    Brick,
    Marble,
}

/// Part geometry.
#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartShape {
    #[default]
    Block,
    Sphere,
    Cylinder,
    Wedge,
    CornerWedge,
}

/// Physical brick. Position/rotation live in `Transform`; `size` is geometry (studs).
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component)]
pub struct Part {
    pub color: [f32; 3],
    pub material: PartMaterial,
    pub shape: PartShape,
    pub size: Vec3,
    pub transparency: f32,
    pub anchored: bool,
    pub can_collide: bool,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            color: [0.63, 0.65, 0.68],
            material: PartMaterial::Plastic,
            shape: PartShape::Block,
            size: Vec3::new(4.0, 1.2, 2.0),
            transparency: 0.0,
            anchored: false,
            can_collide: true,
        }
    }
}

/// Entities of the services, filled at startup.
#[derive(Resource, Default, Debug, Clone)]
pub struct Services {
    pub workspace: Option<Entity>,
    pub all: Vec<(Class, Entity)>,
}

/// Registers all Purna core types and creates the services.
pub struct PurnaCorePlugin;

impl Plugin for PurnaCorePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Instance>()
            .register_type::<Service>()
            .register_type::<Class>()
            .register_type::<Part>()
            .init_resource::<Services>()
            .add_systems(Startup, spawn_services);
    }
}

fn spawn_services(mut commands: Commands, mut services: ResMut<Services>) {
    for class in Class::SERVICES {
        let e = commands
            .spawn((Instance, Service, class, Name::new(class.name())))
            .id();
        if class == Class::Workspace {
            services.workspace = Some(e);
        }
        services.all.push((class, e));
    }
}

/// Spawns a Part under `parent` with default properties. Cheap: one bundle insert.
pub fn spawn_part(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Instance,
            Class::Part,
            Name::new("Part"),
            Part::default(),
            Transform::from_xyz(0.0, 0.6, 0.0),
            ChildOf(parent),
        ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(PurnaCorePlugin);
        app.update();
        app
    }

    #[test]
    fn services_are_spawned_in_order() {
        let mut app = app();
        let w = app.world_mut();
        let svc = w.resource::<Services>().clone();
        assert_eq!(svc.all.len(), 9);
        assert_eq!(svc.all[0].0, Class::Workspace);
        assert!(svc.workspace.is_some());
        let names: Vec<_> = svc
            .all
            .iter()
            .map(|(_, e)| w.get::<Name>(*e).map(|n| n.to_string()))
            .collect();
        assert_eq!(names[0].as_deref(), Some("Workspace"));
    }

    #[test]
    fn parts_are_children_of_their_parent() {
        let mut app = app();
        let ws = app.world().resource::<Services>().workspace.unwrap();
        let part = {
            let mut commands = app.world_mut().commands();
            spawn_part(&mut commands, ws)
        };
        app.world_mut().flush();
        let w = app.world();
        assert_eq!(w.get::<ChildOf>(part).map(|c| c.0), Some(ws));
        assert!(w.get::<Children>(ws).is_some_and(|c| c.contains(&part)));
        assert_eq!(
            w.get::<Part>(part).map(|p| p.size),
            Some(Vec3::new(4.0, 1.2, 2.0))
        );
    }
}
