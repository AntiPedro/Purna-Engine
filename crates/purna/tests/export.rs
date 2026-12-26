//! The editor exports with `purna build`; check that path with the real binary.
use std::path::Path;
use std::process::Command;

fn purna(args: &[&str], folder: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_purna"))
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run purna");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[test]
fn a_saved_game_is_checked_and_exported_once() {
    if std::env::var_os("PURNA_REQUIRE_WASI").is_none() && purna_script::ensure_wasi_sdk().is_err()
    {
        eprintln!("SKIPPED: no wasi-sdk");
        return;
    }
    let folder =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("export-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for args in [
        &["example", "0", "game.purna"][..],
        &["--check", "game.purna"],
        &["build", "game.purna", "package"],
    ] {
        let (ok, text) = purna(args, &folder);
        assert!(ok, "{args:?}: {text}");
    }
    let package = std::fs::read(folder.join("package")).unwrap();
    let runner = std::fs::metadata(env!("CARGO_BIN_EXE_purna"))
        .unwrap()
        .len();
    assert!(package.len() as u64 > runner);
    let (again, _) = purna(&["build", "game.purna", "package"], &folder);
    assert!(!again, "an existing package must not be replaced");
    assert!(std::fs::read(folder.join("package")).unwrap() == package);
    let _ = std::fs::remove_dir_all(folder);
}
