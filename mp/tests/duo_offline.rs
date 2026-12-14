// SPDX-License-Identifier: GPL-3.0-or-later
//! Cross-platform tests for the actual DUO controller and settings. Only outside game,
//! session and OS services are simulated. No game files or network access required.
#![allow(dead_code)]
use std::time::Instant;
use vicelink_mp_ui::model::{MenuAnchor, MenuPlacement};
use vicelink_mp_ui::{
    FontAtlas, InputEvent, Menu, MenuItem, MenuItemKind, MenuPage, UiAction, UiState, build_layout,
    font, handle_ui_input, icons, layout, model, nameplates, quad, renderer,
};
#[path = "../src/duo_state.rs"]
mod duo_state;
#[path = "../../crates/vicelink-mp-ui/src/preview.rs"]
mod preview;
#[path = "../src/road.rs"]
mod road;
mod toasts {
    pub enum ToastKind {
        Info,
    }
    pub fn push(_: ToastKind, _: &str, _: std::time::Instant) {}
}
mod coop {
    pub fn active() -> bool {
        true
    }
    pub fn in_cutscene() -> bool {
        false
    }
    pub fn sharing_mission() -> bool {
        false
    }
    pub fn others_on_mission() -> bool {
        false
    }
    pub fn holding() -> u32 {
        0
    }
    pub fn choosing() -> bool {
        false
    }
    pub fn duo_command(s: String) -> bool {
        s.starts_with("/duoready ")
    }
}
mod config {
    pub fn set_live_pose_sync(_: bool) {}
}
mod sync {
    pub mod markers {
        pub fn set_nameplates_enabled(_: bool) {}
        pub fn set_player_blips_enabled(_: bool) {}
    }
    pub mod players {
        pub mod seat {
            pub fn set_enter_anim_enabled(_: bool) {}
        }
    }
    pub mod combat {
        pub fn set_host_pvp_setting(_: bool) {}
    }
    pub mod world_env {
        use std::sync::atomic::{AtomicU16, Ordering::*};
        pub static TIME: AtomicU16 = AtomicU16::new(0);
        pub fn request_host_time(h: u8, m: u8) {
            TIME.store(u16::from(h) * 60 + u16::from(m), Release);
        }
        pub fn request_freeze_time(_: bool) {}
        pub fn request_next_weather() {}
        pub fn duo_weather(_: u16) {}
    }
}
mod input {
    pub fn is_nav_bindable_vk(vk:u32) -> bool {
    (0x08..=0xFE).contains(&vk) && !matches!(vk,0x1B|0x10..=0x12|0x14|0x5B..=0x5D|0xA0..=0xA5)
}
    pub fn is_bindable_vk(vk: u32) -> bool {
    (0x08..=0xFE).contains(&vk)
        && !matches!(
            vk,
            0x08 | 0x0D
                | 0x10..=0x12
                | 0x14
                | 0x1B
                | 0x25..=0x28
                | 0x5B..=0x5D
                | 0x60
                | 0x62
                | 0x64
                | 0x65
                | 0x66
                | 0x68
                | 0xA0..=0xA5
        )
}
    pub use vicelink_mp_ui::input::*;
    pub fn monotonic_ms() -> u64 {
        500
    }
}
mod profile {
    pub fn has_character() -> bool {
        true
    }
    pub fn play_story() -> bool {
        true
    }
}
#[derive(Default)]
struct MpConfig {
    server_password: String,
    coop: bool,
    public: bool,
    max_players: u8,
    server_port: u16,
    pvp: bool,
    use_tunnel: bool,
    npc_sync: bool,
    nameplates: bool,
    player_blips: bool,
    pose_sync: bool,
    enter_vehicle_anim: bool,
    duo: duo_state::Settings,
}
#[derive(Default)]
struct Member {
    id: u16,
}
#[derive(Default)]
struct Session {
    connected: bool,
    is_hosting: bool,
    roster: Vec<Member>,
    local_player_id: u16,
}
impl Session {
    fn is_connected(&self) -> bool {
        self.connected
    }
    fn is_connecting(&self) -> bool {
        false
    }
}
#[derive(Default)]
struct Host {
    active: bool,
}
#[derive(Default)]
struct AboutSnapshot;
#[derive(Default)]
struct MenuSideEffects {
    save_config: bool,
    session_action: Option<MenuSessionAction>,
}
#[derive(Eq, PartialEq, Debug)]
enum MenuSessionAction {
    StartHosting,
}
fn max_players_choice_index(_: u8) -> usize {
    0
}
struct MpMenuController {
    config: MpConfig,
    ui: UiState,
    session: Session,
    host: Host,
    duo_refresh_ms: u64,
    duo_preview_requested: bool,
    pick_trying: Option<u32>,
    host_copy_feedback: Option<String>,
}
include!("../src/duo.rs");
impl MpMenuController {
    fn new(config: MpConfig, _: AboutSnapshot) -> Self {
        let mut ui = UiState::new();
        ui.menu = Menu::new(vec![
            duo_home(),
            MenuPage::new("duo_search", "Поиск по меню", vec![MenuItem::label("search_hint", "Поиск", "")]),
            duo_extras(),
            duo_interface(&config.duo),
            duo_garage(&config.duo),
            duo_routes(&config.duo),
            duo_meter_style(&config.duo),
            duo_page(),
            duo_speed_page(&config.duo),
            duo_world_page(&config.duo),
            duo_time_page(&config.duo),
            duo_sky_page(&config.duo),
            duo_city_page(&config.duo),
            duo_story_page(&config.duo),
            duo_hero_page(&config),
            duo_solo(),
            duo_cheats(&config.duo),
            duo_health(),
            duo_team(),
            duo_signals(&config),
            duo_storage(&config.duo),
            duo_service(),
            duo_create(&config.duo),
            MenuPage::new(
                "settings",
                "Настройки",
                vec![MenuItem::submenu(
                    "d_storage_go",
                    "Сохранение настроек",
                    "duo_storage",
                )],
            ),
        ])
        .with_placement(MenuPlacement::new(MenuAnchor::Right, 0, 0));
        Self {
            config,
            ui,
            session: Session::default(),
            host: Host::default(),
            duo_refresh_ms: 0,
            duo_preview_requested: false,
            pick_trying: None,
            host_copy_feedback: None,
        }
    }
    fn sync_character_pages(&mut self) {}
    fn set_label_value(&mut self, page: &str, row: &str, v: &str) {
        if let Some(i) = self
            .ui
            .menu
            .page_mut(page)
            .and_then(|p| p.items.iter_mut().find(|i| i.id == row))
        {
            duo_label(i, v)
        }
    }
    fn set_toggle_value(&mut self, page: &str, row: &str, v: bool) {
        if let Some(i) = self
            .ui
            .menu
            .page_mut(page)
            .and_then(|p| p.items.iter_mut().find(|i| i.id == row))
        {
            set_duo_value(i, v as u8)
        }
    }
    fn handle_event(&mut self, ev: InputEvent) -> MenuSideEffects {
        let mut fx = MenuSideEffects::default();
        match handle_ui_input(&mut self.ui, ev) {
            Some(UiAction::Triggered(id)) if id == "duo_launch" => self.duo_launch(&mut fx),
            Some(UiAction::Triggered(id)) => self.duo_action(&id, &mut fx),
            Some(UiAction::ChoiceChanged { id, index, .. }) => {
                self.duo_setting(&id, index, &mut fx)
            }
            Some(UiAction::ToggleChanged { id, value }) => {
                self.duo_setting(&id, value as usize, &mut fx)
            }
            Some(UiAction::PageChanged(_)) => self.duo_refresh(),
            _ => {}
        }
        self.duo_tick();
        fx
    }
}
#[test]
fn duo_the_host_edits_world_the_guest_keeps_local_hud() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    m.session.connected = true;
    m.session.local_player_id = 1;
    m.session.roster.push(Member { id: 2 });
    m.ui.menu.open_menu();
    assert!(m.ui.menu.push_page("duo_world"));
    let mut fx = MenuSideEffects::default();
    m.duo_refresh();
    m.duo_action("d_sunset", &mut fx);
    m.duo_setting("d_crowd", 2, &mut fx);
    assert_eq!(m.config.duo.rules.walkers, 0);
    assert_eq!(env_duo::TIME.load(std::sync::atomic::Ordering::Acquire), 0);
    m.duo_setting("d_unit", 1, &mut fx);
    assert!(fx.save_config && m.config.duo.mph);
    m.session.is_hosting = true;
    m.duo_refresh();
    m.duo_setting("d_crowd", 2, &mut fx);
    assert_eq!(m.config.duo.rules.walkers, 2);
    m.duo_action("d_sunset", &mut fx);
    assert_eq!(
        env_duo::TIME.load(std::sync::atomic::Ordering::Acquire),
        1170
    );
    m.duo_setting("d_wait", 1, &mut fx);
    assert_eq!(m.config.duo.rules.timeout(), 30000);
    m.duo_action("d_standard", &mut fx);
    assert_eq!(m.config.duo.rules.timeout(), 60000);
    m.duo_setting("d_ready", 1, &mut fx);
    assert!(ds::ready());
    ds::partner(2, true);
    assert!(ds::partner_ready());
    ds::reset_ready();
    assert!(!ds::ready() && !ds::partner_ready());
    m.ui.menu.close_menu();
    ds::sample(Some([0., 30., 0.]), Instant::now());
    m.duo_tick();
    assert_eq!(m.ui.hud.speed.unwrap().value, 67);
    ds::sample(None, Instant::now());
    m.duo_tick();
    assert!(m.ui.hud.speed.is_none());
    ds::reset_session();
    ds::sample(Some([0.; 3]), Instant::now());
    m.duo_tick();
    assert_eq!(m.ui.hud.speed.unwrap().peak, Some(0));
    ds::reset_session();
}
#[test]
fn duo_all_russian_pages_fit_and_use_real_glyphs() {
    let mut m = MpMenuController::new(
        MpConfig {
            server_password: "example".into(),
            nameplates: true,
            player_blips: true,
            pose_sync: true,
            enter_vehicle_anim: true,
            ..MpConfig::default()
        },
        AboutSnapshot,
    );
    let atlas = FontAtlas::builtin();
    m.ui.menu.open_menu();
    for id in [
        "root",
        "duo",
        "duo_speed",
        "duo_story",
        "duo_hero",
        "duo_world",
        "duo_time",
        "duo_sky",
        "duo_city",
        "duo_garage",
        "duo_routes",
        "duo_interface",
        "duo_style",
        "duo_extras",
        "duo_solo",
        "duo_cheats",
        "duo_health",
        "duo_team",
        "duo_signals",
        "duo_storage",
        "duo_service",
        "host",
    ] {
        if id != "root" {
            assert!(m.ui.menu.push_page(id));
        }
        m.duo_refresh();
        m.duo_tick();
        let p = m.ui.menu.current_page().unwrap();
        for row in &p.items {
            for ch in row.label.chars() {
                assert!(
                    atlas.glyph_in_tier(font::FontTier::Small, ch).is_some(),
                    "missing {ch}"
                );
            }
        }
        for (w, h) in [
            (800, 600),
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            let frame = build_layout(&m.ui, &atlas, w, h);
            assert!(frame.quads.len() < quad::MAX_QUADS);
            let panel = frame.menu_panel.unwrap();
            assert!(
                panel.x >= 0.
                    && panel.y >= 0.
                    && panel.right() <= w as f32
                    && panel.bottom() <= h as f32
            );
            if id == "duo_speed" {
                assert!(m.ui.hud.speed.unwrap().preview);
            }
            if w == 1920
                && let Ok(dest) = std::env::var("DUO_SCREENS")
            {
                let mut canvas = preview::Canvas::scene(w, h);
                canvas.draw(&frame.quads, &atlas, None);
                std::fs::write(format!("{dest}/{id}.png"), canvas.png()).unwrap();
            }
        }
        if id != "root" {
            m.ui.menu.pop_page();
        }
    }
}

#[test]
fn duo_home_sections_and_toggle_preserves_position() {
    for (i, (title, target)) in [
        ("Онлайн", "duo"),
        ("Обычная игра", "duo_solo"),
        ("Транспорт", "duo_garage"),
        ("Телепорт", "duo_routes"),
        ("Интерфейс", "duo_interface"),
        ("Настройки", "settings"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
        m.handle_event(InputEvent::ToggleOpen);
        let p = m.ui.menu.page_mut("root").unwrap();
        assert_eq!(p.title, "Главное меню");
        assert_eq!(p.items.len(), 7);
        assert_eq!(p.items[i].label, title);
        p.selected = i;
        m.handle_event(InputEvent::Select);
        assert_eq!(m.ui.menu.current_page_id(), target);
        m.handle_event(InputEvent::Down);
        let selected = m.ui.menu.current_page().unwrap().selected;
        m.handle_event(InputEvent::ToggleOpen);
        assert!(!m.ui.menu.open);
        m.handle_event(InputEvent::ToggleOpen);
        assert!(m.ui.menu.open);
        assert_eq!(m.ui.menu.current_page_id(), target);
        assert_eq!(m.ui.menu.current_page().unwrap().selected, selected);
        m.handle_event(InputEvent::Back);
        assert_eq!(m.ui.menu.current_page_id(), "root");
        assert_eq!(m.ui.menu.current_page().unwrap().selected, i);
    }
}
#[test]
fn duo_only_one_home_per_setting() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    let mut ids = std::collections::BTreeMap::new();
    for page in [
        "root",
        "duo",
        "duo_speed",
        "duo_story",
        "duo_hero",
        "duo_world",
        "duo_time",
        "duo_sky",
        "duo_city",
        "duo_garage",
        "duo_routes",
        "duo_interface",
        "duo_style",
        "duo_extras",
        "duo_solo",
        "duo_cheats",
        "duo_health",
        "duo_team",
        "duo_signals",
        "duo_storage",
        "duo_service",
        "host",
        "settings",
    ] {
        for row in &m.ui.menu.page_mut(page).unwrap().items {
            if row.id.starts_with("d_") && !matches!(&row.kind, MenuItemKind::Label { .. }) {
                assert_eq!(
                    ids.insert(row.id.clone(), page),
                    None,
                    "{} duplicated on {}",
                    row.id,
                    page
                );
            }
        }
    }
    assert_eq!(ids["d_marks"], "duo_signals");
    assert_eq!(ids["d_mode"], "host");
    assert_eq!(ids["d_god"], "duo_cheats");
}
#[test]
fn duo_store_modes_and_appearance_in_one_file() {
    let mut d = duo_state::Settings::default();
    d.chime = false;
    d.mode = 1;
    d.god = true;
    d.zoom = 3;
    d.showcase = false;
    d.near = 2;
    let j = serde_json::to_string(&d).unwrap();
    assert_eq!(duo_state::Settings::from_ini(&j), d);
}

#[test]
fn duo_world_subpages_receive_selected_clock_and_weather() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    m.session.connected = true;
    m.session.is_hosting = true;
    m.ui.menu.open_menu();
    assert!(m.ui.menu.push_page("duo_world"));
    for (row, target) in [
        ("d_times", "duo_time"),
        ("d_weather_go", "duo_sky"),
        ("d_population", "duo_city"),
    ] {
        let p = m.ui.menu.page_mut("duo_world").unwrap();
        p.selected = p.items.iter().position(|v| v.id == row).unwrap();
        m.handle_event(InputEvent::Select);
        assert_eq!(m.ui.menu.current_page_id(), target);
        if target == "duo_time" {
            let p = m.ui.menu.page_mut(target).unwrap();
            p.selected = p.items.iter().position(|v| v.id == "d_hour").unwrap();
            m.handle_event(InputEvent::Right);
            assert_eq!(m.duo_chosen("d_hour"), 13);
        }
        m.handle_event(InputEvent::Back);
        assert_eq!(m.ui.menu.current_page_id(), "duo_world");
    }
}

#[test]
fn duo_session_tiles_preserve_the_first_three_rows_and_selected_item() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    m.handle_event(InputEvent::ToggleOpen);
    let p = m.ui.menu.page_mut("root").unwrap();
    let before = p.items.clone();
    p.selected = 4;
    for _ in 0..2 {
        duo_connection_tiles(p, true);
        assert_eq!(&p.items[1..], &before[1..]);
        assert!(p.items[0].detail.starts_with("В игре"));
        assert_eq!(p.items.len(), 7);
        assert_eq!(p.selected_item().unwrap().label, "Интерфейс");
    }
    let atlas = FontAtlas::builtin();
    for (w, h) in [(800, 600), (1280, 720), (1920, 1080), (3840, 2160)] {
        let frame = build_layout(&m.ui, &atlas, w, h);
        let rect = frame.menu_panel.unwrap();
        assert!(rect.bottom() <= h as f32 && rect.right() <= w as f32);
        assert!(frame.quads.len() < quad::MAX_QUADS);
        if w == 1920
            && let Ok(dest) = std::env::var("DUO_SCREENS")
        {
            let mut canvas = preview::Canvas::scene(w, h);
            canvas.draw(&frame.quads, &atlas, None);
            std::fs::write(format!("{dest}/connected.png"), canvas.png()).unwrap();
        }
    }
    let p = m.ui.menu.page_mut("root").unwrap();
    duo_connection_tiles(p, false);
    assert_eq!(p.items, before);
    assert_eq!(p.selected_item().unwrap().label, "Интерфейс");
}

#[test]
fn duo_migrate_old_placement_and_keep_style() {
    let v = duo_state::Settings::from_ini(
        r#"{"lift":5,"inset":4,"speed":true,"theme":3,"limit":5,"size":2}"#,
    );
    assert_eq!(
        (v.left, v.lift, v.inset, v.stats, v.zoom),
        (false, 2, 2, true, 2)
    );
    assert_eq!((v.theme, v.limit, v.size), (3, 5, 2));
    let v = duo_state::Settings::from_ini(
        r#"{"cockpit":2,"left":true,"inset":12,"lift":8,"zoom":233,"favorite":1,"car_model":211}"#,
    );
    assert_eq!(
        (v.left, v.inset, v.lift, v.zoom, v.favorite, v.car_model),
        (true, 12, 8, 6, None, 0)
    );
    let mut m = MpMenuController::new(
        MpConfig {
            duo: v,
            ..Default::default()
        },
        AboutSnapshot,
    );
    m.ui.menu.open_menu();
    assert!(m.ui.menu.push_page("duo_speed"));
    let p = m.ui.menu.page_mut("duo_speed").unwrap();
    p.selected = p
        .items
        .iter()
        .position(|v| v.id == "d_reset_place")
        .unwrap();
    assert!(m.handle_event(InputEvent::Select).save_config);
    let s = m.ui.hud.speed.unwrap();
    assert_eq!((s.left, s.lift, s.inset, s.size), (false, 2, 2, 1));
}
#[test]
fn duo_garage_and_saved_location_are_selected_from_the_ui() {
    road::reset();
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    m.ui.menu.open_menu();
    assert!(m.ui.menu.push_page("duo_garage"));
    let click = |m: &mut MpMenuController, id: &str, ev: InputEvent| {
        let p = m.ui.menu.current_page_mut().unwrap();
        p.selected = p.items.iter().position(|v| v.id == id).unwrap();
        m.handle_event(ev)
    };
    assert!(click(&mut m, "d_model", InputEvent::Right).save_config);
    assert_eq!(m.config.duo.car_model, 1);
    assert!(click(&mut m, "d_class", InputEvent::Right).save_config);
    assert_eq!((m.config.duo.car_category, m.config.duo.car_model), (1, 0));
    assert!(click(&mut m, "d_star", InputEvent::Select).save_config);
    let key = road::key(1, 0).unwrap();
    assert_eq!(m.config.duo.favorite, Some(key));
    click(&mut m, "d_distance", InputEvent::Right);
    click(&mut m, "d_spawn", InputEvent::Select);
    assert_eq!(
        road::take(Instant::now()),
        Some(road::Action::Spawn(key, 2))
    );
    road::finish("Готово", false);
    click(&mut m, "d_model", InputEvent::Right);
    click(&mut m, "d_fav", InputEvent::Select);
    assert_eq!(
        road::take(Instant::now()),
        Some(road::Action::Spawn(key, 2))
    );
    road::finish("Готово", false);
    m.ui.menu.pop_page();
    assert!(m.ui.menu.push_page("duo_routes"));
    road::location(Some([10.25, -20., 5.]), Instant::now());
    click(&mut m, "d_slot", InputEvent::Right);
    assert!(click(&mut m, "d_save_spot", InputEvent::Select).save_config);
    click(&mut m, "d_to_spot", InputEvent::Select);
    assert_eq!(
        road::take(Instant::now()),
        Some(road::Action::Spot([1025, -2000, 500]))
    );
    let v = duo_state::Settings::from_ini(&serde_json::to_string(&m.config.duo).unwrap());
    assert_eq!(v.places[1], Some([1025, -2000, 500]));
    assert_eq!(v.favorite, Some(key));
    assert_eq!(v, m.config.duo);
    road::reset();
}
#[test]
fn duo_zoom_limits_compact_pages_and_reset() {
    let atlas = FontAtlas::builtin();
    for ch in ['←', '→', '—', '·', '…', 'ё', 'Ё'] {
        assert!(atlas.glyph_in_tier(font::FontTier::Small, ch).is_some());
    }
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    m.ui.menu.open_menu();
    for _ in 0..10 {
        m.duo_zoom(-1);
    }
    assert_eq!(m.ui.menu.zoom, 80);
    for compact in [0, 1] {
        let mut fx = MenuSideEffects::default();
        m.duo_setting("d_compact", compact, &mut fx);
        m.duo_tick();
        assert_eq!(m.ui.menu.compact, compact == 1);
        for id in [
            "root",
            "duo_speed",
            "duo_interface",
            "duo_style",
            "duo_garage",
            "duo_routes",
        ] {
            if id != "root" {
                assert!(m.ui.menu.push_page(id));
            }
            m.duo_tick();
            for z in [80, 100, 140] {
                m.duo_zoom(0);
                for _ in 0..8 {
                    if m.ui.menu.zoom != z {
                        m.duo_zoom(if z == 80 { -1 } else { 1 });
                    }
                }
                assert_eq!(m.ui.menu.zoom, z);
                for (w, h) in [
                    (800, 600),
                    (1280, 720),
                    (1366, 768),
                    (1920, 1080),
                    (2560, 1440),
                    (3440, 1440),
                    (3840, 2160),
                ] {
                    let frame = build_layout(&m.ui, &atlas, w, h);
                    let panel = frame.menu_panel.unwrap();
                    assert!(
                        panel.x >= 0.
                            && panel.y >= 0.
                            && panel.right() <= w as f32
                            && panel.bottom() <= h as f32,
                        "{id} {z} {w} {h} {panel:?}"
                    );
                    assert!(frame.quads.len() < quad::MAX_QUADS);
                    if w == 1920
                        && compact == 1
                        && z == 100
                        && id == "root"
                        && let Ok(dest) = std::env::var("DUO_SCREENS")
                    {
                        let mut scene = preview::Canvas::scene(w, h);
                        scene.draw(&frame.quads, &atlas, None);
                        std::fs::write(format!("{dest}/compact.png"), scene.png()).unwrap();
                    }
                }
            }
            if id != "root" {
                m.ui.menu.pop_page();
            }
        }
    }
    assert_eq!(m.ui.menu.zoom, 140);
    assert!(!m.duo_zoom(1));
    assert!(m.duo_zoom(0));
    assert_eq!(m.ui.menu.zoom, 100);
}

#[test]
fn duo_radar_cycles_independently_and_respects_the_switch() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    assert_eq!(m.config.duo.radar, 0);
    let mut fx = MenuSideEffects::default();
    for (n, range) in [
        (1, Some(75.)),
        (2, Some(150.)),
        (3, Some(300.)),
        (4, Some(550.)),
        (0, None),
    ] {
        m.next_radar(&mut fx);
        assert!(fx.save_config);
        assert_eq!(m.config.duo.radar, n);
        assert_eq!(road::radar_distance(duo_state::radar()), range);
        assert_eq!(m.config.duo.zoom, 2);
        let row =
            m.ui.menu
                .page("duo_interface")
                .unwrap()
                .items
                .iter()
                .find(|i| i.id == "d_radar_view")
                .unwrap();
        assert!(matches!(row.kind,MenuItemKind::Choice{selected,..} if selected==n as usize));
    }
    m.duo_setting("d_radar_key", 0, &mut fx);
    m.next_radar(&mut fx);
    assert_eq!(m.config.duo.radar, 0);
    assert!(!m.config.duo.radar_key);
}

#[test]
fn duo_network_modes_route_to_private_coop() {
    for mode in 0..=1 {
        let mut cfg = MpConfig::default();
        cfg.server_password = "test".into();
        let mut m = MpMenuController::new(cfg, AboutSnapshot);
        m.handle_event(InputEvent::ToggleOpen);
        m.handle_event(InputEvent::Select);
        m.handle_event(InputEvent::Select);
        assert_eq!(m.ui.menu.current_page_id(), "host");
        for _ in 0..mode {
            m.handle_event(InputEvent::Right);
        }
        assert_eq!(m.config.duo.mode, mode);
        let p = m.ui.menu.page_mut("host").unwrap();
        p.selected = p.items.iter().position(|v| v.id == "duo_launch").unwrap();
        let fx = m.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, Some(MenuSessionAction::StartHosting));
        assert_eq!(ds::host_rules() & 8192 != 0, mode != 0);
        assert_eq!(m.config.max_players, 2);
        m.handle_event(InputEvent::Back);
        let p = m.ui.menu.current_page().unwrap();
        assert_eq!(
            p.items
                .iter()
                .find(|i| i.id == "duo_story_page")
                .unwrap()
                .enabled,
            mode == 0
        );
    }
}
#[test]
fn duo_save_and_signal_gates() {
    let mut m = MpMenuController::new(MpConfig::default(), AboutSnapshot);
    let mut fx = MenuSideEffects::default();
    m.ui.menu.open_menu();
    assert!(m.ui.menu.push_page("duo_signals"));
    m.duo_refresh();
    for connected in [false, true] {
        m.session.connected = connected;
        m.duo_refresh();
        let p = m.ui.menu.current_page().unwrap();
        for row in ["d_ping", "d_ping_map", "d_unping"] {
            assert_eq!(
                p.items.iter().find(|v| v.id == row).unwrap().enabled,
                connected
            )
        }
    }
    m.duo_setting("d_autosave", 0, &mut fx);
    assert!(ds::take_save());
    assert!(!m.config.duo.autosave);
    m.duo_setting("d_chime", 0, &mut fx);
    assert!(!ds::take_save());
    m.duo_action("d_write", &mut fx);
    assert!(ds::take_save());
    assert!(!ds::take_save());
    m.session.connected = false;
    m.duo_setting("d_god", 1, &mut fx);
    assert_eq!(ds::options() & 1, 1);
    m.duo_action("d_clean", &mut fx);
    assert_eq!(ds::options() & 31, 0);
}
