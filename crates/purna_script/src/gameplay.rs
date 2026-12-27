use super::*;
use glam::Vec3;
#[derive(Default)]
pub(super) struct Gameplay {
    entities: query::Query,
    prompts: HashMap<Id, Prompt>,
    prev: HashSet<String>,
    equipped: Option<Id>,
    active: bool,
    slots: Vec<Id>,
    drop_until: f64,
    seat: Option<(Id, Id, Id, bool)>,
    cool: f64,
}
#[derive(Default)]
struct Prompt {
    shown: bool,
    down: bool,
    start: Option<f64>,
    triggered: bool,
}
impl Runtime {
    pub fn occupied_seat(&self) -> Option<InstanceId> {
        self.api.lock().unwrap().gameplay.seat.map(|s| s.0)
    }
}
fn body_color_key(name: &str) -> Option<&'static str> {
    let left = name.starts_with("Left");
    if name == "Head" {
        Some("HeadColor")
    } else if name.ends_with("Torso") {
        Some("TorsoColor")
    } else if name.ends_with("Arm") || name.ends_with("Hand") {
        Some(if left {
            "LeftArmColor"
        } else {
            "RightArmColor"
        })
    } else if name.ends_with("Leg") || name.ends_with("Foot") {
        Some(if left {
            "LeftLegColor"
        } else {
            "RightLegColor"
        })
    } else {
        None
    }
}
impl Api {
    pub(super) fn apply_body_colors(&mut self, id: Id) -> ApiResult<()> {
        let Some(model) = self.d.parent(id) else {
            return Ok(());
        };
        for part in self.d.children(model).to_vec() {
            if !self.d.class(part).is_some_and(C::is_base_part)
                || self.d.property(part, "Color").is_none()
            {
                continue;
            }
            if let Some(key) = self.d.name(part).and_then(body_color_key) {
                if let Some(value) = self.d.property(id, &format!("{key}3")).cloned() {
                    self.d.set_property(part, "Color", value)?;
                }
            }
        }
        Ok(())
    }
    pub fn backpack(&self) -> Option<Id> {
        self.d
            .child(self.d.service(C::Players), "Player")
            .and_then(|i| self.d.child(i, "Backpack"))
            .or_else(|| self.d.child(self.character?, "Backpack"))
    }
    pub fn vector(&self, i: Id, k: &str) -> Vec3 {
        if let Some(Value::Vector3(p)) = self.d.property(i, k) {
            Vec3::from_array(*p)
        } else {
            Vec3::ZERO
        }
    }
    pub fn near(&self, i: Id) -> bool {
        let Some(body) = self.character else {
            return false;
        };
        let root = self.d.child(body, "HumanoidRootPart").unwrap_or(body);
        let Some(part) = self.d.parent(i) else {
            return false;
        };
        self.vector(root, "Position")
            .distance(self.vector(part, "Position"))
            <= self.num(i, "MaxActivationDistance") as f32
    }
    pub fn game_member(&self, i: Id, k: &str) -> Option<ScriptValue> {
        let seat = self.gameplay.seat;
        match (self.d.class(i)?, k) {
            (class, "AbsoluteSize" | "AbsolutePosition") if class.is_gui_object() => {
                let size = if self.screen[0] > 0. {
                    self.screen
                } else {
                    [1280., 720.]
                };
                let rect = purna_core::gui::screen(&self.d, size)
                    .into_iter()
                    .find(|item| item.id == i)
                    .map_or([0.; 4], |item| item.rect);
                let at = if k == "AbsoluteSize" { 2 } else { 0 };
                Some(ScriptValue::Vector([rect[at], rect[at + 1], 0.]))
            }
            (C::Seat | C::VehicleSeat, "Occupant") => {
                Some(obj(seat.filter(|s| s.0 == i).map(|s| s.1)))
            }
            (C::Humanoid, "SeatPart") => Some(obj(seat.filter(|s| s.1 == i).map(|s| s.0))),
            (C::VehicleSeat, "ThrottleFloat" | "SteerFloat") => Some(ScriptValue::Number(
                self.num(i, k.trim_end_matches("Float")),
            )),
            _ => None,
        }
    }
    fn prompt(&mut self, i: Id, begin: bool) {
        if begin && !self.flag(i, "Enabled") {
            return;
        }
        let instant = self.num(i, "HoldDuration") <= 0.;
        let st = self.gameplay.prompts.entry(i).or_default();
        let events = if begin {
            if st.start.is_some() {
                return;
            }
            st.start = Some(self.time);
            st.triggered = instant;
            [
                "PromptButtonHoldBegan",
                if instant { "Triggered" } else { "" },
            ]
        } else {
            if st.start.take().is_none() {
                return;
            }
            [
                "PromptButtonHoldEnded",
                if st.triggered { "TriggerEnded" } else { "" },
            ]
        };
        for e in events {
            if !e.is_empty() {
                self.prompt_event(i, e)
            }
        }
    }
    fn prompt_event(&mut self, i: Id, e: &str) {
        let args = [self.local()];
        self.fire(Key::Obj(i), e, &args);
        if self.bridged && matches!(e, "Triggered" | "TriggerEnded") {
            self.send(Key::Obj(i), e, &args)
        }
    }
    fn equip(&mut self, next: Option<Id>, drop: bool) -> ApiResult<()> {
        if self.gameplay.equipped == next {
            return Ok(());
        }
        if let Some(i) = self.gameplay.equipped.take() {
            self.gameplay.active = false;
            if let Some(h) = self.d.child(i, "Handle") {
                self.d.set_property(h, "Anchored", Value::Bool(false))?;
                self.d.set_property(h, "CanCollide", Value::Bool(true))?;
            }
            let dest = if drop {
                self.gameplay.drop_until = self.time + 1.;
                self.gameplay.slots.retain(|&x| x != i);
                None
            } else {
                self.backpack()
            };
            self.d
                .reparent(i, dest.unwrap_or(self.d.service(C::Workspace)))?;
            self.mirror(i, "Unequipped", &[])
        }
        if let Some(i) = next {
            if self.d.class(i) != Some(C::Tool) {
                return Err("expected Tool".into());
            }
            let body = self.character.ok_or("no character")?;
            if self.flag(i, "RequiresHandle") && self.d.child(i, "Handle").is_none() {
                return Ok(());
            }
            self.d.reparent(i, body)?;
            self.gameplay.equipped = Some(i);
            self.attach(i, body)?;
            self.mirror(
                i,
                "Equipped",
                &[ScriptValue::Ref(Key::Service("Mouse".into()))],
            )
        }
        Ok(())
    }
    fn attach(&mut self, i: Id, body: Id) -> ApiResult<()> {
        let Some(h) = self.d.child(i, "Handle") else {
            return Ok(());
        };
        let tool = self.d.class(i) == Some(C::Tool);
        let kind = match self.d.property(i, "AccessoryType") {
            Some(Value::Enum(n)) => *n,
            _ => 1,
        };
        let anchor = if tool {
            "RightHand"
        } else {
            match kind {
                4..=7 => "UpperTorso",
                8 => "LowerTorso",
                _ => "Head",
            }
        };
        let Some(base) = self
            .d
            .child(body, anchor)
            .or_else(|| self.d.child(body, "HumanoidRootPart"))
        else {
            return Ok(());
        };
        let size = self.vector(base, "Size") * 0.5;
        let hs = self.vector(h, "Size") * 0.5;
        let off = if tool {
            Vec3::new(0., -0.45, -0.9) - self.vector(i, "GripPos")
        } else {
            self.vector(i, "AttachmentPos")
                + match kind {
                    4 => Vec3::Y * size.y,
                    5 => Vec3::new(size.x + hs.x, size.y - hs.y, 0.),
                    3 | 6 | 8 => Vec3::NEG_Z * (size.z + hs.z),
                    7 => Vec3::Z * (size.z + hs.z),
                    _ => Vec3::Y * (size.y + hs.y - 0.05),
                }
        };
        self.d.set_property(h, "Anchored", Value::Bool(true))?;
        self.d.set_property(h, "CanCollide", Value::Bool(false))?;
        if let Some(mut f) = Frame::read(&self.d, base) {
            f.0 += f.1 * off;
            f.write(&mut self.d, h)?
        }
        Ok(())
    }
    fn sit(&mut self, i: Id, h: Id) -> ApiResult<bool> {
        if self.flag(i, "Disabled")
            || self.gameplay.seat.is_some()
            || self.d.class(h) != Some(C::Humanoid)
        {
            return Ok(false);
        }
        let root = self
            .d
            .parent(h)
            .and_then(|p| self.d.child(p, "HumanoidRootPart"))
            .ok_or("missing root")?;
        self.gameplay.seat = Some((i, h, root, self.flag(root, "Anchored")));
        self.d.set_property(root, "Anchored", Value::Bool(true))?;
        self.d.set_property(h, "Sit", Value::Bool(true))?;
        self.mirror(
            h,
            "Seated",
            &[ScriptValue::Boolean(true), ScriptValue::obj(i)],
        );
        Ok(true)
    }
    pub(super) fn protected_by_field(&self, id: Id) -> bool {
        let mut parent = self.d.parent(id);
        while let Some(p) = parent {
            if self.d.class(p) == Some(C::Model)
                && self
                    .d
                    .children(p)
                    .iter()
                    .any(|&c| self.d.class(c) == Some(C::ForceField))
            {
                return true;
            }
            parent = self.d.parent(p);
        }
        false
    }
    pub fn game_call(&mut self, i: Id, k: &str, a: &[ScriptValue]) -> ApiResult<ScriptValue> {
        let x = arg(a, 0);
        match (self.d.class(i).ok_or("removed instance")?, k) {
            (C::ProximityPrompt, "InputHoldBegin" | "InputHoldEnd") => {
                self.prompt(i, k == "InputHoldBegin")
            }
            (C::Seat | C::VehicleSeat, "Sit") => {
                return Ok(ScriptValue::Boolean(self.sit(i, x.id()?)?))
            }
            (C::Humanoid, "TakeDamage") => {
                let amount = x.num()?.max(0.);
                if !self.protected_by_field(i) {
                    let health = (self.num(i, "Health") - amount).max(0.);
                    self.set(&ScriptValue::obj(i), "Health", ScriptValue::Number(health))?;
                }
            }
            (C::Humanoid, "MoveTo") => {
                let target = x.vec()?;
                if !target.iter().all(|n| n.is_finite()) {
                    return Err("MoveTo needs a finite position".into());
                }
                self.d
                    .set_property(i, "MoveTarget", Value::Vector3(target))?;
                self.d.set_property(i, "Moving", Value::Bool(true))?;
            }
            (C::Humanoid, "EquipTool") => self.equip(Some(x.id()?), false)?,
            (C::Humanoid, "UnequipTools") => self.equip(None, false)?,
            (C::Tool, "Activate" | "Deactivate") => {
                let active = k == "Activate";
                if self.gameplay.equipped == Some(i)
                    && active != self.gameplay.active
                    && self.flag(i, "Enabled")
                {
                    self.gameplay.active = active;
                    self.mirror(i, if active { "Activated" } else { "Deactivated" }, &[])
                }
            }
            (C::Humanoid, "AddAccessory" | "GetAccessories" | "RemoveAccessories") => {
                let body = self.d.parent(i).ok_or("expected character")?;
                let ids: Vec<_> = self
                    .d
                    .children(body)
                    .iter()
                    .copied()
                    .filter(|&i| self.d.class(i) == Some(C::Accessory))
                    .collect();
                match k {
                    "AddAccessory" => {
                        let id = x.id()?;
                        if self.d.class(id) != Some(C::Accessory) {
                            return Err("expected Accessory".into());
                        }
                        self.d.reparent(id, body)?;
                        self.attach(id, body)?
                    }
                    "GetAccessories" => {
                        return Ok(ScriptValue::List(
                            ids.into_iter().map(ScriptValue::obj).collect(),
                        ))
                    }
                    _ => {
                        for id in ids {
                            self.d.destroy(id)?
                        }
                    }
                }
            }
            _ => return Err(format!("{k} is not a valid method for this receiver").into()),
        }
        Ok(ScriptValue::Nil)
    }
    fn pressed(&self, k: &str) -> bool {
        self.keys.contains(k) && !self.gameplay.prev.contains(k)
    }
    pub fn game_step(&mut self, _dt: f64) -> ApiResult<()> {
        if self.bridged && self.context == "Server" {
            return Ok(());
        }
        let ws = self.d.service(C::Workspace);
        let backpack = self.backpack();
        let root = self
            .character
            .and_then(|c| self.d.child(c, "HumanoidRootPart"));
        let humanoid = self.character.and_then(|c| self.d.child(c, "Humanoid"));
        for &i in self.gameplay.entities.gameplay(&self.d).iter() {
            match self.d.class(i) {
                Some(C::ProximityPrompt) => {
                    let near = self.near(i) && self.flag(i, "Enabled");
                    let down = near
                        && matches!(self.d.property(i,"KeyboardKeyCode"),Some(Value::Text(k)) if self.keys.contains(k));
                    let st = self.gameplay.prompts.entry(i).or_default();
                    let show = st.shown != near;
                    let change = st.down != down;
                    st.shown = near;
                    st.down = down;
                    if show {
                        self.prompt_event(i, if near { "PromptShown" } else { "PromptHidden" })
                    }
                    if change {
                        self.prompt(i, down)
                    }
                    let duration = self.num(i, "HoldDuration");
                    let st = self.gameplay.prompts.get_mut(&i).unwrap();
                    if !st.triggered && st.start.is_some_and(|t| self.time - t >= duration) {
                        st.triggered = true;
                        self.prompt_event(i, "Triggered")
                    }
                }
                Some(C::Accessory) => {
                    if let Some(p) = self.d.parent(i) {
                        if self.d.child(p, "Humanoid").is_some() {
                            self.attach(i, p)?
                        }
                    }
                }
                Some(C::Tool)
                    if self.time >= self.gameplay.drop_until && self.d.parent(i) == Some(ws) =>
                {
                    if let (Some(p), Some(r), Some(h)) = (backpack, root, self.d.child(i, "Handle"))
                    {
                        if self
                            .vector(r, "Position")
                            .distance(self.vector(h, "Position"))
                            <= 5.
                        {
                            self.d.reparent(i, p)?
                        }
                    }
                }
                Some(C::Seat | C::VehicleSeat)
                    if self.gameplay.seat.is_none() && self.time >= self.gameplay.cool =>
                {
                    if let (Some(r), Some(h), Some(f)) = (root, humanoid, Frame::read(&self.d, i)) {
                        let pos = f.1.conjugate() * (self.vector(r, "Position") - f.0);
                        let sz = self.vector(i, "Size") * 0.5;
                        if pos.x.abs() <= sz.x + 1.2
                            && pos.z.abs() <= sz.z + 1.2
                            && pos.y >= -sz.y - 0.5
                            && pos.y <= sz.y + 3.4
                        {
                            self.sit(i, h)?;
                        }
                    }
                }
                _ => (),
            }
        }
        if let Some((seat, h, r, anchored)) = self.gameplay.seat {
            if self.d.class(seat).is_none()
                || !self.flag(h, "Sit")
                || self.flag(seat, "Disabled")
                || self.num(h, "Health") <= 0.
                || self.pressed("Space")
            {
                if self.d.class(seat) == Some(C::VehicleSeat) {
                    for key in ["Throttle", "Steer"] {
                        self.d.set_property(seat, key, Value::Number(0.))?;
                    }
                }
                self.gameplay.seat = None;
                self.gameplay.cool = self.time + 1.;
                if self.d.class(r).is_some() {
                    self.d.set_property(r, "Anchored", Value::Bool(anchored))?
                }
                if self.d.class(h).is_some() {
                    self.d.set_property(h, "Sit", Value::Bool(false))?
                }
                self.mirror(
                    h,
                    "Seated",
                    &[ScriptValue::Boolean(false), ScriptValue::Nil],
                );
            } else if let Some(mut f) = Frame::read(&self.d, seat) {
                f.0 += f.1 * Vec3::Y * (self.vector(seat, "Size").y * 0.5 + 1.6);
                f.write(&mut self.d, r)?;
                self.d
                    .set_property(r, "AssemblyLinearVelocity", Value::Vector3([0.; 3]))?;
                self.d
                    .set_property(h, "MoveDirection", Value::Vector3([0.; 3]))?;
                self.d.set_property(h, "Jump", Value::Bool(false))?;
                if self.d.class(seat) == Some(C::VehicleSeat) {
                    for (k, v) in [
                        ("Throttle", self.axis("W", "Up", "S", "Down")),
                        ("Steer", self.axis("D", "Right", "A", "Left")),
                    ] {
                        self.d.set_property(seat, k, Value::Number(v.into()))?
                    }
                }
            }
        }
        if let Some(p) = backpack {
            for &i in self.d.children(p) {
                if self.d.class(i) == Some(C::Tool) && !self.gameplay.slots.contains(&i) {
                    self.gameplay.slots.push(i)
                }
            }
            for n in 1..=9 {
                if self.pressed(&n.to_string()) {
                    if let Some(&i) = self.gameplay.slots.get(n - 1) {
                        self.equip((self.gameplay.equipped != Some(i)).then_some(i), false)?
                    }
                }
            }
        }
        if let (Some(i), Some(body)) = (self.gameplay.equipped, self.character) {
            self.attach(i, body)?;
            if self.pressed("Backspace") && self.flag(i, "CanBeDropped") {
                self.equip(None, true)?
            } else if self.keys.contains("MouseButton1")
                != self.gameplay.prev.contains("MouseButton1")
            {
                let down = self.keys.contains("MouseButton1");
                self.game_call(i, if down { "Activate" } else { "Deactivate" }, &[])?;
                self.fire(
                    Key::Service("Mouse".into()),
                    if down { "Button1Down" } else { "Button1Up" },
                    &[],
                )
            }
        }
        self.gameplay.prev.clone_from(&self.keys);
        Ok(())
    }
}

impl Api {
    /// The `Player` instance under Players.
    pub fn player_instance(&self) -> Option<Id> {
        self.d.child(self.d.service(C::Players), "Player")
    }
    /// Keeps `TeamColor`/`Neutral` in step and raises `PlayerRemoved`/`PlayerAdded` on teams.
    pub fn joined_team(&mut self, player: Id, previous: Option<Id>) -> ApiResult<()> {
        let team = match self.d.property(player, "Team") {
            Some(Value::Text(path)) => self.d.resolve_path(path),
            _ => None,
        };
        if let Some(Value::Color3(color)) = team.and_then(|t| self.d.property(t, "TeamColor")) {
            let color = Value::Color3(*color);
            self.d.set_property(player, "TeamColor", color)?;
        }
        self.d
            .set_property(player, "Neutral", Value::Bool(team.is_none()))?;
        let who = [self.local()];
        if let Some(old) = previous {
            self.mirror(old, "PlayerRemoved", &who)
        }
        if let Some(new) = team {
            self.mirror(new, "PlayerAdded", &who)
        }
        Ok(())
    }
    pub fn team_players(&self, team: Id) -> ScriptValue {
        let member = self
            .player_instance()
            .and_then(|p| match self.d.property(p, "Team") {
                Some(Value::Text(path)) => self.d.resolve_path(path),
                _ => None,
            })
            == Some(team);
        ScriptValue::List(
            (member && self.character.is_some())
                .then(|| self.local())
                .into_iter()
                .collect(),
        )
    }
    /// `Humanoid:ApplyDescription`: body colors and part scales of the rig.
    pub fn apply_description(&mut self, humanoid: Id, description: Id) -> ApiResult<()> {
        if self.d.class(description) != Some(C::HumanoidDescription) {
            return Err("expected HumanoidDescription".into());
        }
        let body = self.d.parent(humanoid).ok_or("Humanoid has no character")?;
        let scale = |key| (self.num(description, key) as f32).clamp(0.1, 10.);
        let [height, width, depth, head] =
            ["HeightScale", "WidthScale", "DepthScale", "HeadScale"].map(scale);
        for part in self.d.children(body).to_vec() {
            if !self.d.class(part).is_some_and(C::is_base_part) {
                continue;
            }
            let name = self.d.name(part).unwrap_or_default().to_owned();
            let Some(key) = body_color_key(&name) else {
                continue;
            };
            if let Some(color) = self.d.property(description, key).cloned() {
                self.d.set_property(part, "Color", color)?;
            }
            // Scale from the size the rig had before the first description.
            let base = match self.d.attributes(part)?.get("PurnaBaseSize") {
                Some(Value::Vector3(v)) => Vec3::from_array(*v),
                _ => self.vector(part, "Size"),
            };
            self.d
                .set_attribute(part, "PurnaBaseSize", Some(Value::Vector3(base.to_array())))?;
            let factor = if name == "Head" {
                Vec3::splat(head)
            } else {
                Vec3::new(width, height, depth)
            };
            self.d
                .set_property(part, "Size", Value::Vector3((base * factor).to_array()))?;
        }
        if let Some(old) = self.d.child(humanoid, "AppliedDescription") {
            if old == description {
                return Ok(());
            }
            self.d.destroy(old)?;
        }
        let copy = self.d.clone_tree(description)?;
        self.d.set_name(copy, "AppliedDescription")?;
        self.d.reparent(copy, humanoid)?;
        Ok(())
    }
    pub fn applied_description(&mut self, humanoid: Id) -> ApiResult<Id> {
        if let Some(found) = self.d.child(humanoid, "AppliedDescription") {
            return Ok(found);
        }
        let made = self.d.create(C::HumanoidDescription, humanoid)?;
        self.d.set_name(made, "AppliedDescription")?;
        Ok(made)
    }
}
