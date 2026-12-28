//! Real C++ game scripts: source is compiled by wasi-sdk (clang) to WebAssembly and executed by
//! the wasmi interpreter. The host dispatches directly to the Rust session API.
use super::*;
use glam::{Mat3, Quat, Vec3};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{LazyLock, Mutex};
use wasmi::{
    AsContext, AsContextMut, Caller, Config, Engine, ExternType, Linker, Memory, Module, Store,
    StoreLimits, StoreLimitsBuilder, TypedFunc, Val,
};

type WResult<T> = std::result::Result<T, wasmi::Error>;

/// The C++ API header, written next to every compiled script.
pub const HEADER: &str = include_str!("../include/Purna.hpp");
/// Source of a freshly inserted "C++ Script".
pub const TEMPLATE: &str = r#"// C++
#include <Purna.hpp>

// Runs once when Play starts.
void Start() {
    Instance part = Instance::New("Part", purna::workspace());
    part["Name"] = "CppPart";
    part["Position"] = Vector3(0, 8, 0);
    part["Anchored"] = true;
    part["Color"] = Color3(0.2f, 0.6f, 1.0f);
    part.Connect("Touched", [](Instance other) {
        std::cout << "Touched by " << other.Name() << std::endl;
    });
    std::cout << "Hello from C++!" << std::endl;
}

// Runs every frame; dt is the frame time in seconds.
void Update(float dt) {
    Instance part = purna::workspace().FindFirstChild("CppPart");
    if (part) {
        Vector3 p = part["Position"];
        part["Position"] = Vector3(p.x, 8 + std::sin(p.x), p.z) + Vector3(dt, 0, 0);
    }
}
"#;
/// Instruction budget per entry into the module (start, one update, one callback).
const FUEL: u64 = 20_000_000;
const SLOT: u32 = 56;
const MAX_REFS: usize = 65_536;
const MAX_ARGS: u32 = 16;
const MAX_STRING: u32 = 1 << 20;

/// A script is C++ when it has a preprocessor line or starts with a `// C++` marker.
pub fn is_cpp(source: &str) -> bool {
    let head = source.trim_start();
    let marker = head
        .get(..head.find('\n').unwrap_or(head.len()))
        .map(|l| {
            let l = l.trim().trim_start_matches('/').trim().to_ascii_lowercase();
            l == "c++" || l == "cpp" || l.starts_with("c++ ") || l.starts_with("cpp ")
        })
        .unwrap_or(false);
    marker
        || source.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("#include") || l.starts_with("#pragma")
        })
}

/// Where wasi-sdk lives: `WASI_SDK_PATH`, next to the executable, or a conventional location.
pub fn find_sdk() -> Option<PathBuf> {
    let mut found = vec![];
    if let Some(p) = std::env::var_os("WASI_SDK_PATH") {
        found.push(PathBuf::from(p));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        found.push(dir.join("wasi-sdk"));
    }
    found.push(crate::sdk::install_dir());
    found.extend(["/opt/wasi-sdk", "/usr/local/wasi-sdk"].map(PathBuf::from));
    if let Some(home) = std::env::var_os("HOME") {
        found.push(PathBuf::from(home).join("wasi-sdk"));
    }
    found.into_iter().find(|p| {
        p.join("bin").join(clang_name()).is_file() && p.join("share/wasi-sysroot").is_dir()
    })
}
fn clang_name() -> &'static str {
    if cfg!(windows) {
        "clang++.exe"
    } else {
        "clang++"
    }
}
fn cache_dir() -> PathBuf {
    std::env::var_os("PURNA_WASM_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("purna-wasm-cache"))
}
const FLAGS: &[&str] = &[
    "--target=wasm32-wasip1",
    "-std=c++20",
    "-Os",
    "-fno-exceptions",
    "-mexec-model=reactor",
    "-Wl,--export=malloc",
    "-Wl,--export=free",
    "-Wl,--gc-sections",
    "-Wl,--strip-all",
    "-Wl,-z,stack-size=1048576",
    "-Wl,--max-memory=67108864",
];

/// Modules (or compiler diagnostics) known to this process, by [`module_key`].
static MEMO: LazyLock<Mutex<HashMap<u64, Built>>> = LazyLock::new(Default::default);
/// A compiled module, or the diagnostics that explain why there is none.
type Built = std::result::Result<Vec<u8>, String>;

/// Stable identity of a compiled module: API header, compiler flags and source (FNV-1a).
pub fn module_key(source: &str) -> u64 {
    [HEADER, source]
        .into_iter()
        .chain(FLAGS.iter().copied())
        .flat_map(|part| part.bytes().chain([0]))
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
}
fn memo() -> std::sync::MutexGuard<'static, HashMap<u64, Built>> {
    MEMO.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
fn cached_path(key: u64) -> PathBuf {
    cache_dir().join(format!("{key:016x}.wasm"))
}
/// Register a module shipped with a packaged game, so no compiler is needed.
pub fn preload(key: u64, wasm: Vec<u8>) {
    memo().insert(key, Ok(wasm));
}
/// Return a cached diagnostic with the current script name.
pub fn cached_cpp_error(name: &str, source: &str) -> Option<String> {
    memo()
        .get(&module_key(source))?
        .as_ref()
        .err()
        .map(|e| e.replace("__main__.cpp", &format!("{}.cpp", file_name(name))))
}
/// Whether [`compile`] would return without starting the compiler.
pub fn is_ready(source: &str) -> bool {
    let key = module_key(source);
    memo().contains_key(&key) || cached_path(key).is_file()
}
/// A ModuleScript is an editable, once-included C++ header. Resolve only
/// project paths so packaged and live builds use exactly the same source.
pub fn expand(d: &DataModel, source: &str) -> Result<String, String> {
    if crate::language::recognizes(source) {
        return crate::language::translate(source);
    }
    fn visit(
        d: &DataModel,
        s: &str,
        stack: &mut Vec<Id>,
        done: &mut HashSet<Id>,
        out: &mut String,
    ) -> Result<(), String> {
        for (line_index, line) in s.lines().enumerate() {
            if line.trim() == r#"#include "Purna.hpp""# {
                out.push_str("#include <Purna.hpp>\n");
                continue;
            }
            if let Some(path) = line
                .trim()
                .strip_prefix("#include \"")
                .and_then(|s| s.strip_suffix('"'))
            {
                let i = d
                    .resolve_path(path)
                    .filter(|&i| d.class(i) == Some(C::ModuleScript))
                    .ok_or_else(|| format!("missing ModuleScript {path}"))?;
                if stack.contains(&i) || stack.len() >= 64 {
                    return Err(format!("circular require or excessive depth: {path}"));
                }
                if done.insert(i) {
                    stack.push(i);
                    if let Some(Value::Text(src)) = d.property(i, "Source") {
                        let label: String = path
                            .chars()
                            .map(|ch| {
                                if ch.is_alphanumeric() || ch == '.' {
                                    ch
                                } else {
                                    '_'
                                }
                            })
                            .collect();
                        out.push_str(&format!("#line 1 \"{label}.cpp\"\n"));
                        visit(d, src, stack, done, out)?;
                    }
                    stack.pop();
                }
                // The including script's own name is only known to `compile`.
                let label = stack
                    .last()
                    .and_then(|&id| d.name(id))
                    .unwrap_or("__main__");
                let label: String = label
                    .chars()
                    .map(|ch| {
                        if ch.is_alphanumeric() || ch == '_' {
                            ch
                        } else {
                            '_'
                        }
                    })
                    .collect();
                out.push_str(&format!("#line {} \"{label}.cpp\"\n", line_index + 2));
            } else {
                out.push_str(line);
                out.push('\n')
            }
            if out.len() > 8 << 20 {
                return Err("expanded source too large".into());
            }
        }
        Ok(())
    }
    if !source.contains("#include \"") {
        return Ok(source.into());
    }
    let mut out = String::new();
    visit(d, source, &mut vec![], &mut HashSet::new(), &mut out)?;
    Ok(out)
}
/// C++ `Script`/`LocalScript` sources anywhere in the model, as (name, source).
pub fn cpp_sources(d: &DataModel) -> Result<Vec<(String, String)>, String> {
    collect_sources(d, |_| true)
}

impl Runtime {
    /// Build only enabled scripts for Play. Packaging still includes dormant scripts.
    pub fn play_sources(d: &DataModel, server_only: bool) -> Result<Vec<(String, String)>, String> {
        collect_sources(d, |id| {
            if d.property(id, "Disabled") == Some(&Value::Bool(true)) {
                return false;
            }
            if !server_only {
                return true;
            }
            match d.property(id, "RunContext") {
                Some(Value::Enum(1)) => true,
                Some(Value::Enum(2)) => false,
                _ => d.class(id) == Some(C::Script),
            }
        })
    }
}

fn collect_sources(
    d: &DataModel,
    include: impl Fn(InstanceId) -> bool,
) -> Result<Vec<(String, String)>, String> {
    let mut found = vec![];
    let mut stack = vec![d.root()];
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(d.children(id));
        if !matches!(d.class(id), Some(C::Script | C::LocalScript)) || !include(id) {
            continue;
        }
        if let Some(purna_core::Value::Text(source)) = d.property(id, "Source") {
            if !source.trim().is_empty() {
                found.push((
                    d.name(id).unwrap_or("Script").to_owned(),
                    expand(d, source)
                        .map_err(|e| format!("{}: {e}", d.name(id).unwrap_or("Script")))?,
                ));
            }
        }
    }
    Ok(found)
}

/// Compile one C++ script to a WebAssembly module (cached by content hash).
pub fn compile(name: &str, source: &str) -> std::result::Result<Vec<u8>, String> {
    compile_cached(name, source)
        .map_err(|e| e.replace("__main__.cpp", &format!("{}.cpp", file_name(name))))
}
/// The file name a script is compiled as, and therefore the one diagnostics mention.
pub fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}
fn compile_cached(name: &str, source: &str) -> std::result::Result<Vec<u8>, String> {
    let key = module_key(source);
    if let Some(known) = memo().get(&key) {
        return known.clone();
    }
    let cached = cached_path(key);
    if let Ok(bytes) = std::fs::read(&cached) {
        return Ok(bytes);
    }
    let sdk = crate::sdk::ensure()?;
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let work = std::env::temp_dir().join(format!(
        "purna-cpp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(work.join("include")).map_err(|e| e.to_string())?;
    let file = file_name(name);
    let src = work.join(format!("{file}.cpp"));
    let out = work.join("out.wasm");
    let result = (|| {
        std::fs::write(work.join("include/Purna.hpp"), HEADER).map_err(|e| e.to_string())?;
        std::fs::write(&src, source).map_err(|e| e.to_string())?;
        let mut command = std::process::Command::new(sdk.join("bin").join(clang_name()));
        #[cfg(windows)]
        {
            // No console window flashing over the editor (CREATE_NO_WINDOW).
            std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        }
        let mut child = command
            .arg(format!(
                "--sysroot={}",
                sdk.join("share/wasi-sysroot").display()
            ))
            .args(FLAGS)
            .arg("-I")
            .arg(work.join("include"))
            .arg(&src)
            .arg("-o")
            .arg(&out)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start clang++: {e}"))?;
        let mut pipe = child.stderr.take();
        let reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut buf = vec![];
            if let Some(e) = pipe.as_mut() {
                let _ = e.read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        });
        let started = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                break s;
            }
            if started.elapsed() > Duration::from_secs(120) {
                let _ = child.kill();
                return Err("C++ compiler timed out".to_string());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let text = reader.join().unwrap_or_default();
        if !status.success() {
            let text = text.replace(&format!("{}/", work.display()), "");
            let message = format!(
                "C++ error:\n{}",
                text.chars().take(3000).collect::<String>()
            );
            // Diagnostics depend only on the source: do not recompile it on the UI thread.
            memo().insert(key, Err(message.clone()));
            return Err(message);
        }
        std::fs::read(&out).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&work);
    let bytes = result?;
    if std::fs::create_dir_all(cache_dir()).is_ok() {
        let _ = std::fs::write(&cached, &bytes);
    }
    Ok(bytes)
}

#[derive(Clone, Copy)]
struct Env {
    memory: Memory,
    malloc: TypedFunc<u32, u32>,
}
pub(super) type Queue = Arc<Deliveries>;
struct Host {
    api: Shared,
    limits: StoreLimits,
    env: Option<Env>,
    refs: Vec<ScriptValue>,
    objects: HashMap<Key, u32>,
    conns: HashMap<i32, ()>,
    queue: Queue,
    game: Id,
    workspace: Id,
    script: Option<Id>,
    out: Vec<u8>,
    err: Vec<u8>,
    clock: Instant,
    rng: u64,
}
impl Host {
    fn emit(&self, message: Message) {
        let mut api = self.api.lock().unwrap();
        let log = &mut api.log;
        if log.len() < 256 {
            log.push(message);
        }
    }
    fn flush(&mut self) {
        for (bytes, warn) in [
            (std::mem::take(&mut self.out), false),
            (std::mem::take(&mut self.err), true),
        ] {
            for line in String::from_utf8_lossy(&bytes).lines() {
                let line: String = line.chars().take(1024).collect();
                self.emit(if warn {
                    Message::Warn(line)
                } else {
                    Message::Print(line)
                });
            }
        }
    }
    fn target(&self, h: u32) -> WResult<ScriptValue> {
        match self.refs.get(h as usize) {
            Some(v) if h != 0 => Ok(v.clone()),
            _ => Err(wasmi::Error::new("attempt to use a nil Instance")),
        }
    }
    fn make_ref(&mut self, value: ScriptValue) -> WResult<u32> {
        if let ScriptValue::Ref(k) = &value {
            if let Some(h) = self.objects.get(k) {
                return Ok(*h);
            }
        }
        if self.refs.len() >= MAX_REFS {
            return Err(wasmi::Error::new("too many live references"));
        }
        let h = self.refs.len() as u32;
        if let ScriptValue::Ref(k) = &value {
            self.objects.insert(k.clone(), h);
        }
        self.refs.push(value);
        Ok(h)
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        if let Ok(mut api) = self.api.lock() {
            api.listeners.retain(|id, _| !self.conns.contains_key(id));
        }
    }
}
fn host_err(e: Box<dyn std::error::Error>) -> wasmi::Error {
    wasmi::Error::new(e.to_string())
}
fn env_of<C: AsContext<Data = Host>>(c: &C) -> WResult<Env> {
    c.as_context()
        .data()
        .env
        .ok_or_else(|| wasmi::Error::new("module has no memory"))
}
fn read_bytes<C: AsContext<Data = Host>>(c: &C, addr: u32, len: u32) -> WResult<Vec<u8>> {
    let memory = env_of(c)?.memory;
    let data = memory.data(c.as_context());
    let (a, l) = (addr as usize, len as usize);
    data.get(
        a..a.checked_add(l)
            .ok_or_else(|| wasmi::Error::new("bad pointer"))?,
    )
    .map(<[u8]>::to_vec)
    .ok_or_else(|| wasmi::Error::new("pointer out of bounds"))
}
fn read_str<C: AsContext<Data = Host>>(c: &C, addr: u32, len: u32) -> WResult<String> {
    if len > MAX_STRING {
        return Err(wasmi::Error::new("string too long"));
    }
    String::from_utf8(read_bytes(c, addr, len)?).map_err(|_| wasmi::Error::new("invalid UTF-8"))
}
fn write_bytes<C: AsContextMut<Data = Host>>(c: &mut C, addr: u32, bytes: &[u8]) -> WResult<()> {
    let memory = env_of(c)?.memory;
    memory
        .write(&mut *c, addr as usize, bytes)
        .map_err(|e| wasmi::Error::new(e.to_string()))
}
fn alloc<C: AsContextMut<Data = Host>>(c: &mut C, len: u32) -> WResult<u32> {
    let malloc = env_of(c)?.malloc;
    let p = malloc.call(&mut *c, len.max(1))?;
    if p == 0 {
        return Err(wasmi::Error::new("out of memory in script"));
    }
    Ok(p)
}
fn f32s(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(b[8 + i * 4..12 + i * 4].try_into().unwrap())
}
fn put_f32s(b: &mut [u8; SLOT as usize], values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        b[8 + i * 4..12 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
}
/// Writes one API value into the 56-byte slot at `addr`.
fn put<C: AsContextMut<Data = Host>>(
    c: &mut C,
    addr: u32,
    v: &ScriptValue,
    depth: u32,
) -> WResult<()> {
    let mut b = [0u8; SLOT as usize];
    let tag = |b: &mut [u8; SLOT as usize], t: u32, n: u32| {
        b[0..4].copy_from_slice(&t.to_le_bytes());
        b[4..8].copy_from_slice(&n.to_le_bytes());
    };
    match v {
        ScriptValue::Nil => {}
        ScriptValue::Boolean(x) => tag(&mut b, 1, *x as u32),
        ScriptValue::Number(n) => {
            tag(&mut b, 2, 0);
            b[8..16].copy_from_slice(&n.to_le_bytes());
        }
        ScriptValue::String(s) => {
            let bytes = s.as_bytes();
            let bytes = &bytes[..bytes.len().min(MAX_STRING as usize)];
            let p = alloc(c, bytes.len() as u32)?;
            write_bytes(c, p, bytes)?;
            tag(&mut b, 3, bytes.len() as u32);
            b[8..12].copy_from_slice(&p.to_le_bytes());
        }
        ScriptValue::Vector(x) => {
            tag(&mut b, 5, 0);
            put_f32s(&mut b, x);
        }
        ScriptValue::Frame(f) => {
            tag(&mut b, 6, 0);
            let m = Mat3::from_quat(f.1).to_cols_array();
            for (i, v) in f.0.to_array().iter().chain(m.iter()).enumerate() {
                b[8 + i * 4..12 + i * 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        ScriptValue::List(items) if depth < 8 && items.len() <= 4096 => {
            let base = alloc(c, items.len() as u32 * SLOT)?;
            for (i, item) in items.iter().enumerate() {
                put(c, base + i as u32 * SLOT, item, depth + 1)?;
            }
            tag(&mut b, 7, items.len() as u32);
            b[8..12].copy_from_slice(&base.to_le_bytes());
        }
        other => {
            let h = c.as_context_mut().data_mut().make_ref(other.clone())?;
            tag(&mut b, 4, h);
        }
    }
    write_bytes(c, addr, &b)
}
fn take<C: AsContextMut<Data = Host>>(c: &mut C, addr: u32) -> WResult<ScriptValue> {
    decode(c, addr, &mut 4096, 0)
}
fn decode<C: AsContextMut<Data = Host>>(
    c: &mut C,
    addr: u32,
    left: &mut usize,
    depth: u8,
) -> WResult<ScriptValue> {
    if *left == 0 || depth > 8 {
        return Err(wasmi::Error::new("argument nesting or size limit"));
    }
    *left -= 1;
    let b = read_bytes(c, addr, SLOT)?;
    let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());

    Ok(match u32at(0) {
        0 => ScriptValue::Nil,
        1 => ScriptValue::Boolean(u32at(4) != 0),
        2 => ScriptValue::Number(f64::from_le_bytes(b[8..16].try_into().unwrap())),
        3 => {
            let s = read_bytes(c, u32at(8), u32at(4).min(MAX_STRING))?;
            ScriptValue::String(String::from_utf8_lossy(&s).into_owned())
        }
        4 => c.as_context().data().target(u32at(4))?,
        5 => ScriptValue::Vector([f32s(&b, 0), f32s(&b, 1), f32s(&b, 2)]),
        6 => {
            let m: [f32; 9] = std::array::from_fn(|i| f32s(&b, 3 + i));
            let q = Quat::from_mat3(&Mat3::from_cols_array(&m));
            let p = Vec3::new(f32s(&b, 0), f32s(&b, 1), f32s(&b, 2));
            if !q.is_finite() || !p.is_finite() {
                return Err(wasmi::Error::new("invalid CFrame"));
            }
            ScriptValue::Frame(Frame(p, q.normalize()))
        }
        kind @ (7 | 8) => {
            let mut values = Vec::new();
            let mut base = u32at(8);
            for _ in 0..u32at(4) {
                values.push(decode(c, base, left, depth + 1)?);
                base = base
                    .checked_add(SLOT)
                    .ok_or_else(|| wasmi::Error::new("address overflow"))?;
            }
            if kind == 7 {
                ScriptValue::List(values)
            } else {
                let mut m = HashMap::new();
                let mut it = values.into_iter();
                while let Some(key) = it.next() {
                    m.insert(
                        key.text().map_err(host_err)?.to_string(),
                        it.next()
                            .ok_or_else(|| wasmi::Error::new("missing field"))?,
                    );
                }
                ScriptValue::Map(m)
            }
        }
        t => return Err(wasmi::Error::new(format!("cannot pass value kind {t}"))),
    })
}
fn take_args<C: AsContextMut<Data = Host>>(
    c: &mut C,
    addr: u32,
    n: u32,
) -> WResult<Vec<ScriptValue>> {
    if n > MAX_ARGS {
        return Err(wasmi::Error::new("too many arguments"));
    }
    (0..n)
        .map(|i| {
            take(
                c,
                addr.checked_add(i * SLOT)
                    .ok_or_else(|| wasmi::Error::new("address overflow"))?,
            )
        })
        .collect()
}
fn link(linker: &mut Linker<Host>) -> WResult<()> {
    linker.func_wrap(
        "purna",
        "log",
        |mut c: Caller<'_, Host>, level: i32, p: u32, n: u32| -> WResult<()> {
            let text = String::from_utf8_lossy(&read_bytes(&c, p, n.min(4096))?).into_owned();
            c.data_mut().emit(if level == 1 {
                Message::Warn(text)
            } else {
                Message::Print(text)
            });
            Ok(())
        },
    )?;
    linker.func_wrap(
        "purna",
        "get",
        |mut c: Caller<'_, Host>, h: u32, kp: u32, kl: u32, out: u32| -> WResult<()> {
            let key = read_str(&c, kp, kl)?;
            let v = c
                .data()
                .api
                .lock()
                .unwrap()
                .get(&c.data().target(h)?, &key)
                .map_err(host_err)?;
            put(&mut c, out, &v, 0)
        },
    )?;
    linker.func_wrap(
        "purna",
        "set",
        |mut c: Caller<'_, Host>, h: u32, kp: u32, kl: u32, v: u32| -> WResult<()> {
            let key = read_str(&c, kp, kl)?;
            let value = take(&mut c, v)?;
            c.data()
                .api
                .lock()
                .unwrap()
                .set(&c.data().target(h)?, &key, value)
                .map_err(host_err)
        },
    )?;
    linker.func_wrap(
        "purna",
        "call",
        |mut c: Caller<'_, Host>,
         h: u32,
         np: u32,
         nl: u32,
         args: u32,
         n: u32,
         out: u32|
         -> WResult<()> {
            let name = read_str(&c, np, nl)?;
            let values = take_args(&mut c, args, n)?;
            let v = c
                .data()
                .api
                .lock()
                .unwrap()
                .call(&c.data().target(h)?, &name, &values)
                .map_err(host_err)?;
            put(&mut c, out, &v, 0)
        },
    )?;
    linker.func_wrap(
        "purna",
        "static_call",
        |mut c: Caller<'_, Host>,
         sp: u32,
         sl: u32,
         fp: u32,
         fl: u32,
         args: u32,
         n: u32,
         out: u32|
         -> WResult<()> {
            let (space, name) = (read_str(&c, sp, sl)?, read_str(&c, fp, fl)?);
            let values = take_args(&mut c, args, n)?;
            let v = c
                .data()
                .api
                .lock()
                .unwrap()
                .construct(&space, &name, &values)
                .map_err(host_err)?;
            put(&mut c, out, &v, 0)
        },
    )?;
    linker.func_wrap(
        "purna",
        "global",
        |mut c: Caller<'_, Host>, np: u32, nl: u32, out: u32| -> WResult<()> {
            let name = read_str(&c, np, nl)?;
            let host = c.data();
            let v = match name.as_str() {
                "game" => ScriptValue::obj(host.game),
                "workspace" => ScriptValue::obj(host.workspace),
                "script" => obj(host.script),
                other => return Err(wasmi::Error::new(format!("unknown global {other}"))),
            };
            put(&mut c, out, &v, 0)
        },
    )?;
    linker.func_wrap(
        "purna",
        "connect",
        |mut c: Caller<'_, Host>, h: u32, ep: u32, el: u32, cb: u32| -> WResult<i32> {
            let event = read_str(&c, ep, el)?;
            let host = c.data();
            if host.conns.len() >= 4096 {
                return Err(wasmi::Error::new("connection limit"));
            }
            let key = host.target(h)?.key().map_err(host_err)?;
            let id = host
                .api
                .lock()
                .unwrap()
                .connect(key, event, cb, &host.queue)
                .map_err(host_err)?;
            c.data_mut().conns.insert(id, ());
            Ok(id)
        },
    )?;
    linker.func_wrap(
        "purna",
        "disconnect",
        |mut c: Caller<'_, Host>, id: i32| -> WResult<()> {
            let host = c.data_mut();
            if host.conns.remove(&id).is_some() {
                host.api.lock().unwrap().listeners.remove(&id);
            }
            Ok(())
        },
    )?;
    wasi(linker)
}
fn wasi(linker: &mut Linker<Host>) -> WResult<()> {
    const W: &str = "wasi_snapshot_preview1";
    linker.func_wrap(
        W,
        "fd_write",
        |mut c: Caller<'_, Host>, fd: u32, iovs: u32, n: u32, written: u32| -> WResult<u32> {
            let mut total = 0u32;
            let mut data = vec![];
            for i in 0..n.min(64) {
                let iov = read_bytes(
                    &c,
                    iovs.checked_add(i * 8)
                        .ok_or_else(|| wasmi::Error::new("address overflow"))?,
                    8,
                )?;
                let (p, l) = (
                    u32::from_le_bytes(iov[0..4].try_into().unwrap()),
                    u32::from_le_bytes(iov[4..8].try_into().unwrap()),
                );
                data.extend(read_bytes(&c, p, l.min(1 << 16))?);
                total = total.saturating_add(l);
            }
            let host = c.data_mut();
            let sink = match fd {
                1 => &mut host.out,
                2 => &mut host.err,
                _ => return Ok(8),
            };
            if sink.len() < 1 << 16 {
                sink.extend(data);
            }
            write_bytes(&mut c, written, &total.to_le_bytes())?;
            Ok(0)
        },
    )?;
    linker.func_wrap(
        W,
        "proc_exit",
        |_: Caller<'_, Host>, code: u32| -> WResult<()> {
            Err(wasmi::Error::new(format!("script exited with code {code}")))
        },
    )?;
    linker.func_wrap(
        W,
        "clock_time_get",
        |mut c: Caller<'_, Host>, _id: u32, _precision: u64, out: u32| -> WResult<u32> {
            let ns = c.data().clock.elapsed().as_nanos() as u64;
            write_bytes(&mut c, out, &ns.to_le_bytes())?;
            Ok(0)
        },
    )?;
    linker.func_wrap(
        W,
        "random_get",
        |mut c: Caller<'_, Host>, buf: u32, len: u32| -> WResult<u32> {
            let mut bytes = vec![];
            for _ in 0..len.min(1 << 16) {
                let host = c.data_mut();
                host.rng ^= host.rng << 13;
                host.rng ^= host.rng >> 7;
                host.rng ^= host.rng << 17;
                bytes.push((host.rng >> 24) as u8);
            }
            write_bytes(&mut c, buf, &bytes)?;
            Ok(0)
        },
    )?;
    for name in ["environ_sizes_get", "args_sizes_get"] {
        linker.func_wrap(
            W,
            name,
            |mut c: Caller<'_, Host>, a: u32, b: u32| -> WResult<u32> {
                write_bytes(&mut c, a, &0u32.to_le_bytes())?;
                write_bytes(&mut c, b, &0u32.to_le_bytes())?;
                Ok(0)
            },
        )?;
    }
    for name in ["environ_get", "args_get"] {
        linker.func_wrap(W, name, |_: Caller<'_, Host>, _: u32, _: u32| -> u32 { 0 })?;
    }
    Ok(())
}
/// Any other WASI import the C library might pull in answers "not supported" instead of
/// failing the whole module.
fn stub_missing(linker: &mut Linker<Host>, module: &Module) -> WResult<()> {
    for import in module.imports() {
        if import.module() != "wasi_snapshot_preview1" {
            continue;
        }
        let ExternType::Func(ty) = import.ty().clone() else {
            continue;
        };
        let code = if import.name() == "fd_prestat_get" {
            8
        } else {
            52
        };
        // Names defined above are skipped by the linker error; ignore duplicates.
        let _ = linker.func_new(
            import.module(),
            import.name(),
            ty,
            move |_, _, results: &mut [Val]| {
                if let Some(r) = results.first_mut() {
                    *r = Val::I32(code);
                }
                Ok(())
            },
        );
    }
    Ok(())
}

pub(super) struct Script {
    pub name: String,
    store: Store<Host>,
    start: Option<TypedFunc<(), ()>>,
    update: Option<TypedFunc<f32, ()>>,
    dispatch: Option<TypedFunc<(u32, u32, u32), ()>>,
    init: Option<TypedFunc<(), ()>>,
    queue: Queue,
}
impl Script {
    pub fn load(
        api: &Shared,
        name: &str,
        id: Option<InstanceId>,
        root: InstanceId,
        workspace: InstanceId,
        wasm: &[u8],
    ) -> std::result::Result<Self, String> {
        let wrap = |e: wasmi::Error| e.to_string();
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm).map_err(wrap)?;
        let mut linker = Linker::new(&engine);
        link(&mut linker).map_err(wrap)?;
        stub_missing(&mut linker, &module).map_err(wrap)?;
        let queue: Queue = Arc::default();
        let host = Host {
            api: api.clone(),
            limits: StoreLimitsBuilder::new()
                .memory_size(64 << 20)
                .instances(1)
                .build(),
            env: None,
            refs: vec![ScriptValue::Nil],
            objects: HashMap::new(),
            conns: HashMap::new(),
            queue: queue.clone(),
            game: root,
            workspace,
            script: id,
            out: vec![],
            err: vec![],
            clock: Instant::now(),
            rng: 0x9E37_79B9_7F4A_7C15,
        };
        let mut store = Store::new(&engine, host);
        store.limiter(|h| &mut h.limits);
        store.set_fuel(FUEL).map_err(wrap)?;
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(wrap)?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or("module exports no memory (build with the Purna C++ flags)")?;
        let malloc = instance
            .get_typed_func::<u32, u32>(&store, "malloc")
            .map_err(|_| "module does not export malloc")?;
        store.data_mut().env = Some(Env { memory, malloc });
        Ok(Self {
            name: name.to_owned(),
            start: instance.get_typed_func(&store, "purna_start").ok(),
            update: instance.get_typed_func(&store, "purna_update").ok(),
            dispatch: instance.get_typed_func(&store, "purna_dispatch").ok(),
            init: instance.get_typed_func(&store, "_initialize").ok(),
            store,
            queue,
        })
    }
    fn explain(e: wasmi::Error) -> String {
        let text = e.to_string();
        if text.contains("fuel") {
            "execution time exceeded".into()
        } else {
            text
        }
    }
    fn entry(
        &mut self,
        f: impl FnOnce(&mut Store<Host>) -> WResult<()>,
    ) -> std::result::Result<(), String> {
        let result = self.store.set_fuel(FUEL).and_then(|_| f(&mut self.store));
        self.store.data_mut().flush();
        result.map_err(Self::explain)
    }
    /// Runs the C++ runtime initializers, then the script's `Start()`.
    pub fn start(&mut self) -> std::result::Result<(), String> {
        let (init, start) = (self.init, self.start);
        self.entry(|s| {
            if let Some(f) = init {
                f.call(&mut *s, ())?;
            }
            if let Some(f) = start {
                f.call(&mut *s, ())?;
            }
            Ok(())
        })
    }
    pub fn update(&mut self, dt: f32) -> std::result::Result<(), String> {
        let Some(update) = self.update else {
            return Ok(());
        };
        self.entry(|s| update.call(s, dt))
    }
    /// Delivers queued signal callbacks (Touched, Heartbeat, ...) into the module.
    pub fn pump(&mut self) -> std::result::Result<(), String> {
        for _ in 0..32 {
            let batch = std::mem::take(&mut *self.queue.lock().unwrap());
            let Some(dispatch) = self.dispatch.filter(|_| !batch.is_empty()) else {
                return Ok(());
            };
            for (callback, args) in batch {
                self.entry(|s| {
                    let base = if args.is_empty() {
                        0
                    } else {
                        alloc(&mut *s, args.len() as u32 * SLOT)?
                    };
                    for (i, a) in args.iter().enumerate() {
                        put(&mut *s, base + i as u32 * SLOT, a, 1)?;
                    }
                    dispatch.call(s, (callback, base, args.len() as u32))
                })?;
            }
        }
        Ok(())
    }
}
