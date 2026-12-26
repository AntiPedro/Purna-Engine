//! Authoritative multiplayer over TCP.
//!
//! The server owns the scene and runs the server scripts. Clients send inputs and remote
//! events, never positions or identities; the server moves one input per client per tick, so
//! sending faster does not move a character faster. Workspace and ReplicatedStorage objects
//! are replicated (not scripts, terrain voxels or mesh data). A client predicts its own
//! character with the same movement step and replays unacknowledged inputs, and shows other
//! objects a few ticks in the past, interpolated.
use super::*;
use purna_core::ClassName as C;
use purna_physics::{CharacterState, World};
use purna_script::Remote;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

/// Seconds simulated per network tick.
pub const TICK: f32 = 1. / 60.;
/// Remote objects are drawn this many ticks behind the newest snapshot.
pub const DELAY: f32 = 3.;
const CLIENT_FRAME: usize = 64 << 10;
const SERVER_FRAME: usize = 16 << 20;
const MAX_CLIENTS: usize = 32;
/// Inputs kept while waiting for their tick; older ones are dropped.
const INPUT_QUEUE: usize = 6;
/// Remote events accepted per client per second.
const REMOTE_RATE: f32 = 30.;

type Error = Box<dyn std::error::Error>;

#[derive(Serialize, Deserialize, Debug)]
pub enum ToServer {
    Input {
        seq: u32,
        direction: [f32; 2],
        jump: bool,
    },
    Remote {
        path: String,
        args: Vec<Value>,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum Parent {
    Service(C),
    Object(u32),
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum ToClient {
    Welcome {
        character: u32,
    },
    State {
        tick: u32,
        ack: u32,
        position: [f32; 3],
        vertical: f32,
        grounded: bool,
    },
    Spawn {
        id: u32,
        parent: Parent,
        class: C,
        name: String,
        props: Vec<(String, Value)>,
    },
    Set {
        id: u32,
        key: String,
        value: Value,
    },
    Despawn {
        id: u32,
    },
    Remote {
        path: String,
        args: Vec<Value>,
    },
}

/// Length-prefixed RON frames over a non-blocking socket.
struct Conn {
    stream: TcpStream,
    inbox: Vec<u8>,
    outbox: Vec<u8>,
    closed: bool,
}

impl Conn {
    fn new(stream: TcpStream) -> std::io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            inbox: vec![],
            outbox: vec![],
            closed: false,
        })
    }
    fn send(&mut self, message: &impl Serialize) {
        if let Ok(text) = ron::to_string(message) {
            self.outbox.extend((text.len() as u32).to_le_bytes());
            self.outbox.extend(text.into_bytes());
        }
    }
    fn flush(&mut self) {
        while !self.outbox.is_empty() && !self.closed {
            match self.stream.write(&self.outbox) {
                Ok(0) => self.closed = true,
                Ok(n) => drop(self.outbox.drain(..n)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
        // A peer that stops reading is dropped instead of buffering without bound.
        self.closed |= self.outbox.len() > 4 * SERVER_FRAME;
    }
    /// Complete messages received so far. Oversized or malformed input closes the connection.
    fn receive<T: DeserializeOwned>(&mut self, limit: usize) -> Vec<T> {
        let mut chunk = [0; 8192];
        while !self.closed && self.inbox.len() <= limit + 4 {
            match self.stream.read(&mut chunk) {
                Ok(0) => self.closed = true,
                Ok(n) => self.inbox.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
        let mut out = vec![];
        let mut at = 0;
        while let Some(header) = self.inbox.get(at..at + 4) {
            let size = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
            if size > limit {
                self.closed = true;
                break;
            }
            let Some(body) = self.inbox.get(at + 4..at + 4 + size) else {
                break;
            };
            let text = std::str::from_utf8(body).ok();
            let Some(message) = text.and_then(|t| ron::from_str::<T>(t).ok()) else {
                self.closed = true;
                break;
            };
            out.push(message);
            at += 4 + size;
        }
        self.inbox.drain(..at);
        out
    }
}

/// Whether remote-event arguments from a client are acceptable.
pub fn valid_args(args: &[Value]) -> bool {
    args.len() <= 16
        && args.iter().all(|v| match v {
            Value::Bool(_) => true,
            Value::Number(n) => n.is_finite(),
            Value::Text(t) => t.len() <= 1024,
            Value::Vector3(p) => p.iter().all(|n| n.is_finite()),
            _ => false,
        })
}

fn number(d: &DataModel, id: InstanceId, key: &str, default: f32) -> f32 {
    match d.property(id, key) {
        Some(Value::Number(n)) if n.is_finite() => n.clamp(0., 1000.) as f32,
        _ => default,
    }
}

fn position(d: &DataModel, id: InstanceId) -> [f32; 3] {
    match d.property(id, "Position") {
        Some(Value::Vector3(p)) => *p,
        _ => [0.; 3],
    }
}

fn movement(d: &DataModel, root: InstanceId) -> (f32, f32) {
    let humanoid = d.parent(root).and_then(|model| {
        d.children(model)
            .iter()
            .copied()
            .find(|&i| d.class(i) == Some(C::Humanoid))
    });
    humanoid.map_or((16., 32.), |h| {
        (
            number(d, h, "WalkSpeed", 16.),
            number(d, h, "JumpPower", 32.),
        )
    })
}

struct Peer {
    conn: Conn,
    player: InstanceId,
    body: InstanceId,
    root: InstanceId,
    state: CharacterState,
    inputs: VecDeque<(u32, [f32; 2], bool)>,
    received: u32,
    applied: u32,
    budget: f32,
    fresh: bool,
}

/// What has been replicated for one object.
struct Known {
    id: u32,
    spawn: ToClient,
    props: BTreeMap<&'static str, Value>,
}

pub struct Server {
    listener: TcpListener,
    pub model: DataModel,
    pub play: Play,
    world: World,
    peers: BTreeMap<u32, Peer>,
    known: HashMap<InstanceId, Known>,
    next_peer: u32,
    next_id: u32,
    tick: u32,
}

impl Server {
    pub fn start(addr: &str, mut model: DataModel) -> Result<Self, Error> {
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let play = Play::start(&mut model, Mode::Server)?;
        Ok(Self {
            listener,
            model,
            play,
            world: World::default(),
            peers: BTreeMap::new(),
            known: HashMap::new(),
            next_peer: 0,
            next_id: 0,
            tick: 0,
        })
    }
    pub fn address(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }
    /// Connected players, in join order.
    pub fn players(&self) -> Vec<InstanceId> {
        self.peers.values().map(|p| p.player).collect()
    }
    pub fn character_position(&self, player: InstanceId) -> Option<[f32; 3]> {
        let peer = self.peers.values().find(|p| p.player == player)?;
        Some(position(&self.model, peer.root))
    }

    fn join(&mut self, stream: TcpStream) -> Result<(), Error> {
        let conn = Conn::new(stream)?;
        self.next_peer += 1;
        let n = self.next_peer;
        let d = &mut self.model;
        // Identity is assigned here; nothing the client says can change it.
        let name = format!("Player{n}");
        let player = d.create(C::Player, d.service(C::Players))?;
        d.set_name(player, &name)?;
        let body = d.create(C::Model, d.service(C::Workspace))?;
        d.set_name(body, &name)?;
        let root = d.create(C::Part, body)?;
        d.set_name(root, "HumanoidRootPart")?;
        let at = [(n % 8) as f32 * 4., 3., 0.];
        for (key, value) in [
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(false)),
            ("Size", Value::Vector3([2., 4., 1.])),
            ("Position", Value::Vector3(at)),
        ] {
            d.set_property(root, key, value)?;
        }
        d.create(C::Humanoid, body)?;
        self.peers.insert(
            n,
            Peer {
                conn,
                player,
                body,
                root,
                state: CharacterState::default(),
                inputs: VecDeque::new(),
                received: 0,
                applied: 0,
                budget: REMOTE_RATE,
                fresh: true,
            },
        );
        Ok(())
    }

    /// Accept, read, simulate and replicate one tick.
    pub fn tick(&mut self) -> Result<(), Error> {
        self.tick += 1;
        while let Ok((stream, _)) = self.listener.accept() {
            if self.peers.len() < MAX_CLIENTS {
                self.join(stream)?;
            }
        }
        for peer in self.peers.values_mut() {
            peer.budget = (peer.budget + REMOTE_RATE * TICK).min(REMOTE_RATE);
            for message in peer.conn.receive::<ToServer>(CLIENT_FRAME) {
                match message {
                    ToServer::Input {
                        seq,
                        direction,
                        jump,
                    } => {
                        if seq <= peer.received || !direction.iter().all(|n| n.is_finite()) {
                            continue;
                        }
                        peer.received = seq;
                        if peer.inputs.len() >= INPUT_QUEUE {
                            peer.inputs.pop_front();
                        }
                        peer.inputs.push_back((seq, direction, jump));
                    }
                    ToServer::Remote { path, args } => {
                        if peer.budget < 1. || !valid_args(&args) {
                            continue;
                        }
                        peer.budget -= 1.;
                        let remote = self.model.resolve_path(&path).filter(|&i| {
                            matches!(
                                self.model.class(i),
                                Some(C::RemoteEvent | C::UnreliableRemoteEvent)
                            )
                        });
                        if let Some(remote) = remote {
                            self.play.remote_from_client(
                                &mut self.model,
                                remote,
                                peer.player,
                                &args,
                            );
                        }
                    }
                }
            }
        }
        self.world.refresh_queries(&self.model);
        for peer in self.peers.values_mut() {
            if let Some((seq, direction, jump)) = peer.inputs.pop_front() {
                let ability = movement(&self.model, peer.root);
                self.world.character_step(
                    &mut self.model,
                    peer.root,
                    &mut peer.state,
                    (direction, jump),
                    ability,
                    TICK,
                );
                peer.applied = seq;
            }
        }
        self.play
            .advance(&mut self.model, f64::from(TICK), &Input::default());
        self.replicate();
        Ok(())
    }

    fn replicate(&mut self) {
        let d = &self.model;
        let mut changes = vec![];
        let mut live = HashSet::new();
        let mut queue = VecDeque::new();
        for class in [C::Workspace, C::ReplicatedStorage] {
            let service = d.service(class);
            queue.extend(
                d.children(service)
                    .iter()
                    .map(|&i| (i, Parent::Service(class))),
            );
        }
        while let Some((object, parent)) = queue.pop_front() {
            let Some(class) = d.class(object) else {
                continue;
            };
            // Server code never leaves the server.
            if matches!(
                class,
                C::Script | C::LocalScript | C::ModuleScript | C::Camera
            ) {
                continue;
            }
            live.insert(object);
            let props: BTreeMap<&'static str, Value> = class
                .properties()
                .filter_map(|p| Some((p.name, d.property(object, p.name)?.clone())))
                .collect();
            let id = match self.known.get_mut(&object) {
                Some(known) => {
                    for (&key, value) in &props {
                        if known.props.get(key) != Some(value) {
                            changes.push(ToClient::Set {
                                id: known.id,
                                key: key.into(),
                                value: value.clone(),
                            });
                        }
                    }
                    known.props = props;
                    known.id
                }
                None => {
                    self.next_id += 1;
                    let id = self.next_id;
                    let spawn = ToClient::Spawn {
                        id,
                        parent,
                        class,
                        name: d.name(object).unwrap_or_default().into(),
                        props: vec![],
                    };
                    changes.push(with_props(&spawn, &props));
                    self.known.insert(object, Known { id, spawn, props });
                    id
                }
            };
            queue.extend(d.children(object).iter().map(|&i| (i, Parent::Object(id))));
        }
        self.known.retain(|object, known| {
            let keep = live.contains(object);
            if !keep {
                changes.push(ToClient::Despawn { id: known.id });
            }
            keep
        });

        let remotes: Vec<Remote> = self.play.take_server_remotes();
        let mut everything: Vec<&Known> = self.known.values().collect();
        // Ids grow with creation and parents are numbered before their children.
        everything.sort_by_key(|k| k.id);
        for peer in self.peers.values_mut() {
            if peer.fresh {
                let character = self.known.get(&peer.root).map_or(0, |k| k.id);
                peer.conn.send(&ToClient::Welcome { character });
            }
            peer.conn.send(&ToClient::State {
                tick: self.tick,
                ack: peer.applied,
                position: position(&self.model, peer.root),
                vertical: peer.state.vertical,
                grounded: peer.state.grounded,
            });
            if std::mem::take(&mut peer.fresh) {
                for known in &everything {
                    peer.conn.send(&with_props(&known.spawn, &known.props));
                }
            } else {
                for change in &changes {
                    peer.conn.send(change);
                }
            }
            for remote in &remotes {
                if remote.to.is_none_or(|to| to == peer.player) {
                    if let Some(path) = self.model.path_of(remote.remote) {
                        peer.conn.send(&ToClient::Remote {
                            path,
                            args: remote.args.clone(),
                        });
                    }
                }
            }
            peer.conn.flush();
        }
        let gone: Vec<u32> = self
            .peers
            .iter()
            .filter(|(_, p)| p.conn.closed)
            .map(|(&n, _)| n)
            .collect();
        for n in gone {
            if let Some(peer) = self.peers.remove(&n) {
                let _ = self.model.destroy(peer.body);
                let _ = self.model.destroy(peer.player);
            }
        }
    }
}

fn with_props(spawn: &ToClient, props: &BTreeMap<&'static str, Value>) -> ToClient {
    let mut out = spawn.clone();
    if let ToClient::Spawn { props: list, .. } = &mut out {
        *list = props
            .iter()
            .map(|(&k, v)| (k.to_string(), v.clone()))
            .collect();
    }
    out
}

/// Timed positions of one remote object.
#[derive(Default)]
pub struct Track {
    samples: VecDeque<(u32, [f32; 3])>,
}

impl Track {
    pub fn push(&mut self, tick: u32, at: [f32; 3]) {
        if let Some(&(last, rest)) = self.samples.back() {
            // Nothing was sent while it stood still: it stayed there until just now.
            if tick > last + 1 {
                self.samples.push_back((tick - 1, rest));
            }
        }
        self.samples.push_back((tick, at));
        while self.samples.len() > 32 {
            self.samples.pop_front();
        }
    }
    /// Position at `time` in ticks, linear between samples and held at both ends.
    pub fn sample(&self, time: f32) -> Option<[f32; 3]> {
        let mut before = *self.samples.front()?;
        for &(tick, at) in &self.samples {
            if tick as f32 >= time {
                let span = (tick - before.0) as f32;
                let t = if span > 0. {
                    ((time - before.0 as f32) / span).clamp(0., 1.)
                } else {
                    1.
                };
                return Some(std::array::from_fn(|i| {
                    before.1[i] + (at[i] - before.1[i]) * t
                }));
            }
            before = (tick, at);
        }
        Some(before.1)
    }
}

pub struct Client {
    conn: Conn,
    pub model: DataModel,
    objects: HashMap<u32, InstanceId>,
    tracks: HashMap<u32, Track>,
    world: World,
    character: u32,
    state: CharacterState,
    seq: u32,
    pending: VecDeque<(u32, [f32; 2], bool)>,
    /// Newest server tick seen.
    pub tick: u32,
    scripts: Option<Runtime>,
    pub output: Vec<Message>,
    remotes: Vec<(String, Vec<Value>)>,
}

impl Client {
    pub fn connect(addr: &str) -> Result<Self, Error> {
        let mut model = DataModel::new();
        for class in [C::Workspace, C::ReplicatedStorage] {
            for child in model.children(model.service(class)).to_vec() {
                model.destroy(child)?;
            }
        }
        Ok(Self {
            conn: Conn::new(TcpStream::connect(addr)?)?,
            model,
            objects: HashMap::new(),
            tracks: HashMap::new(),
            world: World::default(),
            character: 0,
            state: CharacterState::default(),
            seq: 0,
            pending: VecDeque::new(),
            tick: 0,
            scripts: None,
            output: vec![],
            remotes: vec![],
        })
    }
    pub fn connected(&self) -> bool {
        !self.conn.closed
    }
    /// The local character's root part, once replicated.
    pub fn root(&self) -> Option<InstanceId> {
        self.objects.get(&self.character).copied()
    }
    pub fn position(&self) -> Option<[f32; 3]> {
        Some(position(&self.model, self.root()?))
    }
    /// Run a C++ client script; call after the scene has arrived.
    pub fn run_script(&mut self, source: &str) -> Result<(), Error> {
        let mut vm = Runtime::new()?;
        vm.networked()?;
        let logs = vm.run(&mut self.model, None, source);
        self.output.extend(logs);
        self.scripts = Some(vm);
        self.pump_scripts();
        Ok(())
    }
    pub fn fire(&mut self, path: &str, args: Vec<Value>) {
        self.conn.send(&ToServer::Remote {
            path: path.into(),
            args,
        });
    }
    /// Remote events received from the server since the last call.
    pub fn take_remotes(&mut self) -> Vec<(String, Vec<Value>)> {
        std::mem::take(&mut self.remotes)
    }

    fn pump_scripts(&mut self) {
        let Some(vm) = &mut self.scripts else { return };
        for remote in vm.take_remotes() {
            if remote.event == "OnServerEvent" {
                if let Some(path) = self.model.path_of(remote.remote) {
                    self.conn.send(&ToServer::Remote {
                        path,
                        args: remote.args,
                    });
                }
            }
        }
        self.conn.flush();
    }

    fn predict(&mut self, direction: [f32; 2], jump: bool) {
        let Some(root) = self.root() else { return };
        let ability = movement(&self.model, root);
        self.world.character_step(
            &mut self.model,
            root,
            &mut self.state,
            (direction, jump),
            ability,
            TICK,
        );
    }

    /// Send one tick of input and move the local character at once.
    pub fn input(&mut self, direction: [f32; 2], jump: bool) {
        self.seq += 1;
        self.conn.send(&ToServer::Input {
            seq: self.seq,
            direction,
            jump,
        });
        self.conn.flush();
        if self.pending.len() >= 240 {
            self.pending.pop_front();
        }
        self.pending.push_back((self.seq, direction, jump));
        self.world.refresh_queries(&self.model);
        self.predict(direction, jump);
    }

    /// Apply everything received, reconcile the prediction and interpolate other objects.
    pub fn poll(&mut self) {
        let mut correction = None;
        for message in self.conn.receive::<ToClient>(SERVER_FRAME) {
            match message {
                ToClient::Welcome { character } => self.character = character,
                ToClient::State {
                    tick,
                    ack,
                    position,
                    vertical,
                    grounded,
                } => {
                    self.tick = tick;
                    correction = Some((ack, position, CharacterState { vertical, grounded }));
                }
                ToClient::Spawn {
                    id,
                    parent,
                    class,
                    name,
                    props,
                } => {
                    let parent = match parent {
                        Parent::Service(service) => Some(self.model.service(service)),
                        Parent::Object(p) => self.objects.get(&p).copied(),
                    };
                    let Some(parent) = parent else { continue };
                    let Ok(object) = self.model.create(class, parent) else {
                        continue;
                    };
                    // Replicated values the class does not accept are ignored.
                    let _ = self.model.set_name(object, &name);
                    for (key, value) in props {
                        if let (true, Value::Vector3(p)) = (key == "Position", &value) {
                            self.tracks.entry(id).or_default().push(self.tick, *p);
                        }
                        let _ = self.model.set_property(object, &key, value);
                    }
                    self.objects.insert(id, object);
                }
                ToClient::Set { id, key, value } => {
                    let Some(&object) = self.objects.get(&id) else {
                        continue;
                    };
                    match value {
                        Value::Vector3(p) if key == "Position" => {
                            self.tracks.entry(id).or_default().push(self.tick, p);
                        }
                        value => {
                            let _ = self.model.set_property(object, &key, value);
                        }
                    }
                }
                ToClient::Despawn { id } => {
                    self.tracks.remove(&id);
                    if let Some(object) = self.objects.remove(&id) {
                        let _ = self.model.destroy(object);
                    }
                }
                ToClient::Remote { path, args } => {
                    if let (Some(vm), Some(remote)) =
                        (&mut self.scripts, self.model.resolve_path(&path))
                    {
                        let logs = vm.remote_from_server(&mut self.model, remote, &args);
                        self.output.extend(logs);
                    }
                    self.remotes.push((path, args));
                }
            }
        }
        let time = self.tick as f32 - DELAY;
        for (&id, track) in &self.tracks {
            if id == self.character {
                continue;
            }
            if let (Some(&object), Some(at)) = (self.objects.get(&id), track.sample(time)) {
                let _ = self
                    .model
                    .set_property(object, "Position", Value::Vector3(at));
            }
        }
        if let (Some((ack, at, state)), Some(root)) = (correction, self.root()) {
            // Restart from the server's answer and replay what it has not seen yet.
            self.pending.retain(|p| p.0 > ack);
            let _ = self
                .model
                .set_property(root, "Position", Value::Vector3(at));
            self.state = state;
            self.world.refresh_queries(&self.model);
            for (_, direction, jump) in self.pending.clone() {
                self.predict(direction, jump);
            }
        }
        self.pump_scripts();
    }
}

/// A floor and the `Collect` remote used by the C++ multiplayer example.
pub fn demo_scene() -> Result<DataModel, Error> {
    let mut d = DataModel::new();
    let floor = d.create(C::Part, d.service(C::Workspace))?;
    d.set_name(floor, "Floor")?;
    for (key, value) in [
        ("Anchored", Value::Bool(true)),
        ("Position", Value::Vector3([0., -1., 0.])),
        ("Size", Value::Vector3([200., 2., 200.])),
    ] {
        d.set_property(floor, key, value)?;
    }
    let remote = d.create(C::RemoteEvent, d.service(C::ReplicatedStorage))?;
    d.set_name(remote, "Collect")?;
    let script = d.create(C::Script, d.service(C::ServerScriptService))?;
    d.set_name(script, "Collector")?;
    let source = include_str!("../../../examples/cpp/multiplayer_server.cpp");
    d.set_property(script, "Source", Value::Text(source.into()))?;
    Ok(d)
}
/// The client half of the example.
pub const DEMO_CLIENT: &str = include_str!("../../../examples/cpp/multiplayer_client.cpp");

/// `purna serve`: run the demo (or a project) and tick in real time for `seconds`.
pub fn serve(addr: &str, model: DataModel, seconds: f32) -> Result<(), Error> {
    let mut server = Server::start(addr, model)?;
    println!("listening {}", server.address()?);
    std::io::stdout().flush()?;
    let step = std::time::Duration::from_secs_f32(TICK);
    let mut next = std::time::Instant::now();
    let end = next + std::time::Duration::from_secs_f32(seconds.clamp(0., 1e7));
    while std::time::Instant::now() < end {
        server.tick()?;
        for (context, message) in server.play.output.drain(..) {
            eprintln!("{context}: {message:?}");
        }
        next += step;
        std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
    }
    Ok(())
}

/// `purna join`: a headless client that runs the example script, walks for a second and
/// reports what happened.
pub fn join(addr: &str) -> Result<(), Error> {
    let mut client = Client::connect(addr)?;
    let frame = std::time::Duration::from_secs_f32(TICK);
    let wait = |client: &mut Client, ticks| {
        for _ in 0..ticks {
            std::thread::sleep(frame);
            client.poll();
        }
    };
    for _ in 0..600 {
        wait(&mut client, 1);
        if client.root().is_some() {
            break;
        }
    }
    wait(&mut client, 10);
    let start = client.position().ok_or("no character from the server")?;
    client.run_script(DEMO_CLIENT)?;
    for _ in 0..60 {
        client.input([1., 0.], false);
        wait(&mut client, 1);
    }
    wait(&mut client, 30);
    let end = client.position().ok_or("character removed")?;
    println!("moved {:.1}", end[0] - start[0]);
    for message in &client.output {
        match message {
            Message::Print(text) => println!("{text}"),
            other => eprintln!("{other:?}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(server: &mut Server, clients: &mut [&mut Client], ticks: usize) {
        for _ in 0..ticks {
            server.tick().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1));
            for c in clients.iter_mut() {
                c.poll();
            }
        }
    }
    fn scene() -> DataModel {
        let mut d = demo_scene().unwrap();
        // No scripts: these tests need no C++ toolchain.
        for i in d.children(d.service(C::ServerScriptService)).to_vec() {
            d.destroy(i).unwrap();
        }
        d
    }

    #[test]
    fn track_interpolates_and_holds_still_objects() {
        let mut t = Track::default();
        t.push(10, [0.; 3]);
        t.push(100, [4., 0., 0.]);
        assert_eq!(t.sample(50.), Some([0.; 3]));
        assert_eq!(t.sample(99.5), Some([2., 0., 0.]));
        assert_eq!(t.sample(500.), Some([4., 0., 0.]));
    }

    #[test]
    fn join_replicate_predict_and_leave() {
        let mut server = Server::start("127.0.0.1:0", scene()).unwrap();
        let addr = server.address().unwrap().to_string();
        let mut a = Client::connect(&addr).unwrap();
        let mut b = Client::connect(&addr).unwrap();
        run(&mut server, &mut [&mut a, &mut b], 30);
        assert_eq!(server.players().len(), 2);
        let ws = b.model.service(C::Workspace);
        assert!(b.model.child(ws, "Floor").is_some());
        let start = a.position().expect("own character");
        for _ in 0..30 {
            a.input([1., 0.], false);
            // Prediction moves at once, before the server has answered.
            run(&mut server, &mut [&mut a, &mut b], 1);
        }
        run(&mut server, &mut [&mut a, &mut b], 30);
        let player = server.players()[0];
        let truth = server.character_position(player).unwrap();
        let predicted = a.position().unwrap();
        assert!(truth[0] - start[0] > 4., "{start:?} {truth:?}");
        for i in 0..3 {
            assert!(
                (truth[i] - predicted[i]).abs() < 0.05,
                "{truth:?} {predicted:?}"
            );
        }
        // The other client sees the same character there, after interpolation.
        let body = b.model.child(ws, "Player1").expect("replicated model");
        let root = b.model.child(body, "HumanoidRootPart").unwrap();
        assert!((position(&b.model, root)[0] - truth[0]).abs() < 0.05);
        drop(a);
        run(&mut server, &mut [&mut b], 30);
        assert_eq!(server.players().len(), 1);
        assert!(b.model.child(ws, "Player1").is_none());
    }

    #[test]
    fn server_ignores_cheating_input() {
        let mut server = Server::start("127.0.0.1:0", scene()).unwrap();
        let addr = server.address().unwrap().to_string();
        let mut a = Client::connect(&addr).unwrap();
        run(&mut server, &mut [&mut a], 20);
        let player = server.players()[0];
        let start = server.character_position(player).unwrap();
        // A hundred huge inputs in one tick move at most one normal step per server tick.
        for _ in 0..100 {
            a.input([1000., 0.], false);
        }
        run(&mut server, &mut [&mut a], 20);
        let end = server.character_position(player).unwrap();
        let moved = end[0] - start[0];
        assert!(moved <= 16. * TICK * INPUT_QUEUE as f32 + 0.1, "{moved}");
        // The client is corrected back to the server's position.
        assert!((a.position().unwrap()[0] - end[0]).abs() < 0.05);
        assert!(!valid_args(&[Value::Number(f64::NAN)]));
        assert!(!valid_args(&[Value::Text("x".repeat(2000))]));
        assert!(!valid_args(&vec![Value::Bool(true); 17]));
        // An oversized frame drops the connection.
        a.conn.outbox.extend(u32::MAX.to_le_bytes());
        a.conn.flush();
        run(&mut server, &mut [], 20);
        assert!(server.players().is_empty());
    }
}
