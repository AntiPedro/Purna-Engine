// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Concise diagnostics for the Output panel.
const TRACEBACK: &str = "\nstack traceback:";

pub fn roblox_message(e: &dyn std::error::Error) -> String {
    if let Some(cause) = e.source() {
        return roblox_message(cause);
    }
    strip(&e.to_string())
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
        let e = std::io::Error::other("Workspace.Script:3: boom\nstack traceback:\n\t[C]: in ?");
        assert_eq!(roblox_message(&e), "Workspace.Script:3: boom");
    }

    #[test]
    fn callback_errors_show_their_cause() {
        #[derive(Debug)]
        struct Callback(std::io::Error);
        impl std::fmt::Display for Callback {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "callback")
            }
        }
        impl std::error::Error for Callback {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let e = Callback(std::io::Error::other("Script:1: bad"));
        assert_eq!(roblox_message(&e), "Script:1: bad");
    }
}
