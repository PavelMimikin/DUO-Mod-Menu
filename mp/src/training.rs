// SPDX-License-Identifier: GPL-3.0-or-later
//! Practice partner. A normal second NetClient on a private IPv4 loopback server.
//! Only reads its own queues. Does not borrow the real player's network or voice state.
use crate::{
    companion::Follow,
    duo_state as ds,
    net::{InboundMsg, NetClient, NetConfig, NetEvent},
    session::JoinTarget,
};
use std::time::{Duration, Instant};
use vicelink_mp_proto::{EventPayload, PlayerState, caps};
use vicelink_mp_server::SessionEvent;
#[derive(Default)]
pub struct Training {
    peer: Option<NetClient>,
    port: Option<u16>,
    id: u16,
    lead: Option<PlayerState>,
    follow: Follow,
    last: Option<Instant>,
    pin_at: Option<Instant>,
    last_reply: Option<Instant>,
    model: u64,
}
impl Training {
    pub fn reset(&mut self) {
        if let Some(p) = self.peer.take() {
            p.leave_in_background()
        }
        *self = Self::default();
        ds::bot_update(0);
        ds::take_bot();
    }
    fn connect(&mut self, port: u16, pass: &str) {
        self.id = 0;
        self.lead = None;
        self.follow = Default::default();
        self.last = None;
        let cfg = NetConfig {
            practice: true,
            password: pass.into(),
            caps: caps::ALL_V3 & !caps::VOICE & !caps::PED_POSE,
            ..NetConfig::default()
        };
        let target = JoinTarget::Udp {
            host: "127.0.0.1".into(),
            port,
            display: format!("127.0.0.1:{port}"),
        };
        self.peer = NetClient::connect(target, "Сэм [бот]".to_string(), cfg, None, None).ok();
        ds::bot_update(if self.peer.is_some() { 1 } else { 4 });
    }
    pub fn tick(
        &mut self,
        port: Option<u16>,
        password: &str,
        host_id: u16,
        d: &ds::Settings,
        now: Instant,
    ) {
        if port != self.port {
            self.reset();
            self.port = port;
            if let Some(port) = port {
                self.connect(port, password)
            }
        }
        let Some(port) = port else { return };
        let action = ds::take_bot();
        if action == 3 {
            if let Some(p) = self.peer.take() {
                p.leave_in_background();
                ds::bot_update(3)
            } else {
                self.connect(port, password)
            }
            return;
        }
        let Some(peer) = self.peer.as_ref() else {
            return;
        };
        if peer.is_finished() {
            if let Some(p) = self.peer.take() {
                p.leave_in_background();
            }
            ds::bot_update(4);
            return;
        }
        let q = peer.queues();
        let out = peer.outbound_sender();
        let say = |text: String| {
            let _ = out.send_reliable_event(EventPayload::Chat { text });
        };
        while let Some(e) = q.inbound_events.pop() {
            match e {
                NetEvent::Connected(info) => {
                    self.id = info.player_id;
                    ds::bot_update(2);
                    say("/duoready 1".into());
                    say("Я на месте. Проверим метки?".into())
                }
                NetEvent::ServerNotice(SessionEvent::DuoPin { player, point })
                    if player == host_id =>
                {
                    self.follow.pin = point.and_then(crate::road::decode);
                    self.pin_at = Some(now);
                    if self.follow.pin.is_some() {
                        say("Вижу метку.".into())
                    }
                }
                NetEvent::Message(InboundMsg::ReliableEvent(e)) if e.sender_id == host_id => {
                    match e.payload {
                        EventPayload::Chat { .. }
                            if self.last_reply.is_none_or(|t| {
                                now.saturating_duration_since(t) > Duration::from_secs(3)
                            }) =>
                        {
                            self.last_reply = Some(now);
                            say("Сообщение получил.".into());
                        }
                        EventPayload::Jump { .. }
                            if d.follow == 0
                                && let Some(v) = self.follow.state
                                && !v.in_vehicle() =>
                        {
                            let _ = out.send_reliable_event(EventPayload::Jump {
                                pos: v.pos,
                                heading_deg: v.heading_deg,
                            });
                        }
                        _ => {}
                    }
                }
                NetEvent::ServerNotice(SessionEvent::Teleport { to, .. }) if to == host_id => {
                    self.follow.regroup = true
                }
                _ => {}
            }
        }
        while let Some(msg) = q.inbound_states.pop() {
            if let InboundMsg::PlayerState { msg, .. } = msg
                && msg.player_id == host_id
                && msg.state.is_valid()
            {
                self.lead = Some(msg.state)
            }
        }
        if self.id == 0 {
            return;
        }
        if action == 1 {
            self.follow.regroup = true
        }
        if action == 2
            && let Some(v) = self.follow.state
            && let Some([x, y, z]) = crate::road::encode(v.pos)
        {
            say(format!("/duoping {x},{y},{z}"))
        }
        if self
            .pin_at
            .is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(20))
        {
            self.follow.pin = None;
        }
        let Some(lead) = self.lead else { return };
        let dt = self
            .last
            .map_or(0.05, |t| now.saturating_duration_since(t).as_secs_f32());
        if dt < 0.033 {
            return;
        }
        self.last = Some(now);
        if self.model == 0 || crate::characters::checked(self.model) == Some(false) {
            self.model = crate::characters::all()
                .iter()
                .find(|e| {
                    e.category == "Ambient Male" && crate::characters::checked(e.key) == Some(true)
                })
                .or_else(|| {
                    crate::characters::all().iter().find(|e| {
                        e.category == "Ambient Male"
                            && crate::characters::checked(e.key) != Some(false)
                    })
                })
                .map_or(0, |e| e.key);
        }
        let old = self.follow.state.map_or(0, |p| p.vehicle_net_id);
        if let Some(state) = self
            .follow
            .tick(lead, self.model, dt, d.follow, d.gap, d.passenger)
        {
            if old != state.vehicle_net_id {
                if old != 0 {
                    let _ = out.send_reliable_event(EventPayload::ExitVehicle {
                        vehicle_net_id: old,
                        seat: 1,
                    });
                }
                if state.in_vehicle() {
                    let _ = out.send_reliable_event(EventPayload::EnterVehicle {
                        vehicle_net_id: state.vehicle_net_id,
                        seat: 1,
                    });
                }
            }
            out.send_player_state(state);
        }
    }
}
