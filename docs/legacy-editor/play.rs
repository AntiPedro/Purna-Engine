use crate::state::{LogLevel, Scene, UiState};
use bevy::prelude::*;
use purna_core::{DataModel, InstanceId, Value};
use purna_script::{Message, Runtime};
#[derive(Default)]
pub struct Session {
    vm: Option<Runtime>,
    physics: purna_physics::World,
    pub player: Option<InstanceId>,
    pub typing: bool,
    client: Option<Runtime>,
    pub elapsed: f32,
}
impl UiState {
    pub fn logs(&mut self, lines: Vec<Message>) {
        self.context_logs("Studio", lines);
    }
    fn context_logs(&mut self, context: &str, lines: Vec<Message>) {
        for line in lines {
            let (level, text) = match line {
                Message::Error(t) => (LogLevel::Error, t),
                Message::Warn(t) => (LogLevel::Warn, t),
                Message::Print(t) => (LogLevel::Info, t),
            };
            self.output.push((
                level,
                format!("{context}\t{:.3}\t{text}", self.session.elapsed),
            ))
        }
        let count = self.output.len().saturating_sub(1500);
        self.output.drain(..count);
    }
    pub fn begin(
        &mut self,
        d: &mut DataModel,
        play: bool,
        spawn: Option<[f32; 3]>,
        mut vm: Runtime,
    ) {
        self.session = Session::default();
        self.code = None;
        self.focus_view = true;
        self.logs(vec![Message::Print("Play started".into())]);
        let mut started = 0;
        if play {
            match Runtime::new() {
                Ok(mut client) => {
                    let (body, logs) = client.start_player(d, spawn);
                    self.context_logs("Client", logs);
                    if let Some(body) = body {
                        self.session.player = d.child(body, "HumanoidRootPart");
                        if let Err(e) = vm.set_character(body) {
                            self.logs(vec![Message::Error(e.to_string())]);
                        }
                        started += client.started;
                        self.session.client = Some(client);
                    }
                }
                Err(e) => self.logs(vec![Message::Error(e.to_string())]),
            }
        }
        self.context_logs("Server", vm.start(d));
        started += vm.started;
        self.logs(vec![Message::Print(format!("{started} script(s) started"))]);
        self.session.vm = Some(vm);
    }
    pub fn command(&mut self, d: &mut DataModel, source: &str) {
        self.checkpoint(d);
        if let Some(vm) = &mut self.session.vm {
            let lines = vm.run(d, None, source);
            self.logs(lines)
        } else {
            match Runtime::new() {
                Ok(mut vm) => self.logs(vm.run(d, None, source)),
                Err(e) => self.logs(vec![Message::Error(e.to_string())]),
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub fn step(
    mut state: ResMut<UiState>,
    mut scene: ResMut<Scene>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut projection: Single<&mut Projection, With<Camera3d>>,
    mut saved: Local<Option<(Transform, Projection)>>,
) {
    let d = &mut scene.0;
    if !state.actions.testing() {
        if let Some((pose, lens)) = saved.take() {
            **camera = pose;
            **projection = lens;
        }
        return;
    }
    if state.actions.paused {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    state.session.elapsed += dt;
    let capture = !state.session.typing && state.actions.dialog.is_none();
    use KeyCode::*;
    let held: Vec<_> = [
        (KeyW, "W"),
        (KeyA, "A"),
        (KeyS, "S"),
        (KeyD, "D"),
        (Space, "Space"),
        (ArrowUp, "Up"),
        (ArrowDown, "Down"),
        (ArrowLeft, "Left"),
        (ArrowRight, "Right"),
        (ShiftLeft, "LeftShift"),
        (ShiftRight, "RightShift"),
        (ControlLeft, "LeftControl"),
        (ControlRight, "RightControl"),
    ]
    .into_iter()
    .filter_map(|(code, name)| (capture && keys.pressed(code)).then_some(name))
    .collect();
    let delta = if capture && mouse.pressed(MouseButton::Right) {
        motion.delta.to_array()
    } else {
        [0.; 2]
    };
    if let Some(vm) = &mut state.session.vm {
        let logs = vm.tick(d, dt);
        state.context_logs("Server", logs);
    }
    if let Some(vm) = &mut state.session.client {
        let logs = match vm.input(&held, delta) {
            Ok(()) => vm.tick(d, dt),
            Err(e) => vec![Message::Error(e.to_string())],
        };
        state.context_logs("Client", logs);
    }
    let session = &mut state.session;
    let player = session.player.filter(|&i| d.class(i).is_some());
    let humanoid = player
        .and_then(|p| d.parent(p))
        .and_then(|body| d.child(body, "Humanoid"));
    let property = |name: &str| humanoid.and_then(|i| d.property(i, name));
    let flag = |name: &str| property(name) == Some(&Value::Bool(true));
    let direction = match property("MoveDirection") {
        Some(Value::Vector3([x, _, z])) => Vec2::new(*x, *z).clamp_length_max(1.),
        _ => Vec2::ZERO,
    };
    session.physics.crouch = flag("Crouching");
    session.physics.running = flag("Sprinting");
    session.physics.climb_axis = -direction.y;
    let jump = flag("Jump");
    session
        .physics
        .advance(d, player, dt, direction.to_array(), jump);
    let server = session
        .vm
        .as_mut()
        .map(|vm| vm.contacts(d, session.physics.events()))
        .unwrap_or_default();
    let client = session
        .client
        .as_mut()
        .map(|vm| vm.contacts(d, session.physics.events()))
        .unwrap_or_default();
    state.context_logs("Server", server);
    state.context_logs("Client", client);
    if player.is_some() {
        if let Some(id) = d.child(d.service(purna_core::ClassName::Workspace), "Camera") {
            saved.get_or_insert_with(|| (**camera, (**projection).clone()));
            let pose = crate::sync::transform(d, id);
            camera.translation = pose.translation;
            camera.rotation = pose.rotation;
            if let (Projection::Perspective(lens), Some(Value::Number(fov))) =
                (&mut **projection, d.property(id, "FieldOfView"))
            {
                lens.fov = (*fov as f32).clamp(1., 170.).to_radians();
            }
        }
    }
}

/// Keyboard look is independent of mouse capture. Keep FreeCamera's angles in sync.
pub fn look_keys(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut view: Single<(
        &mut Transform,
        &mut bevy::camera_controller::free_camera::FreeCameraState,
    )>,
) {
    use KeyCode::*;
    let (pose, controller) = &mut *view;
    if !controller.enabled {
        return;
    }
    let held = |key| if keys.pressed(key) { 1.0_f32 } else { 0. };
    let delta = Vec2::new(
        held(ArrowLeft) - held(ArrowRight),
        held(ArrowUp) - held(ArrowDown),
    ) * time.delta_secs().min(0.1)
        * 2.2;
    if delta == Vec2::ZERO {
        return;
    }
    controller.rotation_curve = None;
    controller.yaw += delta.x;
    controller.pitch = (controller.pitch + delta.y).clamp(-1.55, 1.55);
    pose.rotation = Quat::from_euler(EulerRot::YXZ, controller.yaw, controller.pitch, 0.);
}

/// Do not let the Bevy free camera steal an Explorer context click or a panel scroll.
pub fn guard_pointer(
    state: Res<UiState>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut camera: Single<&mut bevy::camera_controller::free_camera::FreeCameraState>,
) {
    let over = window.cursor_position().is_some_and(|p| {
        state
            .viewport_rect
            .contains(bevy_egui::egui::pos2(p.x, p.y))
    });
    if !window.focused
        || (!over && (buttons.just_pressed(MouseButton::Right) || wheel.delta != Vec2::ZERO))
    {
        camera.enabled = false;
        camera.velocity = Vec3::ZERO;
    }
}
