//! The pinned wasi-sdk the engine installs for itself, so nobody has to set up a C++ toolchain.
//!
//! The archive comes from the official WebAssembly/wasi-sdk release, is checked against a SHA-256
//! recorded here, unpacked into a staging folder and only then renamed into place. Downloading is
//! off until an application calls [`allow_download`], so library users and tests never fetch it.
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// Pinned release; changing it means updating every checksum in [`asset`].
pub const VERSION: &str = "27.0";
const BASE: &str = "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-27";

/// (host triple as used in the asset name, SHA-256 of the archive).
fn asset() -> Option<(&'static str, &'static str)> {
    Some(match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "windows") => (
            "x86_64-windows",
            "4a576c13125c91996d8cc3b70b7ea0612c2044598d2795c9be100d15f874adf6",
        ),
        ("aarch64", "windows") => (
            "arm64-windows",
            "2eed3c05909e090b4bc04ed6bd3ff476d4a383d1d79c844dff1b047db5974ff2",
        ),
        ("x86_64", "linux") => (
            "x86_64-linux",
            "b7d4d944c88503e4f21d84af07ac293e3440b1b6210bfd7fe78e0afd92c23bc2",
        ),
        ("aarch64", "linux") => (
            "arm64-linux",
            "4cf4c553c4640e63e780442146f87d83fdff5737f988c06a6e3b2f0228e37665",
        ),
        ("x86_64", "macos") => (
            "x86_64-macos",
            "163dfd47f989b1a682744c1ae1f0e09a83ff5c4bbac9dcd8546909ab54cda5a1",
        ),
        ("aarch64", "macos") => (
            "arm64-macos",
            "055c3dc2766772c38e71a05d353e35c322c7b2c6458a36a26a836f9808a550f8",
        ),
        _ => return None,
    })
}

static ALLOWED: AtomicBool = AtomicBool::new(false);
static INSTALL: Mutex<()> = Mutex::new(());
static STATUS: Mutex<String> = Mutex::new(String::new());

/// Permit [`ensure`] to download. `PURNA_NO_SDK_DOWNLOAD=1` keeps it off.
pub fn allow_download() {
    if std::env::var_os("PURNA_NO_SDK_DOWNLOAD").is_none() {
        ALLOWED.store(true, Ordering::Relaxed);
    }
}
pub fn download_allowed() -> bool {
    ALLOWED.load(Ordering::Relaxed)
}
/// Last progress or failure message, for the editor's Output panel.
pub fn status() -> String {
    STATUS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}
fn report(text: String) {
    eprintln!("{text}");
    *STATUS.lock().unwrap_or_else(PoisonError::into_inner) = text;
}

/// Per-user folder that receives the managed SDK (`PURNA_DATA_DIR` overrides the root).
pub fn install_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let root = var("PURNA_DATA_DIR").or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|p| p.join("Purna"))
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|p| p.join("Library/Application Support/Purna"))
        } else {
            var("XDG_DATA_HOME")
                .or_else(|| var("HOME").map(|p| p.join(".local/share")))
                .map(|p| p.join("purna"))
        }
    });
    root.unwrap_or_else(std::env::temp_dir)
        .join(format!("wasi-sdk-{VERSION}"))
}

/// Return an SDK, downloading the pinned one if allowed and none is installed. Blocks; call it off
/// the UI thread. Concurrent callers wait for the same installation.
pub fn ensure() -> Result<PathBuf, String> {
    if let Some(found) = crate::cpp::find_sdk() {
        return Ok(found);
    }
    if !download_allowed() {
        return Err(
            "C++ scripts need wasi-sdk. Run `purna sdk` to install it, or set \
             WASI_SDK_PATH to an unpacked wasi-sdk"
                .into(),
        );
    }
    let _guard = INSTALL.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = crate::cpp::find_sdk() {
        return Ok(found);
    }
    let result = install();
    match &result {
        Ok(dir) => report(format!("wasi-sdk {VERSION} installed in {}", dir.display())),
        Err(e) => report(format!("wasi-sdk install failed: {e}")),
    }
    result
}

fn install() -> Result<PathBuf, String> {
    let (host, sha) = asset().ok_or("no pinned wasi-sdk for this platform; set WASI_SDK_PATH")?;
    let dest = install_dir();
    let parent = dest.parent().ok_or("invalid install folder")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let work = parent.join(format!(".wasi-sdk-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = (|| {
        let archive = work.join("sdk.tar.gz");
        let url = format!("{BASE}/wasi-sdk-{VERSION}-{host}.tar.gz");
        download(&url, &archive)?;
        verify(&archive, sha)?;
        report("Unpacking wasi-sdk…".into());
        let staging = work.join("sdk");
        unpack(&archive, &staging)?;
        // A half-removed or damaged older install must not block the new one.
        let _ = std::fs::remove_dir_all(&dest);
        if let Err(e) = std::fs::rename(&staging, &dest) {
            // Another process may have finished first.
            if !dest.join("share/wasi-sysroot").is_dir() {
                return Err(e.to_string());
            }
        }
        Ok(dest.clone())
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        // The blocking client's 30 s default would cut off a large download.
        .timeout(std::time::Duration::from_secs(3600))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("download failed: {e}"))?;
    let total = response.content_length().unwrap_or(0) / 1_000_000;
    let mut file = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let mut buffer = vec![0; 1 << 16];
    let (mut done, mut next) = (0u64, 0u64);
    loop {
        let n = response
            .read(&mut buffer)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            return file.flush().map_err(|e| e.to_string());
        }
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if done >= next {
            report(format!(
                "Downloading wasi-sdk {VERSION} (one time): {} / {total} MB",
                done / 1_000_000
            ));
            next += 25_000_000;
        }
    }
}

/// Fail unless the file's SHA-256 is `expected` (lowercase hex).
pub(crate) fn verify(path: &Path, expected: &str) -> Result<(), String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "checksum mismatch: expected {expected}, got {actual}"
        ))
    }
}

/// Unpack a `.tar.gz`, dropping its single top-level folder and refusing paths that leave `to`.
pub(crate) fn unpack(archive: &Path, to: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    // Links that could not be created (Windows without the symlink right): copied afterwards.
    let mut links: Vec<(PathBuf, PathBuf)> = vec![];
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let relative: PathBuf = path
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .skip(1)
            .collect();
        if relative.as_os_str().is_empty() {
            continue;
        }
        if !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(format!("unsafe path in archive: {}", path.display()));
        }
        let out = to.join(&relative);
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let kind = entry.header().entry_type();
        if kind.is_hard_link() {
            // Hard link names are archive paths, so strip the top folder from them too.
            if let Ok(Some(target)) = entry.link_name() {
                let target: PathBuf = target.components().skip(1).collect();
                links.push((out, to.join(target)));
            }
        } else if let Err(e) = entry.unpack(&out) {
            match entry.link_name() {
                Ok(Some(target)) if kind.is_symlink() => {
                    let base = out.parent().unwrap_or(to).to_path_buf();
                    links.push((out, base.join(target)));
                }
                _ => return Err(format!("cannot unpack {}: {e}", relative.display())),
            }
        }
    }
    // Links may point at other links, so retry while progress is made.
    while !links.is_empty() {
        let before = links.len();
        links.retain(|(out, target)| std::fs::copy(target, out).is_err());
        if links.len() == before {
            return Err(format!("cannot create link {}", links[0].0.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(dir: &Path, entries: &[(&str, &str)]) -> PathBuf {
        let path = dir.join("a.tar.gz");
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gz);
        for (name, body) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o644);
            // Write the name bytes directly so hostile paths can be constructed.
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_cksum();
            tar.append(&header, body.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        path
    }
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("purna-sdk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn checksum_and_unpack() {
        let dir = scratch("ok");
        let file = dir.join("abc");
        std::fs::write(&file, "abc").unwrap();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        verify(&file, abc).unwrap();
        assert!(verify(&file, &abc.replace('b', "c")).is_err());
        let tar = archive(&dir, &[("top/bin/clang++", "x")]);
        unpack(&tar, &dir.join("out")).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("out/bin/clang++")).unwrap(),
            "x"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn refuses_traversal() {
        let dir = scratch("evil");
        let tar = archive(&dir, &[("top/../../escape", "x")]);
        assert!(unpack(&tar, &dir.join("out")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn download_is_off_by_default() {
        assert!(!download_allowed());
    }
}
