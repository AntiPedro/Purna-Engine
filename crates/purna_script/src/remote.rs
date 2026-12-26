//! The boundary between a script VM and a real network transport.
use super::*;

/// A remote event leaving a VM.
#[derive(Clone, Debug)]
pub struct Remote {
    pub remote: InstanceId,
    /// The player named by `FireClient`; `None` for broadcasts and client messages.
    pub to: Option<InstanceId>,
    /// `OnServerEvent` or `OnClientEvent`.
    pub event: String,
    pub args: Vec<Value>,
}

fn plain(value: &ScriptValue) -> Option<Value> {
    Some(match value {
        ScriptValue::Boolean(b) => Value::Bool(*b),
        ScriptValue::Number(n) => Value::Number(*n),
        ScriptValue::String(s) => Value::Text(s.clone()),
        ScriptValue::Vector(v) => Value::Vector3(*v),
        _ => return None,
    })
}

fn scripted(value: &Value) -> ScriptValue {
    match value {
        Value::Bool(b) => ScriptValue::Boolean(*b),
        Value::Number(n) => ScriptValue::Number(*n),
        Value::Text(s) => ScriptValue::String(s.clone()),
        Value::Vector3(v) | Value::Color3(v) => ScriptValue::Vector(*v),
        _ => ScriptValue::Nil,
    }
}

impl Runtime {
    /// Queue remote events for a transport instead of firing them in this VM.
    pub fn networked(&mut self) -> ApiResult<()> {
        let mut api = self.api.lock().unwrap();
        api.bridged = true;
        api.networked = true;
        Ok(())
    }
    /// Remote events waiting to be sent. Only booleans, numbers, strings and vectors travel.
    pub fn take_remotes(&mut self) -> Vec<Remote> {
        self.take_outbox()
            .into_iter()
            .filter_map(|p| {
                let Key::Obj(remote) = p.target else {
                    return None;
                };
                // `FireServer` puts the local player first; the server supplies its own.
                let skip = usize::from(p.event == "OnServerEvent");
                Some(Remote {
                    remote,
                    to: p.to,
                    args: p.args.iter().skip(skip).filter_map(plain).collect(),
                    event: p.event,
                })
            })
            .collect()
    }
    /// Fire `OnServerEvent` for a message the server has validated.
    pub fn remote_from_client(
        &mut self,
        d: &mut DataModel,
        remote: InstanceId,
        player: InstanceId,
        args: &[Value],
    ) -> Vec<Message> {
        let mut all = vec![ScriptValue::obj(player)];
        all.extend(args.iter().map(scripted));
        self.deliver(
            d,
            &[Packet {
                target: Key::Obj(remote),
                to: None,
                event: "OnServerEvent".into(),
                args: all,
            }],
        )
    }
    /// Fire `OnClientEvent` for a message from the server.
    pub fn remote_from_server(
        &mut self,
        d: &mut DataModel,
        remote: InstanceId,
        args: &[Value],
    ) -> Vec<Message> {
        self.deliver(
            d,
            &[Packet {
                target: Key::Obj(remote),
                to: None,
                event: "OnClientEvent".into(),
                args: args.iter().map(scripted).collect(),
            }],
        )
    }
}
