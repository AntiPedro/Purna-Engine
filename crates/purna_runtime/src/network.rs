//! Simulated transport between local Play VMs. Reliable sends keep FIFO ordering.
use super::*;
use purna_core::{gui, ClassName as C};
use purna_script::Packet;
use std::collections::VecDeque;
#[derive(Default)]
pub(super) struct Bridge {
    pub inbound: Link,
    pub outbound: Link,
}
#[derive(Default)]
pub(super) struct Link {
    queue: VecDeque<(u64, Packet)>,
    loss: f64,
}
fn settings(d: &DataModel) -> Option<InstanceId> {
    d.children(d.service(C::Workspace))
        .iter()
        .copied()
        .find(|&i| d.class(i) == Some(C::NetworkSettings) && gui::flag(d, i, "Enabled", true))
}
impl Link {
    pub(super) fn transfer(
        &mut self,
        d: &DataModel,
        tick: u64,
        mut packets: Vec<Packet>,
        outbound: bool,
    ) -> Vec<Packet> {
        let settings = if packets.is_empty() {
            None
        } else {
            settings(d)
        };
        if self.queue.is_empty() && settings.is_none() {
            return packets;
        }
        let read = |key: &str| settings.map_or(0., |i| f64::from(gui::number(d, i, key, 0.)));
        let (delay, loss) = if outbound {
            (
                read("OutboundNetworkMinDelayMs"),
                read("OutboundNetworkLossPercent"),
            )
        } else {
            (
                read("InboundNetworkMinDelayMs"),
                read("InboundNetworkLossPercent"),
            )
        };
        let wait = (delay.clamp(0., 5000.) / (1000. * DT)).ceil() as u64;
        let loss = loss.clamp(0., 100.);
        if loss > 0. {
            packets.retain(|p| {
                if !p.unreliable(d) {
                    return true;
                }
                self.loss += loss;
                if self.loss >= 100. {
                    self.loss -= 100.;
                    false
                } else {
                    true
                }
            });
        }
        if wait == 0 && self.queue.is_empty() {
            return packets;
        }
        let mut ready = Vec::new();
        while self.queue.front().is_some_and(|(due, _)| *due <= tick) {
            ready.push(self.queue.pop_front().unwrap().1);
        }
        let due = self
            .queue
            .back()
            .map_or(tick + wait, |(last, _)| (*last).max(tick + wait));
        for packet in packets {
            if self.queue.len() >= 4096 {
                // Shorten the simulated delay under load instead of losing reliable calls.
                ready.push(self.queue.pop_front().unwrap().1);
            }
            self.queue.push_back((due, packet));
        }
        ready
    }
}

#[test]
fn emulation_delays_reliable_and_drops_only_unreliable() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = DataModel::new();
    super::clear_starter_script(&mut d);
    let ws = d.service(C::Workspace);
    let net = d.create(C::NetworkSettings, ws)?;
    d.set_property(net, "OutboundNetworkMinDelayMs", Value::Number(100.))?;
    d.set_property(net, "OutboundNetworkLossPercent", Value::Number(100.))?;
    for (kind, name) in [
        (C::RemoteEvent, "Safe"),
        (C::UnreliableRemoteEvent, "Lossy"),
    ] {
        let id = d.create(kind, ws)?;
        d.set_name(id, name)?;
    }
    let server = d.create(C::Script, d.service(C::ServerScriptService))?;
    d.set_property(
        server,
        "Source",
        Value::Text(
            r#"#include <Purna.hpp>
void Start(){
 auto ws=purna::workspace();
 ws.FindFirstChild("Safe").Connect("OnServerEvent",[](const Args&){purna::Print("reliable");});
 ws.FindFirstChild("Lossy").Connect("OnServerEvent",[](const Args&){purna::Print("lost");});
}"#
            .into(),
        ),
    )?;
    let client = d.create(C::LocalScript, d.service(C::StarterGui))?;
    d.set_property(
        client,
        "Source",
        Value::Text(
            r#"#include <Purna.hpp>
void Start(){
 auto ws=purna::workspace();
 ws.FindFirstChild("Safe").Call("FireServer",{1});
 ws.FindFirstChild("Lossy").Call("FireServer",{1});
}"#
            .into(),
        ),
    )?;
    let mut play = Play::start(&mut d, Mode::Test)?;
    let saw = |sim: &Play, name: &str| {
        sim.output
            .iter()
            .any(|(_, msg)| matches!(msg,Message::Print(s) if s==name))
    };
    for _ in 0..5 {
        play.advance(&mut d, DT, &Input::default());
    }
    assert!(!saw(&play, "reliable"));
    for _ in 0..25 {
        play.advance(&mut d, DT, &Input::default());
    }
    assert!(!play.has_errors(), "{:?}", play.output);
    assert!(saw(&play, "reliable") && !saw(&play, "lost"));
    Ok(())
}
