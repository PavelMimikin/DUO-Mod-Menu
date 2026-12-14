// SPDX-License-Identifier: GPL-3.0-or-later
//! Two real UDP peers with the game's rendering/audio callbacks replaced by stubs.
#![allow(dead_code)]
#[path = "../src/characters.rs"]
mod characters;
#[path = "../src/logger.rs"]
mod logger;
#[path = "../src/net/mod.rs"]
mod net;
#[path = "../src/profile.rs"]
mod profile;
#[path = "../src/session.rs"]
mod session;
mod stats {
    pub fn mark_unsent() {}
}
#[path = "../src/companion.rs"]
mod companion;
#[path = "../src/preference_file.rs"]
mod preference_file;
#[path = "../src/road.rs"]
mod road;
#[path = "../src/training.rs"]
mod training;
mod profiler {
    pub struct MpProfiler;
    impl MpProfiler {
        pub fn is_enabled(&self) -> bool {
            false
        }
        pub fn record_net_worker_us(&self, _: u32) {}
    }
}
mod voice {
    pub fn set_enabled(_: bool) {}
    pub fn set_volume(_: u8) {}
    use vicelink_mp_proto::voice::VoiceMsg;
    pub fn take_outgoing() -> Option<VoiceMsg> {
        None
    }
    pub fn on_incoming(_: &VoiceMsg) {}
}
mod coop {
    pub fn on_net_event(_: &vicelink_mp_server::SessionEvent) {}
    pub fn active() -> bool {
        true
    }
    pub fn in_cutscene() -> bool {
        false
    }
    pub fn others_on_mission() -> bool {
        false
    }
    pub fn sharing_mission() -> bool {
        false
    }
    pub fn duo_command(_: String) -> bool {
        true
    }
}
mod toasts {
    pub enum ToastKind {
        Info,
    }
    pub fn push(_: ToastKind, _: &str, _: std::time::Instant) {}
}
#[path = "../src/duo_state.rs"]
mod duo_state;
#[test]
fn practice_live() {
    use net::{InboundMsg, NetEvent};
    use std::time::{Duration, Instant};
    use vicelink_mp_proto::{PlayerState, pflag};
    use vicelink_mp_server::{Config, SessionEvent};
    let server = vicelink_mp_server::start_practice(Config {
        host_name: Some("Tester".into()),
        password: "test".into(),
        ..Default::default()
    })
    .unwrap();
    let port = server.port();
    let net = net::NetClient::connect(
        session::JoinTarget::Udp {
            host: "127.0.0.1".into(),
            port,
            display: format!("127.0.0.1:{port}"),
        },
        "Tester".into(),
        net::NetConfig {
            password: "test".into(),
            ..Default::default()
        },
        None,
        None,
    )
    .unwrap();
    let mut bot = training::Training::default();
    let mut id = 0;
    let mut requested = false;
    let mut seen = false;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) && !seen {
        while let Some(e) = net.queues().inbound_events.pop() {
            match e {
                NetEvent::Connected(info) => id = info.player_id,
                NetEvent::ServerNotice(SessionEvent::DuoPin {
                    player,
                    point: Some(point),
                }) if player != id => {
                    assert!(road::decode(point).is_some());
                    seen = true
                }
                _ => {}
            }
        }
        if id != 0 {
            bot.tick(Some(port), "test", id, &Default::default(), Instant::now());
            net.outbound_sender().send_player_state(PlayerState {
                pos: [20., 30., 5.],
                flags: pflag::ON_FOOT,
                model_hash: 2,
                ..Default::default()
            });
            while let Some(e) = net.queues().inbound_states.pop() {
                if let InboundMsg::PlayerState { msg, .. } = e
                    && msg.player_id != id
                {
                    assert!(msg.state.is_valid());
                    assert_ne!(msg.state.model_hash, 0);
                    if !requested {
                        duo_state::bot_cmd(2);
                        requested = true;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bot.reset();
    net.leave();
    server.stop().unwrap();
    assert_ne!(id, 0);
    assert!(requested, "missing companion state");
    assert!(seen, "missing companion ping");
}

#[path = "../src/config.rs"]
mod config;
#[path = "../src/friends.rs"]
mod friends;
mod sound {
    pub const GAME_SOUNDS: [(); 8] = [(); 8];
}
mod sync {
    pub mod combat {
        pub fn set_host_pvp_setting(_: bool) {}
    }
    pub mod world_rules {
        pub fn set_live(_: bool, _: bool, _: bool) {}
    }
    pub mod players {
        pub mod seat {
            pub fn set_enter_anim_enabled(_: bool) {}
        }
    }
    pub mod markers {
        pub fn set_nameplates_enabled(_: bool) {}
        pub fn set_player_blips_enabled(_: bool) {}
    }
}
#[test]
fn practice_preferences_migrate_reload_and_do_not_mutate_legacy() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("mp.ini");
    let new = dir.path().join("DUO.ini");
    let text = "[mp]\nplayer_name = Тест\nfriend_key = 1234567890abcdef\nnameplates = true\nplayer_blips = true\nduo_v2 = {\"cockpit\":2,\"left\":true,\"zoom\":4,\"lift\":6}\n[server]\npassword = only_local\n";
    std::fs::write(&old, text).unwrap();
    let (mut prefs, _) = config::MpConfig::load_or_create(&old);
    assert!(prefs.duo.left && prefs.duo.pings && !prefs.duo.showcase && prefs.duo.autosave);
    prefs.duo.hour = 19;
    prefs.duo.minute_slot = 4;
    prefs.duo.weather_index = 81;
    prefs.duo.follow = 2;
    prefs.duo.mode = 1;
    prefs.duo.near = 0;
    prefs.duo.autosave = false;
    prefs.duo.regen = true;
    prefs.save(&new).unwrap();
    let (copy, created) = config::MpConfig::load_or_create(&new);
    assert!(!created);
    assert_eq!(copy.duo, prefs.duo);
    assert_eq!(copy.player_name, "Тест");
    assert_eq!(copy.server_password, "only_local");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), text);
}
