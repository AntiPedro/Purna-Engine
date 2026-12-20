// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Script errors as Roblox's Output shows them: `Workspace.Script:12: message`, without mlua's
//! `runtime error:` prefix or its Rust-side stack traceback.

use mlua::Error;

const TRACEBACK: &str = "\nstack traceback:";

pub fn roblox_message(e: &Error) -> String {
    match e {
        Error::RuntimeError(m) => strip(m),
        Error::SyntaxError { message, .. } => strip(message),
        Error::CallbackError { cause, .. } => roblox_message(cause),
        Error::WithContext { cause, .. } => roblox_message(cause),
        Error::ExternalError(inner) => strip(&inner.to_string()),
        other => strip(&other.to_string()),
    }
}

fn strip(message: &str) -> String {
    let m = message.strip_prefix("runtime error: ").unwrap_or(message);
    m.split(TRACEBACK).next().unwrap_or(m).trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_and_traceback_are_removed() {
        let e = Error::runtime("Workspace.Script:3: boom\nstack traceback:\n\t[C]: in ?");
        assert_eq!(roblox_message(&e), "Workspace.Script:3: boom");
    }

    #[test]
    #[allow(clippy::arc_with_non_send_sync)] // mlua's CallbackError type requires an Arc
    fn callback_errors_show_their_cause() {
        let e = Error::CallbackError {
            traceback: "x".into(),
            cause: std::sync::Arc::new(Error::runtime("Script:1: bad")),
        };
        assert_eq!(roblox_message(&e), "Script:1: bad");
    }
}
