//! Local player bootstrap and input. Only editable C++ runs as game code.
use super::*;
use glam::{Quat, Vec3};
pub(super) struct Controller {
    root: Id,
    h: Id,
    yaw: f32,
    pitch: f32,
    jump: bool,
    speed: f32,
}
fn copy(d: &mut DataModel, src: Id, dest: Id, tools: bool) -> ApiResult<()> {
    for i in d.children(src).to_vec() {
        if tools && d.class(i) != Some(C::Tool)
            || d.property(i, "Archivable") == Some(&Value::Bool(false))
            || d.child(dest, d.name(i).unwrap_or_default()).is_some()
        {
            continue;
        }
        let copy = d.clone_tree(i)?;
        d.reparent(copy, dest)?;
    }
    Ok(())
}
impl Runtime {
    pub fn start_player(
        &mut self,
        d: &mut DataModel,
        spawn: Option<[f32; 3]>,
    ) -> (Option<Id>, Vec<Message>) {
        let before = d.clone();
        let count = self.cpp.len();
        let started = self.started;
        let result = (|| -> ApiResult<(Id, Vec<Message>)> {
            let ws = d.service(C::Workspace);
            let starter = d.service(C::StarterPlayer);
            let player = d.create(C::Player, d.service(C::Players))?;
            let template = d
                .child(starter, "StarterCharacter")
                .ok_or("missing StarterCharacter")?;
            let body = d.clone_tree(template)?;
            d.set_name(body, "Player")?;
            d.reparent(body, ws)?;
            let root = d
                .child(body, "HumanoidRootPart")
                .filter(|&i| d.class(i) == Some(C::Part))
                .ok_or("missing HumanoidRootPart")?;
            let h = d
                .child(body, "Humanoid")
                .filter(|&i| d.class(i) == Some(C::Humanoid))
                .ok_or("missing Humanoid")?;
            // The first auto-assignable team, if the place has teams.
            let team = d.children(d.service(C::Teams)).iter().copied().find(|&t| {
                d.class(t) == Some(C::Team)
                    && d.property(t, "AutoAssignable") == Some(&Value::Bool(true))
            });
            let mut team_color = None;
            if let Some(team) = team {
                team_color = d.property(team, "TeamColor").cloned();
                if let Some(path) = d.path_of(team) {
                    d.set_property(player, "Team", Value::Text(path))?;
                    d.set_property(player, "Neutral", Value::Bool(false))?;
                }
                if let Some(color) = team_color.clone() {
                    d.set_property(player, "TeamColor", color)?;
                }
            }
            let pos = spawn
                .or_else(|| {
                    d.children(ws).iter().find_map(|&i| {
                        if d.class(i) != Some(C::SpawnLocation)
                            || d.property(i, "Enabled") != Some(&Value::Bool(true))
                            || (d.property(i, "Neutral") == Some(&Value::Bool(false))
                                && d.property(i, "TeamColor") != team_color.as_ref())
                        {
                            return None;
                        }
                        let (Value::Vector3(p), Value::Vector3(s)) =
                            (d.property(i, "Position")?, d.property(i, "Size")?)
                        else {
                            return None;
                        };
                        Some([p[0], p[1] + s[1] * 0.5 + 2.05, p[2]])
                    })
                })
                .unwrap_or([0., 4., 0.]);
            d.set_property(root, "Position", Value::Vector3(pos))?;
            for k in ["WalkSpeed", "JumpPower"] {
                if let Some(v) = d.property(starter, k).cloned() {
                    d.set_property(h, k, v)?
                }
            }
            for (k, dest) in [
                ("StarterCharacterScripts", body),
                ("StarterPlayerScripts", player),
            ] {
                if let Some(src) = d.child(starter, k) {
                    copy(d, src, dest, false)?
                }
            }
            let pack = d.create(C::Folder, player)?;
            d.set_name(pack, "Backpack")?;
            copy(d, d.service(C::StarterPack), pack, true)?;
            {
                let mut a = self.api.lock().unwrap();
                a.character = Some(body);
                a.context = "Client";
                a.player = Some(Controller {
                    root,
                    h,
                    yaw: 0.,
                    pitch: -0.32,
                    jump: false,
                    speed: 0.,
                });
            }
            let mut logs = vec![];
            let animation = d.child(body, "Animate").filter(|&i| {
                d.class(i) == Some(C::LocalScript)
                    && d.property(i, "RunContext") != Some(&Value::Enum(1))
                    && d.property(i, "Disabled") != Some(&Value::Bool(true))
            });
            if let Some(i) = animation {
                if let Some(Value::Text(s)) = d.property(i, "Source").cloned() {
                    logs = self.run(d, Some(i), &s);
                    if let Some(Message::Error(e)) =
                        logs.iter().find(|m| matches!(m, Message::Error(_)))
                    {
                        return Err(e.clone().into());
                    }
                }
            }
            logs.extend(self.start_in(
                d,
                C::LocalScript,
                vec![
                    ws,
                    player,
                    d.service(C::StarterGui),
                    d.service(C::ServerScriptService),
                    d.service(C::ReplicatedFirst),
                    d.service(C::StarterPack),
                ],
                animation,
            ));
            Ok((body, logs))
        })();
        match result {
            Ok((i, logs)) => (Some(i), logs),
            Err(e) => {
                *d = before;
                self.cpp.truncate(count);
                self.started = started;
                let mut a = self.api.lock().unwrap();
                a.character = None;
                a.context = "Edit";
                a.player = None;
                (None, vec![Message::Error(e.to_string())])
            }
        }
    }
}
impl Api {
    pub fn axis(&self, a: &str, b: &str, c: &str, d: &str) -> f32 {
        let held = |x: &str, y: &str| {
            if self.keys.contains(x) || self.keys.contains(y) {
                1.
            } else {
                0.
            }
        };
        held(a, b) - held(c, d)
    }
    pub fn controls(&mut self) -> ApiResult<()> {
        let Some(mut p) = self.player.take() else {
            return Ok(());
        };
        let h = p.h;
        p.yaw -= self.delta[0] * 0.004;
        p.pitch = (p.pitch - self.delta[1] * 0.004).clamp(-1.3, 1.1);
        let yaw = Quat::from_rotation_y(p.yaw);
        let rot = yaw * Quat::from_rotation_x(p.pitch);
        if let Some(cam) = self
            .d
            .child(self.d.service(C::Workspace), "Camera")
            .filter(|&cam| !self.flag(cam, "ScriptControlled"))
        {
            let pos = self.vector(p.root, "Position") + Vec3::Y + rot * Vec3::Z * 15.;
            Frame(pos, rot).write(&mut self.d, cam)?;
            self.held.insert(cam, ScriptValue::obj(p.root));
        }
        let alive = self.num(h, "Health") > 0.;
        let walk = self.num(h, "WalkSpeed") as f32;
        let dir = if alive && walk > 0. {
            yaw * Vec3::new(
                self.axis("D", "Right", "A", "Left"),
                0.,
                self.axis("S", "Down", "W", "Up"),
            )
            .normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        let speed = dir.length() * walk;
        let space = self.keys.contains("Space");
        // Holding Space keeps swimming up; on land one press is one jump.
        let swimming = self
            .d
            .attributes(h)
            .is_ok_and(|a| a.get("Swimming") == Some(&Value::Bool(true)));
        let jump = alive && space && (!p.jump || swimming) && self.num(h, "JumpPower") > 0.;
        p.jump = space;
        if (speed - p.speed).abs() > 0.001 {
            self.fire(Key::Obj(h), "Running", &[ScriptValue::Number(speed.into())]);
            p.speed = speed
        }
        if jump != self.flag(h, "Jump") {
            self.fire(Key::Obj(h), "Jumping", &[ScriptValue::Boolean(jump)])
        }
        self.set(
            &ScriptValue::obj(h),
            "MoveDirection",
            ScriptValue::Vector(dir.to_array()),
        )?;
        for (k, b) in [
            ("Jump", jump),
            (
                "Sprinting",
                self.keys.contains("LeftShift") || self.keys.contains("RightShift"),
            ),
            (
                "Crouching",
                self.keys.contains("LeftControl") || self.keys.contains("RightControl"),
            ),
        ] {
            self.set(&ScriptValue::obj(h), k, ScriptValue::Boolean(b))?
        }
        self.player = Some(p);
        Ok(())
    }
}
