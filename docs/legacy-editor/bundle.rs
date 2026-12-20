//! Local, same-platform deployment. Only the explicitly named player opens a sibling project.
use crate::state::{Dock, Scene, UiState};
use purna_core::DataModel;
use std::{env, error::Error, fs, path::Path};
type Outcome<T> = Result<T, Box<dyn Error>>;
fn read(path: &Path) -> Outcome<DataModel> {
    let scene = DataModel::from_purna(&fs::read_to_string(path)?)?;
    purna_script::validate(&scene)?;
    Ok(scene)
}
pub fn launch(scene: &mut Scene, ui: &mut UiState) -> Outcome<bool> {
    let exe = env::current_exe()?;
    if exe.file_stem().and_then(|x| x.to_str()) == Some("purna_player") {
        scene.0 = read(&exe.with_file_name("game.purna"))?;
        ui.dispatch("Play", &mut Dock::default(), &mut scene.0);
        if !ui.actions.testing() {
            return Err("Unable to start player".into());
        }
        ui.standalone = true;
        return Ok(true);
    }
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => Ok(true),
        [cmd] if cmd == "--screenshot" => {
            fs::create_dir_all("docs/screenshots")?;
            ui.actions.started = Some(std::time::Instant::now());
            Ok(true)
        }
        [cmd, src] if cmd == "check" => {
            let d = read(Path::new(src))?;
            println!("Valid project: {} instances", d.len());
            Ok(false)
        }
        [cmd, src, dir] if cmd == "build" => {
            if cfg!(feature = "dev") {
                return Err("Build with static Bevy (disable dev)".into());
            }
            let d = read(Path::new(src))?;
            let data = d.to_purna()?;
            let out = Path::new(dir);
            fs::create_dir(out)?;
            fs::write(out.join("game.purna"), data)?;
            fs::write(out.join("LICENSE.txt"), include_str!("../../../LICENSE"))?;
            fs::copy(
                exe,
                out.join(format!("purna_player{}", env::consts::EXE_SUFFIX)),
            )?;
            println!("Player bundle: {}", out.display());
            Ok(false)
        }
        _ => Err(
            "Usage: cargo purna check game.purna | cargo purna build game.purna NEW_DIRECTORY"
                .into(),
        ),
    }
}
