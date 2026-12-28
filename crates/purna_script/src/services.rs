// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Session services. Virtual handles do not change persisted class IDs.
use super::*;
use serde_json::Value as Json;
#[derive(Default)]
pub(super) struct Systems {
    effects: query::Query,
    next: u64,
    objects: HashMap<u64, Virtual>,
    debris: Vec<(f64, Id)>,
    paused: HashSet<Id>,
    particles: BTreeMap<Id, Emitter>,
    passive_effects: bool,
    explosions: HashSet<Id>,
    sounds: HashSet<Id>,
    /// MeshParts each track last posed, to reset them when it ends.
    driven: HashMap<u64, Vec<Id>>,
    /// MeshParts with a rig, as of a tree revision.
    rigged: Option<(u64, Vec<Id>)>,
    /// Recent `MakeNoise` calls: time, position and audible radius.
    noises: Vec<(f64, [f32; 3], f32)>,
}
#[derive(Default)]
struct Emitter {
    fraction: f64,
    batches: std::collections::VecDeque<ParticleBatch>,
    serial: u32,
}
#[derive(Clone, Copy)]
pub struct ParticleBatch {
    pub id: InstanceId,
    pub origin: [f32; 3],
    pub count: u32,
    pub age: f32,
    pub lifetime: f32,
    pub seed: u32,
    automatic: bool,
}
pub fn particle_origin(d: &DataModel, id: InstanceId) -> Option<[f32; 3]> {
    if d.class(id) == Some(C::Explosion) {
        return Some(purna_core::gui::vector(d, id, "Position"));
    }
    let p = d.parent(id)?;
    if d.class(p) == Some(C::Attachment) {
        let parent = d.parent(p)?;
        let pose = Frame::read(d, parent)?;
        return Some(
            (pose.0 + pose.1 * glam::Vec3::from_array(purna_core::gui::vector(d, p, "Position")))
                .to_array(),
        );
    }
    Some(purna_core::gui::vector(d, p, "Position"))
}
fn emission(d: &DataModel, id: Id, class: C) -> (f64, f64) {
    match class {
        C::Fire => (36., 0.85),
        C::Smoke => (10., 3.),
        C::Sparkles => (16., 1.),
        C::ParticleEmitter => (
            f64::from(purna_core::gui::number(d, id, "Rate", 0.).clamp(0., 100000.)),
            f64::from(purna_core::gui::number(d, id, "Lifetime", 0.).clamp(0., 120.)),
        ),
        _ => (0., 0.),
    }
}
impl ParticleBatch {
    /// Steady-state preview, independent of the live simulation and its random sequence.
    pub fn preview(d: &DataModel, id: InstanceId, seconds: f64) -> Vec<Self> {
        let Some(origin) = particle_origin(d, id) else {
            return vec![];
        };
        let Some(class) = d.class(id) else {
            return vec![];
        };
        let (rate, life) = emission(d, id, class);
        if rate <= 0. || life <= 0. || !purna_core::gui::flag(d, id, "Enabled", false) {
            return vec![];
        }
        let clock = seconds
            * f64::from(purna_core::gui::number(d, id, "TimeScale", 1.).clamp(0., 10.))
            * rate;
        let count = (rate * life).ceil().min(256.) as u32;
        (0..count)
            .filter_map(|index| {
                let age = (clock.fract() + f64::from(index)) / rate;
                (age < life).then_some(Self {
                    id,
                    origin,
                    count: 1,
                    age: age as f32,
                    lifetime: life as f32,
                    seed: (clock as u32).wrapping_sub(index),
                    automatic: true,
                })
            })
            .collect()
    }
}
impl Emitter {
    fn emit(&mut self, d: &DataModel, id: Id, life: f64, count: u32, automatic: bool) {
        if count == 0 || life <= 0. {
            return;
        }
        let Some(origin) = particle_origin(d, id) else {
            return;
        };
        if self.batches.len() >= 4096 {
            self.batches.pop_front();
        }
        self.batches.push_back(ParticleBatch {
            id,
            origin,
            count,
            age: 0.,
            lifetime: life.min(120.) as f32,
            seed: self.serial,
            automatic,
        });
        self.serial = self.serial.wrapping_add(count);
    }
}
impl Runtime {
    /// Only the authoritative VM changes the shared scene for a blast.
    pub fn follow_scene_effects(&self) {
        self.api.lock().unwrap().systems.passive_effects = true;
    }
    pub fn particle_batches(
        &self,
        d: &DataModel,
        include_automatic: bool,
        out: &mut Vec<ParticleBatch>,
    ) {
        let a = self.api.lock().unwrap();
        for (&id, e) in &a.systems.particles {
            if d.class(id).is_none() {
                continue;
            }
            for b in e.batches.iter().rev() {
                if out.len() >= 2048 {
                    return;
                }
                if include_automatic || !b.automatic {
                    out.push(*b)
                }
            }
        }
    }
}
enum Virtual {
    Tween {
        target: Id,
        fields: Vec<(String, ScriptValue, ScriptValue)>,
        duration: f64,
        elapsed: f64,
        state: &'static str,
    },
    Track {
        animator: Id,
        values: HashMap<String, ScriptValue>,
        fade: f64,
        stopping: bool,
    },
}
fn json(v: &ScriptValue) -> ApiResult<Json> {
    Ok(match v {
        ScriptValue::Nil => Json::Null,
        ScriptValue::Boolean(b) => Json::Bool(*b),
        ScriptValue::Number(n) if *n == n.trunc() && n.abs() < 9e15 => Json::from(*n as i64),
        ScriptValue::Number(_) => Json::from(v.num()?),
        ScriptValue::String(s) => Json::String(s.clone()),
        ScriptValue::List(a) => Json::Array(a.iter().map(json).collect::<ApiResult<_>>()?),
        ScriptValue::Map(m) => Json::Object(
            m.iter()
                .map(|(k, v)| Ok((k.clone(), json(v)?)))
                .collect::<ApiResult<_>>()?,
        ),
        _ => return Err("not JSON data".into()),
    })
}
fn decode(v: Json) -> ScriptValue {
    match v {
        Json::Null => ScriptValue::Nil,
        Json::Bool(b) => ScriptValue::Boolean(b),
        Json::Number(n) => ScriptValue::Number(n.as_f64().unwrap_or_default()),
        Json::String(s) => ScriptValue::String(s),
        Json::Array(a) => ScriptValue::List(a.into_iter().map(decode).collect()),
        Json::Object(m) => ScriptValue::Map(m.into_iter().map(|(k, v)| (k, decode(v))).collect()),
    }
}
fn http(k: &str, x: &ScriptValue) -> ApiResult<ScriptValue> {
    Ok(match k {
        "JSONEncode" => ScriptValue::String(json(x)?.to_string()),
        "JSONDecode" => decode(serde_json::from_str(x.text()?)?),
        "UrlEncode" => ScriptValue::String(
            x.text()?
                .bytes()
                .map(|b| {
                    if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                        (b as char).to_string()
                    } else {
                        format!("%{b:02X}")
                    }
                })
                .collect(),
        ),
        "GenerateGUID" => {
            let mut b = [0; 16];
            getrandom::fill(&mut b).map_err(|e| e.to_string())?;
            b[6] = (b[6] & 15) | 64;
            b[8] = (b[8] & 63) | 128;
            let h = format!("{:032x}", u128::from_be_bytes(b));
            let s = format!(
                "{}-{}-{}-{}-{}",
                &h[..8],
                &h[8..12],
                &h[12..16],
                &h[16..20],
                &h[20..]
            );
            ScriptValue::String(if *x == ScriptValue::Boolean(false) {
                s
            } else {
                format!("{{{s}}}")
            })
        }
        _ => return Err("HTTP requests disabled".into()),
    })
}
impl Api {
    pub fn num(&self, id: Id, k: &str) -> f64 {
        match self.d.property(id, k) {
            Some(Value::Number(n)) => *n,
            _ => 0.,
        }
    }
    pub fn flag(&self, id: Id, k: &str) -> bool {
        self.d.property(id, k) == Some(&Value::Bool(true))
    }
    pub fn local(&self) -> ScriptValue {
        if self.character.is_some() {
            ScriptValue::Ref(Key::Service("LocalPlayer".into()))
        } else {
            ScriptValue::Nil
        }
    }
    pub fn member(&self, t: &ScriptValue, k: &str) -> Option<ScriptValue> {
        match t {
            ScriptValue::Ref(Key::Service(s)) => match (s.as_str(), k) {
                ("LocalPlayer", "Name") => Some(ScriptValue::String("Player".into())),
                ("LocalPlayer", "Character") => Some(obj(self.character)),
                ("LocalPlayer", "PlayerScripts") => {
                    Some(obj(self.d.child(self.d.service(C::Players), "Player")))
                }
                ("LocalPlayer", "Backpack") => Some(obj(self.backpack())),
                ("LocalPlayer", "Team" | "TeamColor" | "Neutral") => {
                    let player = self.player_instance()?;
                    let value = self.d.property(player, k)?;
                    Some(match value {
                        Value::Text(path) if k == "Team" => obj(self.d.resolve_path(path)),
                        other => other.into(),
                    })
                }
                ("Mouse", "Name") => Some(ScriptValue::String("Mouse".into())),
                ("HttpService", "HttpEnabled") => Some(ScriptValue::Boolean(false)),
                _ => None,
            },
            ScriptValue::Ref(Key::Virtual(n)) => match self.systems.objects.get(n)? {
                Virtual::Tween { state, .. } if k == "PlaybackState" => {
                    Some(ScriptValue::String(state.to_string()))
                }
                Virtual::Track { values, .. } => values.get(k).cloned(),
                _ => None,
            },
            ScriptValue::Ref(Key::Obj(i)) => match (self.d.class(*i)?, k) {
                (C::Players, "LocalPlayer") => Some(self.local()),
                (C::Sound, "IsPlaying") => Some(ScriptValue::Boolean(self.flag(*i, "Playing"))),
                (C::Sound, "IsPaused") => {
                    Some(ScriptValue::Boolean(self.systems.paused.contains(i)))
                }
                (C::Sound, "IsLoaded") => Some(ScriptValue::Boolean(true)),
                _ => self.game_member(*i, k),
            },
            _ => None,
        }
    }
    pub fn virtual_set(&mut self, i: u64, k: &str, v: ScriptValue) -> ApiResult<()> {
        if let Some(Virtual::Track { values, .. }) = self.systems.objects.get_mut(&i) {
            match (k, &v) {
                ("Looped", ScriptValue::Boolean(_))
                | ("Priority" | "TimePosition", ScriptValue::Number(_)) => {
                    values.insert(k.into(), v);
                    return Ok(());
                }
                _ => (),
            }
        }
        Err("read-only".into())
    }
    fn allocate(&mut self, v: Virtual) -> ScriptValue {
        self.systems.next += 1;
        let n = self.systems.next;
        self.systems.objects.insert(n, v);
        ScriptValue::Ref(Key::Virtual(n))
    }
    pub fn system(
        &mut self,
        t: &ScriptValue,
        k: &str,
        a: &[ScriptValue],
    ) -> ApiResult<ScriptValue> {
        let x = arg(a, 0);
        let y = arg(a, 1);
        let (id, s) = match t.key()? {
            Key::Service(s) => (None, s),
            Key::Obj(i) => (
                Some(i),
                self.d.class(i).ok_or("removed instance")?.name().to_owned(),
            ),
            Key::Virtual(i) => return self.virtual_call(i, k, a),
            _ => return Err("invalid receiver".into()),
        };
        match (s.as_str(), k) {
            ("RunService", "IsEdit" | "IsClient" | "IsServer") => {
                return Ok(ScriptValue::Boolean(&k[2..] == self.context))
            }
            ("RunService", "IsRunning") => return Ok(ScriptValue::Boolean(self.context != "Edit")),
            ("Players", "GetPlayers") => {
                return Ok(ScriptValue::List(
                    self.character.iter().map(|_| self.local()).collect(),
                ))
            }
            ("Players", "GetPlayerFromCharacter") => {
                return Ok(if Some(x.id()?) == self.character {
                    self.local()
                } else {
                    ScriptValue::Nil
                })
            }
            ("PathfindingService", "FindPath" | "CanSee" | "MakeNoise" | "Hear") => {
                return self.navigation(k, a)
            }
            ("RunService", "Present2D") => {
                let data = x.text()?;
                if data.len() > 1_048_576 {
                    return Err("Canvas2D exceeds 1 MiB".into());
                }
                self.canvas = (!data.is_empty()).then(|| data.into());
                return Ok(ScriptValue::Nil);
            }
            ("UserInputService", "WasKeyPressed") => {
                return Ok(ScriptValue::Boolean(self.pressed.contains(x.text()?)))
            }
            ("UserInputService", "IsKeyDown") => {
                return Ok(ScriptValue::Boolean(self.keys.contains(x.text()?)))
            }
            ("UserInputService", "GetMouseDelta") => {
                return Ok(ScriptValue::Vector([self.delta[0], self.delta[1], 0.]))
            }
            ("CollectionService", "AddTag" | "RemoveTag" | "GetTags" | "HasTag") => {
                x.id()?;
                return self.call(x, k, &a[1..]);
            }
            ("CollectionService", "GetTagged") => {
                let key = x.text()?;
                return Ok(ScriptValue::List(
                    descendants(&self.d, self.d.root(), true)
                        .into_iter()
                        .filter(|&i| self.d.tags(i).is_ok_and(|s| s.contains(key)))
                        .map(ScriptValue::obj)
                        .collect(),
                ));
            }
            ("Debris", "AddItem") => self
                .systems
                .debris
                .push((self.time + y.num().unwrap_or(10.), x.id()?)),
            ("HttpService", _) => return http(k, x),
            ("BindableFunction", "Invoke")
            | ("RemoteFunction", "InvokeServer" | "InvokeClient") => {
                let event = match k {
                    "InvokeServer" => "OnServerInvoke",
                    "InvokeClient" => "OnClientInvoke",
                    _ => "OnInvoke",
                }
                .to_string();
                let remote = s == "RemoteFunction" && self.bridged;
                if !remote && !self.has_listener(&t.key()?, &event) {
                    return Err("no invoke handler".into());
                }
                self.systems.next += 1;
                let n = self.systems.next;
                let mut args = vec![ScriptValue::Number(n as f64)];
                if k == "InvokeServer" {
                    args.push(self.local())
                }
                if k == "InvokeClient" && (*x == ScriptValue::Nil || *x != self.local()) {
                    return Err("expected player".into());
                }
                args.extend_from_slice(&a[usize::from(k == "InvokeClient")..]);
                if remote {
                    self.send(t.key()?, &event, &args)
                } else {
                    self.fire(t.key()?, &event, &args)
                }
                return Ok(ScriptValue::Ref(Key::Reply(n)));
            }
            ("BindableFunction" | "RemoteFunction", "Respond" | "Reject") => {
                let mut result = vec![ScriptValue::Boolean(k == "Respond")];
                result.extend_from_slice(&a[1..]);
                let key = Key::Reply(x.num()? as u64);
                if s == "RemoteFunction" {
                    self.send(key, "Result", &result)
                } else {
                    self.fire(key, "Result", &result)
                }
            }
            ("BindableEvent", "Fire") => self.fire(t.key()?, "Event", a),
            ("RemoteEvent" | "UnreliableRemoteEvent", "FireServer") => {
                let mut args = vec![self.local()];
                args.extend_from_slice(a);
                self.send(t.key()?, "OnServerEvent", &args)
            }
            ("RemoteEvent" | "UnreliableRemoteEvent", "FireClient" | "FireAllClients") => {
                let mut to = None;
                if k == "FireClient" {
                    let joined = x
                        .id()
                        .ok()
                        .filter(|&p| self.networked && self.d.class(p) == Some(C::Player));
                    if joined.is_none() && (*x == ScriptValue::Nil || *x != self.local()) {
                        return Err("expected player".into());
                    }
                    to = joined;
                }
                self.send_to(
                    to,
                    t.key()?,
                    "OnClientEvent",
                    &a[usize::from(k == "FireClient")..],
                )
            }
            ("TweenService", "Create") => {
                let duration = tween_duration(y)?;
                let ScriptValue::Map(end) = arg(a, 2) else {
                    return Err("expected goal dictionary".into());
                };
                let mut fields = vec![];
                for (k, v) in end {
                    let start = self.get(x, k)?;
                    interpolate(&start, v, 0.)?;
                    fields.push((k.clone(), start, v.clone()))
                }
                return Ok(self.allocate(Virtual::Tween {
                    target: x.id()?,
                    fields,
                    duration,
                    elapsed: 0.,
                    state: "Begin",
                }));
            }
            ("SoundService", "PlayLocalSound") if self.d.class(x.id()?) == Some(C::Sound) => {
                self.sound(x.id()?, "Play")?
            }
            ("Sound", "Play" | "Pause" | "Resume" | "Stop") => self.sound(t.id()?, k)?,
            ("Terrain", "FillBlock" | "FillBall" | "FillCylinder" | "Clear") => {
                self.edit_terrain(t.id()?, k, a)?
            }
            ("Terrain", "CountCells") => {
                return Ok(ScriptValue::Number(
                    purna_core::terrain::shared(&self.d, t.id()?).len() as f64,
                ))
            }
            ("Terrain", "ReadVoxel") => {
                return Ok(purna_core::terrain::shared(&self.d, t.id()?)
                    .material_at(x.vec()?)
                    .map_or(ScriptValue::String("Air".into()), |m| {
                        ScriptValue::String(purna_core::MATERIALS[usize::from(m)].into())
                    }))
            }
            ("Teams", "GetTeams") => {
                let teams = self.d.service(C::Teams);
                return Ok(ScriptValue::List(
                    self.d
                        .children(teams)
                        .iter()
                        .copied()
                        .filter(|&i| self.d.class(i) == Some(C::Team))
                        .map(ScriptValue::obj)
                        .collect(),
                ));
            }
            ("Team", "GetPlayers") => return Ok(self.team_players(t.id()?)),
            ("Humanoid", "ApplyDescription") => self.apply_description(t.id()?, x.id()?)?,
            ("Humanoid", "GetAppliedDescription") => {
                return Ok(ScriptValue::obj(self.applied_description(t.id()?)?))
            }
            ("SoundService", "SetListener") => {
                x.num()?;
                self.listener = vec![x.clone(), y.clone()];
            }
            ("SoundService", "GetListener") => {
                return Ok(ScriptValue::List(if self.listener.is_empty() {
                    // Enum.ListenerType.Camera
                    vec![ScriptValue::Number(0.)]
                } else {
                    self.listener.clone()
                }));
            }
            ("TextBox", "CaptureFocus") => self.move_focus(Some(t.id()?), false),
            ("TextBox", "ReleaseFocus") => {
                if self.focus == Some(t.id()?) {
                    self.move_focus(None, false)
                }
            }
            ("TextBox", "IsFocused") => {
                return Ok(ScriptValue::Boolean(self.focus == Some(t.id()?)))
            }
            ("ParticleEmitter", "Emit" | "Clear" | "GetParticleCount") => {
                let i = t.id()?;
                let life = self.num(i, "Lifetime");
                let e = self.systems.particles.entry(i).or_default();
                match k {
                    "Clear" => *e = Emitter::default(),
                    "Emit" => e.emit(
                        &self.d,
                        i,
                        life,
                        x.num().unwrap_or(1.).clamp(0., 100000.) as u32,
                        false,
                    ),
                    _ => {
                        return Ok(ScriptValue::Number(
                            e.batches.iter().map(|b| u64::from(b.count)).sum::<u64>() as f64,
                        ))
                    }
                }
            }
            ("Humanoid" | "Animator" | "AnimationController", "LoadAnimation") => {
                let i = t.id()?;
                let anim = x.id()?;
                if self.d.class(anim) != Some(C::Animation) {
                    return Err("expected Animation".into());
                }
                let animator = if s == "Animator" {
                    i
                } else if let Some(an) = self.d.child(i, "Animator") {
                    an
                } else {
                    self.construct(
                        "Instance",
                        "new",
                        &[ScriptValue::String("Animator".into()), t.clone()],
                    )?
                    .id()?
                };
                let mut values = HashMap::new();
                for name in ["Length", "Looped", "Priority"] {
                    values.insert(
                        name.into(),
                        self.d
                            .property(anim, name)
                            .map(ScriptValue::from)
                            .unwrap_or_default(),
                    );
                }
                values.insert("Animation".into(), x.clone());
                // An imported clip with this name supplies the real length.
                if let Some(length) = self.clip_length(animator, anim) {
                    values.insert("Length".into(), ScriptValue::Number(length));
                }
                values.insert("IsPlaying".into(), ScriptValue::Boolean(false));
                for (key, v) in [
                    ("Speed", 1.),
                    ("WeightCurrent", 0.),
                    ("WeightTarget", 1.),
                    ("TimePosition", 0.),
                ] {
                    values.insert(key.into(), ScriptValue::Number(v));
                }
                return Ok(self.allocate(Virtual::Track {
                    animator,
                    values,
                    fade: 0.,
                    stopping: false,
                }));
            }
            ("Animator", "StepAnimations") => {
                let dt = x.num()?;
                if dt < 0. {
                    return Err("negative animation step".into());
                }
                self.advance_objects(dt, id)?;
                self.apply_tracks()?;
            }
            ("Animator" | "Humanoid", "GetPlayingAnimationTracks") => {
                let owner = if s == "Animator" {
                    id
                } else {
                    self.d.child(t.id()?, "Animator")
                };
                return Ok(ScriptValue::List(
                    self.systems
                        .objects
                        .iter()
                        .filter_map(|(&n, v)| match v {
                            Virtual::Track {
                                animator, values, ..
                            } if Some(*animator) == owner
                                && values["IsPlaying"] == ScriptValue::Boolean(true) =>
                            {
                                Some(ScriptValue::Ref(Key::Virtual(n)))
                            }
                            _ => None,
                        })
                        .collect(),
                ));
            }
            _ => return self.game_call(id.ok_or_else(|| format!("invalid {s}.{k}"))?, k, a),
        }
        Ok(ScriptValue::Nil)
    }
    fn sound(&mut self, i: Id, k: &str) -> ApiResult<()> {
        let playing = matches!(k, "Play" | "Resume");
        let active = self.systems.sounds.contains(&i);
        if k == "Pause" && !active {
            return Ok(());
        }
        // `active` alone is not enough: the other VM may have ended the sound already.
        if playing && active && self.flag(i, "Playing") {
            if k == "Resume" {
                return Ok(());
            }
            // As in Roblox, `Play` on a playing sound starts it again.
            self.d.set_property(i, "TimePosition", Value::Number(0.))?;
        }
        let k = if playing {
            if self.systems.paused.contains(&i) {
                "Resume"
            } else {
                "Play"
            }
        } else {
            k
        };
        self.d.set_property(i, "Playing", Value::Bool(playing))?;
        if playing {
            self.systems.sounds.insert(i);
        } else {
            self.systems.sounds.remove(&i);
        }
        if k == "Pause" {
            self.systems.paused.insert(i);
        } else {
            self.systems.paused.remove(&i);
        }
        if matches!(k, "Stop" | "End") {
            self.d.set_property(i, "TimePosition", Value::Number(0.))?
        }
        self.fire(
            Key::Obj(i),
            match k {
                "Play" => "Played",
                "Pause" => "Paused",
                "Resume" => "Resumed",
                "End" => "Ended",
                _ => "Stopped",
            },
            &[self.get(&ScriptValue::obj(i), "SoundId")?],
        );
        Ok(())
    }
    fn virtual_call(&mut self, i: u64, k: &str, a: &[ScriptValue]) -> ApiResult<ScriptValue> {
        let key = Key::Virtual(i);
        let x = arg(a, 0);
        match self.systems.objects.get_mut(&i).ok_or("invalid handle")? {
            Virtual::Tween { state, elapsed, .. } => match k {
                "Play" => *state = "Playing",
                "Pause" => *state = "Paused",
                "Cancel" => {
                    *elapsed = 0.;
                    *state = "Cancelled";
                    self.fire(key, "Completed", &[ScriptValue::String("Cancelled".into())])
                }
                _ => return Err("invalid tween method".into()),
            },
            Virtual::Track {
                values: v,
                animator,
                fade,
                stopping,
            } => match k {
                "Play" => {
                    *stopping = false;
                    *fade = x.num().unwrap_or(0.1);
                    let w = arg(a, 1).num().unwrap_or(1.);
                    let owner = *animator;
                    v.insert("WeightTarget".into(), ScriptValue::Number(w));
                    v.insert(
                        "WeightCurrent".into(),
                        ScriptValue::Number(if *fade > 0. { 0. } else { w }),
                    );
                    v.insert(
                        "Speed".into(),
                        ScriptValue::Number(arg(a, 2).num().unwrap_or(1.)),
                    );
                    if v["IsPlaying"] == ScriptValue::Boolean(true) {
                        return Ok(ScriptValue::Nil);
                    }
                    v.insert("IsPlaying".into(), ScriptValue::Boolean(true));
                    let start = if v["Speed"].num()? < 0. {
                        v["Length"].num()?
                    } else {
                        0.
                    };
                    v.insert("TimePosition".into(), ScriptValue::Number(start));
                    self.fire(Key::Obj(owner), "AnimationPlayed", &[ScriptValue::Ref(key)])
                }
                "Stop" | "Destroy" => {
                    let destroy = k == "Destroy";
                    let running = v["IsPlaying"] == ScriptValue::Boolean(true);
                    let notify = running && !*stopping;
                    if notify || destroy {
                        *fade = if destroy { 0. } else { x.num().unwrap_or(0.1) };
                        *stopping = true;
                        v.insert("WeightTarget".into(), ScriptValue::Number(0.));
                        let immediate = *fade <= 0.;
                        if immediate {
                            v.insert("IsPlaying".into(), ScriptValue::Boolean(false));
                            v.insert("WeightCurrent".into(), ScriptValue::Number(0.));
                        }
                        if notify {
                            self.fire(key.clone(), "Stopped", &[]);
                        }
                        if running && immediate {
                            self.fire(key, "Ended", &[]);
                        }
                        if destroy {
                            self.systems.objects.remove(&i);
                        }
                    }
                }
                "AdjustSpeed" => {
                    v.insert("Speed".into(), ScriptValue::Number(x.num()?));
                }
                "AdjustWeight" => {
                    *fade = arg(a, 1).num().unwrap_or(0.1);
                    v.insert("WeightTarget".into(), ScriptValue::Number(x.num()?));
                }
                _ => return Err("invalid track method".into()),
            },
        }
        Ok(ScriptValue::Nil)
    }
    fn detonate(&mut self, id: Id) -> ApiResult<()> {
        let origin = self.vector(id, "Position");
        let radius = (self.num(id, "BlastRadius") as f32).clamp(0., 1000.);
        let pressure = (self.num(id, "BlastPressure") as f32).clamp(0., 1e7);
        if radius <= 0. {
            return Ok(());
        }
        if self.flag(id, "Visible") {
            self.systems
                .particles
                .entry(id)
                .or_default()
                .emit(&self.d, id, 0.7, 64, true);
        }
        for part in descendants(&self.d, self.d.service(C::Workspace), true) {
            if !self.d.class(part).is_some_and(C::is_base_part) {
                continue;
            }
            let delta = self.vector(part, "Position") - origin;
            let distance = delta.length();
            if distance > radius {
                continue;
            }
            self.mirror(
                id,
                "Hit",
                &[ScriptValue::obj(part), ScriptValue::Number(distance.into())],
            );
            if pressure <= 0.
                || self.protected_by_field(part)
                || self.flag(part, "Anchored")
                || self.d.property(part, "AssemblyLinearVelocity").is_none()
            {
                continue;
            }
            let dir = delta.try_normalize().unwrap_or(glam::Vec3::Y);
            let velocity = self.vector(part, "AssemblyLinearVelocity")
                + dir * (pressure * 0.0001 * (1. - distance / radius));
            self.d.set_property(
                part,
                "AssemblyLinearVelocity",
                Value::Vector3(velocity.to_array()),
            )?;
        }
        Ok(())
    }
    pub fn advance(&mut self, dt: f64) -> ApiResult<()> {
        for (due, i) in std::mem::take(&mut self.systems.debris) {
            if self.time >= due {
                if !self.d.protected_tree(i) {
                    let _ = self.d.destroy(i);
                }
            } else {
                self.systems.debris.push((due, i))
            }
        }
        self.systems
            .explosions
            .retain(|&id| self.d.class(id).is_some());
        self.systems
            .particles
            .retain(|&i, _| self.d.class(i).is_some());
        for &i in self.systems.effects.effects(&self.d).iter() {
            match self.d.class(i) {
                Some(C::CurveAnimation | C::KeyframeSequence)
                    if self.flag(i, "Playing") && !(self.bridged && self.context == "Server") =>
                {
                    self.advance_timeline(i, dt)?
                }
                Some(C::Explosion) if !self.systems.passive_effects => {
                    if self.systems.explosions.insert(i) {
                        self.detonate(i)?;
                    } else if let Some(e) = self.systems.particles.get_mut(&i) {
                        e.batches.retain_mut(|b| {
                            b.age += dt as f32;
                            b.age < b.lifetime
                        });
                    }
                }
                Some(C::BodyColors) if !self.systems.passive_effects => {
                    self.apply_body_colors(i)?
                }
                Some(C::Sound) => {
                    let playing = self.flag(i, "Playing");
                    if playing != self.systems.sounds.contains(&i) {
                        self.sound(i, if playing { "Play" } else { "Pause" })?
                    }
                    if playing && !(self.bridged && self.context == "Server") {
                        let mut pos =
                            self.num(i, "TimePosition") + dt * self.num(i, "PlaybackSpeed");
                        let len = self.num(i, "TimeLength");
                        if len > 0. && pos >= len {
                            if !self.flag(i, "Looped") {
                                self.sound(i, "End")?;
                                continue;
                            }
                            pos %= len;
                            self.fire(Key::Obj(i), "DidLoop", &[])
                        }
                        self.d.set_property(i, "TimePosition", Value::Number(pos))?
                    }
                }
                Some(c @ (C::ParticleEmitter | C::Fire | C::Smoke | C::Sparkles)) => {
                    let (rate, life) = emission(&self.d, i, c);
                    let elapsed = dt * self.num(i, "TimeScale").clamp(0., 10.);
                    let enabled = self.flag(i, "Enabled");
                    let e = self.systems.particles.entry(i).or_default();
                    e.batches.retain_mut(|b| {
                        b.age += elapsed as f32;
                        b.age < b.lifetime
                    });
                    if enabled {
                        e.fraction += elapsed * rate;
                        let count = e.fraction as u32;
                        e.fraction -= f64::from(count);
                        e.emit(&self.d, i, life, count, true);
                    }
                }
                _ => (),
            }
        }
        self.advance_objects(dt, None)?;
        self.apply_tracks()?;
        if self.context == "Server" {
            self.loop_rigs(dt)?;
        }
        Ok(())
    }
    fn advance_objects(&mut self, dt: f64, only_animator: Option<Id>) -> ApiResult<()> {
        let mut changes = vec![];
        let mut signals = vec![];
        for (&i, v) in &mut self.systems.objects {
            match v {
                Virtual::Tween {
                    target,
                    fields,
                    duration,
                    elapsed,
                    state,
                } if only_animator.is_none() && *state == "Playing" => {
                    *elapsed += dt;
                    let f = if *duration > 0. {
                        (*elapsed / *duration).min(1.)
                    } else {
                        1.
                    };
                    for (k, x, y) in fields {
                        changes.push((*target, k.clone(), interpolate(x, y, f)?))
                    }
                    if f >= 1. {
                        *state = "Completed";
                        signals.push((
                            i,
                            "Completed",
                            vec![ScriptValue::String("Completed".into())],
                        ))
                    }
                }
                Virtual::Track {
                    values: v,
                    fade,
                    stopping,
                    animator,
                } if only_animator.is_none_or(|owner| owner == *animator)
                    && v["IsPlaying"] == ScriptValue::Boolean(true) =>
                {
                    let speed = v["Speed"].num()?;
                    let mut pos = v["TimePosition"].num()? + dt * speed;
                    let len = v["Length"].num()?;
                    let weight = v["WeightCurrent"].num()?;
                    let next = v["WeightTarget"].num()?;
                    v.insert(
                        "WeightCurrent".into(),
                        ScriptValue::Number(if *fade <= dt {
                            next
                        } else {
                            weight + (next - weight) * dt / *fade
                        }),
                    );
                    *fade -= dt;
                    if *stopping {
                        if *fade <= 0. {
                            v.insert("IsPlaying".into(), ScriptValue::Boolean(false));
                            signals.push((i, "Ended", vec![]));
                        }
                    } else if len > 0. && ((speed > 0. && pos >= len) || (speed < 0. && pos <= 0.))
                    {
                        if v["Looped"] == ScriptValue::Boolean(true) {
                            pos = pos.rem_euclid(len);
                            signals.push((i, "DidLoop", vec![]))
                        } else {
                            pos = pos.clamp(0., len);
                            v.insert("IsPlaying".into(), ScriptValue::Boolean(false));
                            signals.push((i, "Stopped", vec![]));
                            signals.push((i, "Ended", vec![]))
                        }
                    }
                    v.insert("TimePosition".into(), ScriptValue::Number(pos));
                }
                _ => (),
            }
        }
        for (i, k, v) in changes {
            if self.d.class(i).is_some() {
                self.set(&ScriptValue::obj(i), &k, v)?
            }
        }
        for (i, k, a) in signals {
            self.fire(Key::Virtual(i), k, &a)
        }
        Ok(())
    }
}
fn tween_duration(y: &ScriptValue) -> ApiResult<f64> {
    if matches!(y, ScriptValue::Map(_)) {
        y.field("Time").num()
    } else {
        y.num()
    }
}
fn interpolate(x: &ScriptValue, y: &ScriptValue, t: f64) -> ApiResult<ScriptValue> {
    Ok(match (x, y) {
        (ScriptValue::Number(a), ScriptValue::Number(b)) => ScriptValue::Number(a + (b - a) * t),
        (ScriptValue::Vector(a), ScriptValue::Vector(b)) => {
            ScriptValue::Vector(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t as f32))
        }
        (ScriptValue::Frame(a), ScriptValue::Frame(b)) => {
            ScriptValue::Frame(Frame(a.0.lerp(b.0, t as f32), a.1.slerp(b.1, t as f32)))
        }
        _ => return Err("unsupported tween".into()),
    })
}

/// A material name or index; `"Air"` erases.
fn terrain_material(v: &ScriptValue) -> ApiResult<Option<u8>> {
    if let ScriptValue::String(name) = v {
        if name == "Air" {
            return Ok(None);
        }
        return purna_core::MATERIALS
            .iter()
            .position(|m| m == name)
            .map(|i| Some(i as u8))
            .ok_or_else(|| "unknown material".into());
    }
    let n = v.num()?;
    if n >= 0. && n.fract() == 0. && (n as usize) < purna_core::MATERIALS.len() {
        Ok(Some(n as u8))
    } else {
        Err("unknown material".into())
    }
}
impl Api {
    fn edit_terrain(&mut self, id: Id, k: &str, a: &[ScriptValue]) -> ApiResult<()> {
        let mut voxels = purna_core::terrain::read(&self.d, id);
        let frame = |v: &ScriptValue| match v {
            ScriptValue::Frame(f) => {
                let axes = [glam::Vec3::X, glam::Vec3::Y, glam::Vec3::Z]
                    .map(|axis| (f.1 * axis).to_array());
                Ok((f.0.to_array(), axes))
            }
            _ => Err("expected CFrame"),
        };
        match k {
            "FillBlock" => {
                let (center, axes) = frame(arg(a, 0))?;
                voxels.fill_block(center, axes, arg(a, 1).vec()?, terrain_material(arg(a, 2))?)?
            }
            "FillBall" if matches!(a.get(3), Some(ScriptValue::Boolean(true))) => {
                voxels.paint_ball(
                    arg(a, 0).vec()?,
                    arg(a, 1).num()? as f32,
                    terrain_material(arg(a, 2))?.ok_or("paint needs a solid material")?,
                )?;
            }
            "FillBall" => voxels.fill_ball(
                arg(a, 0).vec()?,
                arg(a, 1).num()? as f32,
                terrain_material(arg(a, 2))?,
            )?,
            "FillCylinder" => {
                let (center, axes) = frame(arg(a, 0))?;
                voxels.fill_cylinder(
                    center,
                    axes,
                    arg(a, 1).num()? as f32,
                    arg(a, 2).num()? as f32,
                    terrain_material(arg(a, 3))?,
                )?
            }
            _ => voxels = Default::default(),
        }
        self.d
            .set_property(id, "Voxels", Value::Text(voxels.encode()))?;
        Ok(())
    }
}

impl Api {
    fn has_rig(&self, id: Id) -> bool {
        self.d.asset(id).is_some_and(|a| a.rig.is_some())
    }
    /// The rigged MeshParts an Animator drives: its parent, or the MeshParts of the character or
    /// model that holds its Humanoid / AnimationController.
    fn animated_parts(&self, animator: Id) -> Vec<Id> {
        let Some(mut owner) = self.d.parent(animator) else {
            return vec![];
        };
        if matches!(
            self.d.class(owner),
            Some(C::Humanoid | C::AnimationController)
        ) {
            owner = self.d.parent(owner).unwrap_or(owner);
        }
        if self.has_rig(owner) {
            return vec![owner];
        }
        descendants(&self.d, owner, true)
            .into_iter()
            .filter(|&i| self.has_rig(i))
            .collect()
    }
    fn clip_name(&self, animation: Id) -> Option<String> {
        match self.d.property(animation, "AnimationId") {
            Some(Value::Text(name)) if !name.is_empty() => Some(name.clone()),
            _ => None,
        }
    }
    fn clip_length(&self, animator: Id, animation: Id) -> Option<f64> {
        let name = self.clip_name(animation)?;
        self.animated_parts(animator).into_iter().find_map(|part| {
            let rig = self.d.asset(part)?.rig.as_ref()?;
            rig.clip(&name).map(|c| f64::from(c.duration))
        })
    }
    /// Writes each playing track into the pose properties; higher priority wins.
    fn apply_tracks(&mut self) -> ApiResult<()> {
        let mut playing = vec![];
        let mut idle = vec![];
        for (&key, object) in &self.systems.objects {
            let Virtual::Track {
                animator, values, ..
            } = object
            else {
                continue;
            };
            if values.get("IsPlaying") == Some(&ScriptValue::Boolean(true)) {
                let number = |k: &str| values.get(k).and_then(|v| v.num().ok()).unwrap_or(0.);
                if let Some(Ok(animation)) = values.get("Animation").map(ScriptValue::id) {
                    playing.push((
                        number("Priority"),
                        key,
                        *animator,
                        animation,
                        number("TimePosition"),
                        number("WeightCurrent"),
                    ));
                }
            } else if self.systems.driven.contains_key(&key) {
                idle.push(key);
            }
        }
        for key in idle {
            for part in self.systems.driven.remove(&key).unwrap_or_default() {
                if self.d.class(part).is_some() {
                    self.d
                        .set_property(part, "AnimationClip", Value::Text(String::new()))?;
                    self.d
                        .set_property(part, "AnimationLayers", Value::Text(String::new()))?;
                }
            }
        }
        playing.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut mixes: std::collections::BTreeMap<Id, Vec<purna_core::anim::Layer>> =
            Default::default();
        for (priority, key, animator, animation, time, weight) in playing {
            let Some(name) = self.clip_name(animation) else {
                continue;
            };
            let parts: Vec<Id> = self
                .animated_parts(animator)
                .into_iter()
                .filter(|&p| {
                    self.d
                        .asset(p)
                        .and_then(|a| a.rig.as_ref())
                        .is_some_and(|r| r.clip(&name).is_some())
                })
                .collect();
            for &part in &parts {
                mixes
                    .entry(part)
                    .or_default()
                    .push(purna_core::anim::Layer {
                        priority,
                        weight: weight as f32,
                        time: time as f32,
                        clip: name.clone(),
                    });
                self.d
                    .set_property(part, "AnimationPlaying", Value::Bool(false))?;
                self.d
                    .set_property(part, "AnimationClip", Value::Text(name.clone()))?;
                self.d
                    .set_property(part, "AnimationTime", Value::Number(time))?;
            }
            if !parts.is_empty() {
                self.systems.driven.insert(key, parts);
            }
        }
        // A single full-weight track stays on the cheap path through `AnimationClip`.
        for (part, layers) in mixes {
            let text = if matches!(layers.as_slice(), [only] if only.weight >= 0.999) {
                String::new()
            } else {
                purna_core::anim::format_layers(&layers)
            };
            self.d
                .set_property(part, "AnimationLayers", Value::Text(text))?;
        }
        Ok(())
    }
    /// `MeshPart.AnimationPlaying`: advance the clip without a track.
    fn loop_rigs(&mut self, dt: f64) -> ApiResult<()> {
        let revision = self.d.tree_revision();
        if let Some((tree, _)) = &mut self.systems.rigged {
            if self.d.only_part_appends_since(*tree) {
                *tree = revision;
            }
        }
        if self.systems.rigged.as_ref().is_none_or(|r| r.0 != revision) {
            let parts = descendants(&self.d, self.d.service(C::Workspace), true)
                .into_iter()
                .filter(|&i| self.has_rig(i))
                .collect();
            self.systems.rigged = Some((revision, parts));
        }
        let parts = self
            .systems
            .rigged
            .as_ref()
            .map(|r| r.1.clone())
            .unwrap_or_default();
        for part in parts {
            if !self.flag(part, "AnimationPlaying") {
                continue;
            }
            let speed = self.num(part, "AnimationSpeed").clamp(-100., 100.);
            let next = self.num(part, "AnimationTime") + dt * speed;
            let duration = self.d.asset(part).and_then(|a| {
                let rig = a.rig.as_ref()?;
                let clip = match self.d.property(part, "AnimationClip") {
                    Some(Value::Text(name)) => rig.clip(name),
                    _ => None,
                };
                clip.map(|c| f64::from(c.duration))
            });
            if let Some(duration) = duration.filter(|d| *d > 0.) {
                let time = if self.flag(part, "AnimationLooped") {
                    next.rem_euclid(duration)
                } else {
                    if (speed > 0. && next >= duration) || (speed < 0. && next <= 0.) {
                        self.d
                            .set_property(part, "AnimationPlaying", Value::Bool(false))?;
                    }
                    next.clamp(0., duration)
                };
                self.d
                    .set_property(part, "AnimationTime", Value::Number(time))?;
            }
        }
        Ok(())
    }
}

impl Api {
    /// `PathfindingService`: paths, sight and hearing for scripted characters.
    fn navigation(&mut self, k: &str, a: &[ScriptValue]) -> ApiResult<ScriptValue> {
        use glam::{EulerRot, Quat, Vec3};
        let x = arg(a, 0);
        let y = arg(a, 1);
        let positive = |v: &ScriptValue, default: f32| match v.num() {
            Ok(n) if n > 0. => n as f32,
            _ => default,
        };
        match k {
            "MakeNoise" => {
                let now = self.time;
                self.systems.noises.retain(|n| now - n.0 < 2.);
                if self.systems.noises.len() < 64 {
                    let radius = positive(y, 30.);
                    self.systems.noises.push((now, x.vec()?, radius));
                }
                Ok(ScriptValue::Nil)
            }
            "Hear" => {
                let ear = Vec3::from_array(x.vec()?);
                let now = self.time;
                let heard = self
                    .systems
                    .noises
                    .iter()
                    .rev()
                    .find(|n| now - n.0 < 2. && ear.distance(Vec3::from_array(n.1)) <= n.2);
                Ok(heard.map_or(ScriptValue::Nil, |n| ScriptValue::Vector(n.1)))
            }
            "CanSee" => {
                let (eye, target) = (x.id()?, y.id()?);
                let range = positive(arg(a, 2), 60.);
                let fov = positive(arg(a, 3), 120.).to_radians();
                let rotation =
                    purna_core::gui::vector(&self.d, eye, "Rotation").map(f32::to_radians);
                let turn = Quat::from_euler(EulerRot::XYZ, rotation[0], rotation[1], rotation[2]);
                let ignore = self.bodies_of(&[eye, target]);
                self.world.refresh_queries(&self.d);
                Ok(ScriptValue::Boolean(self.world.line_of_sight(
                    purna_core::gui::vector(&self.d, eye, "Position"),
                    (turn * Vec3::NEG_Z).to_array(),
                    purna_core::gui::vector(&self.d, target, "Position"),
                    (range, fov),
                    &ignore,
                )))
            }
            _ => {
                let mut agent = purna_physics::Agent::default();
                let options = arg(a, 2);
                let mut ignore = Default::default();
                if let ScriptValue::Map(_) = options {
                    agent.radius = positive(options.field("AgentRadius"), agent.radius);
                    agent.height = positive(options.field("AgentHeight"), agent.height);
                    agent.step = positive(options.field("AgentStep"), agent.step);
                    agent.jump = positive(options.field("AgentJumpHeight"), 0.);
                    agent.max_slope = positive(options.field("AgentMaxSlope"), 45.)
                        .min(89.)
                        .to_radians();
                    if let Ok(id) = options.field("Ignore").id() {
                        ignore = self.bodies_of(&[id]);
                    }
                }
                self.world.refresh_queries(&self.d);
                let path = self.world.find_path(x.vec()?, y.vec()?, &agent, &ignore);
                Ok(ScriptValue::List(
                    path.into_iter().map(ScriptValue::Vector).collect(),
                ))
            }
        }
    }
    /// Each instance, plus the whole character model when it belongs to one.
    fn bodies_of(&self, ids: &[Id]) -> std::collections::BTreeSet<Id> {
        let mut found = std::collections::BTreeSet::new();
        for &id in ids {
            let model = self
                .d
                .parent(id)
                .filter(|&p| self.d.class(p) == Some(C::Model));
            for root in [Some(id), model].into_iter().flatten() {
                found.insert(root);
                found.extend(descendants(&self.d, root, true));
            }
        }
        found
    }
}
