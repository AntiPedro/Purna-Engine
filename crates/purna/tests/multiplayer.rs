//! A server and a client as two separate processes, talking over localhost.
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

#[test]
fn server_and_client_processes_play_together() {
    // The example scripts are C++; without the pinned SDK there is nothing to run.
    if std::env::var_os("PURNA_REQUIRE_WASI").is_none() && purna_script::ensure_wasi_sdk().is_err()
    {
        eprintln!("SKIPPED: no wasi-sdk");
        return;
    }
    let binary = env!("CARGO_BIN_EXE_purna");
    let mut server = Command::new(binary)
        .args(["serve", "127.0.0.1:0", "demo", "240"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("start server");
    let mut lines = BufReader::new(server.stdout.take().expect("pipe")).lines();
    let address = lines.find_map(|line| line.ok()?.strip_prefix("listening ").map(str::to_owned));
    let client = address.as_ref().map(|address| {
        Command::new(binary)
            .args(["join", address])
            .output()
            .expect("run client")
    });
    let _ = server.kill();
    let _ = server.wait();
    let client = client.expect("server never listened");
    let mut errors = String::new();
    let _ = (&client.stderr[..]).read_to_string(&mut errors);
    let out = String::from_utf8_lossy(&client.stdout);
    assert!(client.status.success(), "{out}\n{errors}");
    let moved: f32 = out
        .lines()
        .find_map(|l| l.strip_prefix("moved ")?.parse().ok())
        .expect("distance");
    assert!(moved > 8., "{out}\n{errors}");
    // The client asked for 1000; the server's C++ granted at most 10.
    assert!(out.lines().any(|l| l == "granted 10"), "{out}\n{errors}");
}
