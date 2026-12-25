// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Session services. Virtual handles do not change persisted class IDs.
use super::*;
use serde_json::Value as Json;
#[derive(Default)]
pub(super) struct Systems {
    next: u64,
    objects: HashMap<u64, Virtual>,
    debris: Vec<(f64, Id)>,
    paused: HashSet<Id>,
    particles: HashMap<Id, Emitter>,
    sounds: HashSet<Id>,
}
#[derive(Default)]
struct Emitter {
    fraction: f64,
    batches: Vec<(f64, u32)>,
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
            ("RemoteEvent", "FireServer") => {
                let mut args = vec![self.local()];
                args.extend_from_slice(a);
                self.send(t.key()?, "OnServerEvent", &args)
            }
            ("RemoteEvent", "FireClient" | "FireAllClients") => {
                if k == "FireClient" && (*x == ScriptValue::Nil || *x != self.local()) {
                    return Err("expected player".into());
                }
                self.send(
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
                    purna_core::terrain::read(&self.d, t.id()?).len() as f64,
                ))
            }
            ("Terrain", "ReadVoxel") => {
                return Ok(purna_core::terrain::read(&self.d, t.id()?)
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
                }))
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
                    "Clear" => e.batches.clear(),
                    "Emit" => e.batches.push((
                        self.time + life,
                        x.num().unwrap_or(1.).clamp(0., 100000.) as u32,
                    )),
                    _ => {
                        return Ok(ScriptValue::Number(
                            e.batches.iter().map(|b| u64::from(b.1)).sum::<u64>() as f64,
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
        if playing && active || k == "Pause" && !active {
            return Ok(());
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
                    v.insert("TimePosition".into(), ScriptValue::Number(0.));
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
        for i in descendants(&self.d, self.d.root(), true) {
            match self.d.class(i) {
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
                Some(C::ParticleEmitter) => {
                    let rate = if self.flag(i, "Enabled") {
                        self.num(i, "Rate")
                    } else {
                        0.
                    };
                    let life = self.num(i, "Lifetime");
                    let e = self.systems.particles.entry(i).or_default();
                    e.batches.retain(|b| b.0 > self.time);
                    e.fraction += dt * rate;
                    let count = e.fraction as u32;
                    if count > 0 {
                        e.fraction -= count as f64;
                        e.batches.push((self.time + life, count))
                    }
                }
                _ => (),
            }
        }
        self.advance_objects(dt, None)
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
                    let mut pos = v["TimePosition"].num()? + dt * v["Speed"].num()?;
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
                    } else if len > 0. && pos >= len {
                        if v["Looped"] == ScriptValue::Boolean(true) {
                            pos %= len;
                            signals.push((i, "DidLoop", vec![]))
                        } else {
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
