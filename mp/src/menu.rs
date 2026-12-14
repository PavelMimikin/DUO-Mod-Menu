// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure-Rust MP menu, live HUD, Host/Join/Leave pages, settings, and About page wiring on top of
//! `vicelink-mp-ui`.
//!
//! Zero Win32 or D3D12 dependencies so every interaction (F11 open/close, Host/Join/Leave,
//! Public+Tunnel privacy confirm dialog, Connected HUD, Preview HUD, Profiler toggle, About fields)
//! can be verified deterministically in unit tests.

use vicelink_mp_proto::MP_VERSION;

/// Release tag shown after the version in the HUD corner and About (change it with every release;
/// `tools/make_release.py` checks it against the release name).
pub const MP_PRERELEASE: &str = "";
use vicelink_mp_ui::{
    ConfirmDialog, Hud, InputEvent, InputState, Menu, MenuAnchor, MenuItem, MenuItemKind,
    MenuPage, PillState, PressTimer, StatusPill, ServerEntry as UiServerEntry, TextInputField, UiAction, UiState,
    handle_ui_input,
};

use crate::config::{
    MpConfig, PadCombo, sanitize_player_name, sanitize_server_address, set_live_empty_world,
    vk_display_name,
};
use crate::host::HostStatusSnapshot;
use crate::master::{MAX_DISPLAY_CHARS, ServerEntry as MasterServerEntry, sanitize_display_text};
use crate::session::{RosterPlayer, SessionSnapshot, SessionState, parse_join_target};

/// Maximum number of server rows displayed in the Server Browser.
pub const MAX_BROWSER_ROWS: usize = 30;

/// One sanitized, formatted row displayed on the Server Browser page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserRow {
    pub name: String,
    pub host_name: String,
    pub players: u16,
    pub max_players: u16,
    pub mp_version: String,
    pub address: String,
    pub uses_tunnel: bool,
    pub region: String,
    pub is_full: bool,
    pub version_mismatch: bool,
    pub label: String,
}

/// Sanitizes untrusted server metadata from the master and formats one Server Browser row.
pub fn format_browser_row(entry: &MasterServerEntry) -> BrowserRow {
    let mut name = sanitize_display_text(&entry.name, MAX_DISPLAY_CHARS);
    if name.is_empty() {
        name = "Без названия".to_owned();
    }
    let host_name = sanitize_display_text(&entry.host_name, MAX_DISPLAY_CHARS);
    let mp_version = sanitize_display_text(&entry.mp_version, MAX_DISPLAY_CHARS);
    let region = entry
        .region
        .as_deref()
        .map(|r| sanitize_display_text(r, 16))
        .unwrap_or_default();
    let is_full = entry.max_players == 0 || entry.players >= entry.max_players;
    let version_mismatch = !mp_version.is_empty() && mp_version != MP_VERSION;

    let mut label = if host_name.is_empty() {
        format!("{name}   {}/{}", entry.players, entry.max_players)
    } else {
        format!("{name}   {}/{}   {host_name}", entry.players, entry.max_players)
    };
    if entry.coop {
        label.push_str("   Вдвоём");
    }
    if is_full {
        label.push_str(" (нет мест)");
    }
    if version_mismatch {
        let ver = mp_version.trim_start_matches(['v', 'V']);
        label.push_str(&format!(" (v{ver})"));
    }

    BrowserRow {
        name,
        host_name,
        players: entry.players,
        max_players: entry.max_players,
        mp_version,
        address: entry.address.clone(),
        uses_tunnel: entry.uses_tunnel,
        region,
        is_full,
        version_mismatch,
        label,
    }
}

/// Confirm dialog ID shown when turning `Public` on while `Cloudflare Tunnel` is off.
pub const CONFIRM_PUBLIC_NO_TUNNEL_ID: &str = "confirm_public_no_tunnel";

/// Exact privacy warning text required when turning Public on without Cloudflare Tunnel.
pub const PUBLIC_NO_TUNNEL_MESSAGE: &str =
    "Ваш IP-адрес будет виден всем в списке серверов. Чтобы скрыть его, включите туннель Cloudflare.";

/// Disconnect reason sent to a player kicked by the host and shown on their Join page / HUD notice.
pub const KICKED_BY_HOST_REASON: &str = "Ведущий исключил вас из игры.";



/// Live diagnostics shown on the About page.
#[derive(Clone, Debug, PartialEq)]
pub struct AboutSnapshot {
    pub load_path: String,
    pub our_menu_detected: bool,
    pub hookhub_owner: String,
    pub player_pos: Option<[f32; 3]>,
}

impl Default for AboutSnapshot {
    fn default() -> Self {
        Self {
            load_path: String::new(),
            our_menu_detected: false,
            hookhub_owner: "Ожидание".into(),
            player_pos: None,
        }
    }
}

/// High-level session action requested by the user through the MP menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuSessionAction {
    StartHosting,
    StopHosting,
    CopyHostLink(String),
    Join(String),
    Leave,
    KickPlayer {
        player_id: u16,
        player_name: String,
    },
    /// Send a chat message (already sanitized) to everyone in the session.
    SendChat(String),
}

/// Side effects requested by [`MpMenuController`] after processing input events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuSideEffects {
    /// Persist updated [`MpConfig`] to `mp.ini`.
    pub save_config: bool,
    /// Profiler toggle changed to `Some(enabled)`.
    pub profiler_changed: Option<bool>,
    /// Empty World toggle changed to `Some(enabled)`.
    pub empty_world_changed: Option<bool>,
    /// Menu closed on this step (caller should arm brief Esc/Backspace release latch).
    pub menu_closed: bool,
    /// Active text input finished/cancelled on this step (arm brief Enter/Esc release latch).
    pub text_edit_ended: bool,
    /// Session or hosting action requested by the user.
    pub session_action: Option<MenuSessionAction>,
    /// Menu key, chat key or controller combo changed (apply them to the input hooks).
    pub keybinds_changed: bool,
    /// Server Browser opened or Refresh pressed: fetch `/v1/servers` on a background thread.
    pub refresh_browser: bool,
    /// Account page: sign in, cancel or sign out (0.5.0).
    pub account_action: Option<AccountAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountAction {
    SignIn,
    Cancel,
    SignOut,
}

/// Which key the Settings page is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindTarget {
    MenuKey,
    ChatKey,
    /// 1v1: open the aimed player's page, accept / decline an invite (0.7.0).
    InteractKey,
    DuelAcceptKey,
    DuelDeclineKey,
    VoiceKey,
    ScoreboardKey,
    Nav(usize),
    Shortcut(usize),
}

impl BindTarget {
    const ALL: [BindTarget; 21] = [Self::MenuKey, Self::ChatKey, Self::InteractKey, Self::DuelAcceptKey, Self::DuelDeclineKey,
        Self::Nav(0), Self::Nav(1), Self::Nav(2), Self::Nav(3), Self::Nav(4), Self::Nav(5), Self::VoiceKey, Self::ScoreboardKey,
        Self::Shortcut(0), Self::Shortcut(1), Self::Shortcut(2), Self::Shortcut(3), Self::Shortcut(4), Self::Shortcut(5), Self::Shortcut(6), Self::Shortcut(7)];
    fn accepts(self, vk:u32) -> bool {
        if matches!(self,Self::Nav(_)) {
            crate::input::is_nav_bindable_vk(vk)
        } else if matches!(self,Self::Shortcut(_)) {
            vk<=0x1FE && crate::input::is_bindable_vk(vk&0xff)
        } else { crate::input::is_bindable_vk(vk) }
    }
    fn label(self) -> &'static str {
        match self {
            Self::VoiceKey=>"Микрофон", Self::ScoreboardKey=>"Таблица игроков",
            Self::Nav(i)=>["Вверх","Вниз","Влево / уменьшить","Вправо / увеличить","Выбрать / подтвердить","Назад"][i],
            Self::Shortcut(i)=>["Увеличить меню","Уменьшить меню","Сбросить размер","Телепорт к точке карты","Приближение мини-карты","Метка по прицелу","Следующая вкладка","Предыдущая вкладка"][i],
            _=>""
        }
    }
    fn is_extra(self) -> bool { matches!(self,Self::VoiceKey|Self::ScoreboardKey|Self::Nav(_)|Self::Shortcut(_)) }

    /// Its row on the Settings page.
    fn row(self) -> &'static str {
        match self {
            Self::MenuKey => "settings_menu_key",
            Self::ChatKey => "settings_chat_key",
            Self::InteractKey => "settings_interact_key",
            Self::DuelAcceptKey => "settings_duel_accept_key",
            Self::DuelDeclineKey => "settings_duel_decline_key",
            Self::VoiceKey => "bind_voice",
            Self::ScoreboardKey => "bind_scoreboard",
            Self::Nav(i) => ["bind_up","bind_down","bind_left","bind_right","bind_select","bind_back"][i],
            Self::Shortcut(i) => ["bind_zoom_in","bind_zoom_out","bind_zoom_reset","bind_teleport","bind_radar","bind_ping","bind_tab_next","bind_tab_prev"][i],
        }
    }

    fn slot(self, c: &mut MpConfig) -> &mut u32 {
        match self {
            Self::MenuKey => &mut c.menu_key,
            Self::ChatKey => &mut c.chat_key,
            Self::InteractKey => &mut c.interact_key,
            Self::DuelAcceptKey => &mut c.duel_accept_key,
            Self::DuelDeclineKey => &mut c.duel_decline_key,
            Self::VoiceKey => &mut c.voice_key,
            Self::ScoreboardKey => &mut c.scoreboard_key,
            Self::Nav(i) => &mut c.duo.nav_keys[i],
            Self::Shortcut(i) => &mut c.duo.shortcuts[i],
        }
    }
}

/// Controller combos offered in Settings, in display order.
pub const PAD_COMBO_CHOICES: [(PadCombo, &str); 5] = [
    (PadCombo::RbDpadRight, "RB + вправо"),
    (PadCombo::LbDpadRight, "LB + вправо"),
    (PadCombo::RbDpadLeft, "RB + влево"),
    (PadCombo::LbDpadLeft, "LB + влево"),
    (PadCombo::None, "Выкл"),
];

const CONFIRM_DELETE_PROFILE_ID: &str = "confirm_delete_profile";
/// Picker "Try" at most this often (each Try makes a new body).
const TRY_EVERY: std::time::Duration = std::time::Duration::from_millis(2500);

const PRESS_A_KEY: &str = "Нажмите клавишу (Esc для отмены)";

/// Pure-Rust controller owning `UiState`, `PressTimer`, `MpConfig`, and MP menu/HUD rules.
pub struct MpMenuController {
    pub ui: UiState,
    pub timer: PressTimer,
    pub config: MpConfig,
    pub preview_hud: bool,
    about: AboutSnapshot,
    session: SessionSnapshot,
    host: HostStatusSnapshot,
    hud_notice: Option<String>,
    /// [`crate::sync::combat::board_revision`] last shown on the Scoreboard page.
    board_rev: u32,
    host_copy_feedback: Option<String>,
    selected_player_id: Option<u16>,
    /// Chat box opened with the chat key: close the menu again once the message is sent or
    /// cancelled.
    quick_chat: bool,
    quick_return: Vec<String>,
    /// "Переместить меню" mode (0.9.0): arrows move the menu live; holds the offsets to restore on Esc.
    moving: Option<(i8, i8)>,
    /// Waiting for a key press to rebind the menu or chat key.
    binding: Option<BindTarget>,
    feature_binding:Option<String>,
    deck_filter:usize,
    /// Sanitized public servers currently shown on the Server Browser page (capped at 30).
    browser_rows: Vec<BrowserRow>,
    /// True while a background `/v1/servers` fetch is in flight.
    browser_loading: bool,
    /// Last server-list fetch error, if any.
    browser_error: Option<String>,
    /// Character picker: category shown, character being tried, last Try (rate limit).
    pick_category: usize,
    pick_trying: Option<crate::profile::Character>,
    last_try: Option<std::time::Instant>,
    /// What the Profile / picker pages last showed (redrawn when this changes).
    char_view: (crate::sync::character::CharacterStatus, (usize, usize)),
    /// The scoreboard key is held (0.5.0).
    scoreboard_held: bool,
    /// When this session connected (status pill clock, 0.14.0).
    connected_since: Option<std::time::Instant>,
    /// Clock second last drawn, so the HUD redraws once a second.
    clock_shown: Option<u32>,
    /// Server-update countdown banner (0.15.0), on the [`crate::input::monotonic_ms`] clock.
    server_notice: Option<vicelink_mp_ui::ServerNotice>,
    /// Last automatic rejoin attempt after an update restart (`monotonic_ms`).
    rejoin_tried_ms: Option<u64>,
    duo_refresh_ms:u64,
    duo_preview_requested: bool,
    pub(crate) duo_keys:[bool;8],
}

impl MpMenuController {
    pub fn new(config: MpConfig, about: AboutSnapshot) -> Self {
        config.apply_live_toggles();
        let host = HostStatusSnapshot::idle(config.use_tunnel);
        let mut ui = UiState::new();
        ui.menu = build_mp_menu(&config, false, &about, &host);
        ui.set_hud_visible(true);
        let mut ctrl = Self {
            ui,
            timer: PressTimer::new(),
            config,
            preview_hud: false,
            about,
            session: SessionSnapshot::default(),
            host,
            hud_notice: None,
            board_rev: 0,
            host_copy_feedback: None,
            selected_player_id: None,
            quick_chat: false,
            quick_return: Vec::new(),
            moving: None,
            binding: None,
            feature_binding:None,
            deck_filter:0,
            browser_rows: Vec::new(),
            browser_loading: false,
            browser_error: None,
            pick_category: 0,
            pick_trying: None,
            last_try: None,
            char_view: Default::default(),
            scoreboard_held: false,
            connected_since: None,
            clock_shown: None,
            server_notice: None,
            rejoin_tried_ms: None,
            duo_refresh_ms:0,
            duo_preview_requested: false,
            duo_keys:[false;8],
        };
        ctrl.sync_key_rows();
        ctrl.deck_sync();
        ctrl.sync_character_pages();
        ctrl.sync_account_page();
        ctrl.refresh_hud();
        ctrl
    }

    /// Returns the formatted version badge (`"DUO 2.5 RU · Vice Link 0.17.1"`).
    pub fn version_badge() -> String {
        format!("DUO 2.5 RU · Vice Link {MP_VERSION}{MP_PRERELEASE}")
    }

    /// Returns the formatted Gate 1 Preview HUD top-left string:
    /// `— ms · 1/8 · Host: <player name>`.
    pub fn format_preview_top_left(player_name: &str) -> String {
        format!("\u{2014} мс \u{00B7} 1/8 \u{00B7} Ведущий {player_name}")
    }

    /// Formats the live connected HUD top-left string:
    /// `46 ms · 3/8 · Host: Tide` (with optional ` · <notice>` suffix while a presence notice is active).
    pub fn format_connected_top_left(
        rtt_ms: Option<u32>,
        players: usize,
        max_players: u8,
        host_name: &str,
        notice: Option<&str>,
    ) -> String {
        let players_u16 = players.min(usize::from(u16::MAX)) as u16;
        let max_u16 = u16::from(max_players.max(1));
        let mut line = match rtt_ms {
            Some(rtt) => Hud::format_status(rtt, players_u16, max_u16, host_name),
            None => format!("\u{2014} мс \u{00B7} {players_u16}/{max_u16} \u{00B7} Ведущий {host_name}"),
        };
        if let Some(n) = notice
            && !n.is_empty()
        {
            line.push_str(" \u{00B7} ");
            line.push_str(n);
        }
        line
    }

    /// Formats a local player position for the About page (`"pos x, y, z"`).
    pub fn format_player_pos(pos: Option<[f32; 3]>) -> String {
        match pos {
            Some([x, y, z]) => format!("Координаты {x:.1}, {y:.1}, {z:.1}"),
            None => "Координаты \u{2014} ожидание".into(),
        }
    }

    /// Updates live session state, host server status, and optional HUD presence notice.
    pub fn sync_session(
        &mut self,
        session: &SessionSnapshot,
        host: &HostStatusSnapshot,
        hud_notice: Option<&str>,
    ) {
        let session_changed = self.session != *session;
        let host_changed = self.host != *host;
        let notice_changed = self.hud_notice.as_deref() != hud_notice;
        let board_rev = crate::sync::combat::board_revision();
        let board_changed = board_rev != self.board_rev;
        self.board_rev = board_rev;

        let view = (crate::sync::character::status(), crate::characters::check_progress());
        if view != self.char_view {
            self.char_view = view;
            self.sync_character_pages();
        }

        if !session_changed && !host_changed && !notice_changed && !board_changed {
            return;
        }

        let prev_connected = self.session.is_connected();
        let prev_state = self.session.state.clone();
        let players_changed = prev_connected != session.is_connected()
            || self.session.is_hosting != session.is_hosting
            || self.session.local_player_id != session.local_player_id
            || self.session.host_name != session.host_name
            || self.session.rtt_ms != session.rtt_ms
            || self.session.roster != session.roster
            || notice_changed // kill notices change the K/D shown on the Players page
            || board_changed;
        self.session = session.clone();
        if host_changed {
            self.host_copy_feedback = None;
            self.host = host.clone();
        }
        self.hud_notice = hud_notice.map(str::to_owned);

        let now_connected = self.session.is_connected();
        if prev_connected != now_connected {
            self.sync_root_session_items(now_connected);
            if now_connected {
                self.force_picker_if_needed();
            }
        }
        if players_changed {
            self.sync_players_page();
        }

        if host_changed {
            self.sync_host_page();
        }

        if prev_state != self.session.state {
            let status_text = match &self.session.state {
                SessionState::Idle => "Готово".to_owned(),
                SessionState::Connecting { target } => format!("Подключение к {target}..."),
                SessionState::Connected => {
                    let srv = if self.session.server_name.is_empty() {
                        "server"
                    } else {
                        self.session.server_name.as_str()
                    };
                    format!("Подключено к {srv}")
                }
                SessionState::Disconnected { reason } => reason.clone(),
            };
            self.set_label_value("join", "join_status", &status_text);
        }

        self.refresh_hud();
    }

    /// Shows temporary feedback on the Host page after pressing "Скопировать ссылку".
    pub fn set_host_copy_feedback(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        self.host_copy_feedback = Some(text.clone());
        self.set_label_value("host", "host_note", &text);
    }

    /// Shows a plain-text error on the Join page status line.
    pub fn set_join_status(&mut self, msg: &str) {
        self.set_label_value("join", "join_status", msg);
    }

    /// Delivers the result of a background `/v1/servers` fetch to the Server Browser page.
    pub fn apply_browser_result(&mut self, result: Result<Vec<MasterServerEntry>, String>) {
        self.browser_loading = false;
        match result {
            Ok(entries) => {
                self.browser_error = None;
                self.browser_rows = entries
                    .into_iter()
                    .take(MAX_BROWSER_ROWS)
                    .map(|e| format_browser_row(&e))
                    .collect();
                // Friends' servers first, marked with "*" (matched by host name: listings carry no ids).
                for row in &mut self.browser_rows {
                    if crate::friends::is_friend_name(&row.host_name) {
                        row.label.insert_str(0, "* ");
                    }
                }
                self.browser_rows.sort_by_key(|r| !crate::friends::is_friend_name(&r.host_name));
            }
            Err(reason) => {
                self.browser_rows.clear();
                self.browser_error = Some(sanitize_display_text(&reason, 96));
            }
        }
        self.sync_browser_page();
    }

    /// Current formatted rows on the Server Browser page (up to [`MAX_BROWSER_ROWS`]).
    pub fn browser_rows(&self) -> &[BrowserRow] {
        &self.browser_rows
    }

    /// Steps held digital input (`PressTimer`) and applies all resulting actions.
    pub fn step_held(&mut self, input: InputState, now_ms: u64) -> MenuSideEffects {
        let was_open = self.ui.menu.is_open();
        let was_typing = self.ui.is_typing_text();
        let actions = self.timer.step_ui(input, now_ms, &mut self.ui);
        let mut fx = MenuSideEffects::default();
        for act in actions {
            self.apply_action(act, &mut fx);
        }
        self.finish_quick_chat_if_done(was_typing);
        if !self.ui.menu.is_open() || self.ui.menu.current_page_id() != "duo_garage"
            || !self.ui.menu.current_page().and_then(|p| p.selected_item())
                .is_some_and(|i| i.id == "d_preview_once") {
            self.duo_preview_requested = false;
            crate::road::show(None);
        }
        if was_open && !self.ui.menu.is_open() {
            fx.menu_closed = true;
        }
        if was_typing && !self.ui.is_typing_text() {
            fx.text_edit_ended = true;
        }
        self.refresh_hud();
        fx
    }

    /// Applies a single discrete [`InputEvent`] (typing, Ctrl+V paste, cursor keys, tests).
    pub fn handle_event(&mut self, event: InputEvent) -> MenuSideEffects {
        if self.moving.is_some() && self.ui.menu.is_open() {
            return self.move_menu_event(event);
        }
        if let Some((ox, oy)) = self.moving.take() {
            // Menu was closed mid-move: undo it.
            self.config.ui_offset_x = ox;
            self.config.ui_offset_y = oy;
            self.ui.set_menu_placement(self.config.menu_placement());
            self.set_item_label("duo_interface", "settings_ui_move", "Переместить меню");
        }
        let was_open = self.ui.menu.is_open();
        let was_typing = self.ui.is_typing_text();
        let is_paste = matches!(event, InputEvent::Paste(_));
        let action = handle_ui_input(&mut self.ui, event);
        let mut fx = MenuSideEffects::default();

        if let Some(act) = action {
            self.apply_action(act, &mut fx);
        }
        self.finish_quick_chat_if_done(was_typing);

        // If the user pasted directly into the highlighted Join address field while not in edit
        // mode, persist `last_server` right away so Ctrl+V alone already updates `mp.ini`.
        if is_paste
            && !was_typing
            && self.ui.menu.is_open()
            && self.ui.menu.current_page_id() == "join"
            && let Some(val) = self.read_text_field("join", "join_address")
        {
            let clean = sanitize_server_address(&val);
            if self.config.last_server != clean {
                self.config.last_server = clean;
                fx.save_config = true;
                self.set_label_value("join", "join_status", "Для входа выберите «Подключиться»");
            }
        }

        if was_open && !self.ui.menu.is_open() {
            fx.menu_closed = true;
        }
        if was_typing && !self.ui.is_typing_text() {
            fx.text_edit_ended = true;
        }
        self.refresh_hud();
        fx
    }

    /// Search only static menu names and labels, never account data, chat or player names.
    /// Results navigate to the original page; there are no copies of its controls.
    fn update_duo_search(&mut self, value: &str) {
        let value = value.trim();
        let query = value.to_lowercase();
        let mut rows = vec![MenuItem::text_input("duo_search_query", "Поиск",
            TextInputField::new("Введите название функции", 64).with_value(value))];
        let destinations = ["duo", "host", "join", "duo_team", "duo_signals",
            "duo_hero", "duo_story", "duo_world", "duo_time", "duo_sky", "duo_city",
            "host_settings", "duel_settings", "duo_extras", "duo_solo", "duo_cheats", "duo_health",
            "duo_garage", "duo_service", "duo_routes", "duo_interface", "duo_speed", "duo_style",
            "settings", "duo_controls", "duo_storage", "about"];
        if !query.is_empty() {
            for id in destinations {
                if let Some(page) = self.ui.menu.page(id) {
                    let found = page.items.iter().find(|item| item.label.to_lowercase().contains(&query)||item.detail.to_lowercase().contains(&query)||self.config.feature_binds.get(&item.id).is_some_and(|&v|deck_chord_name(v).to_lowercase().contains(&query)));
                    if page.title.to_lowercase().contains(&query) || found.is_some() {
                        let detail = found.map_or("Открыть раздел", |i| i.label.as_str());
                        rows.push(MenuItem::submenu(format!("search_{id}"), &page.title, id)
                            .with_detail(detail));
                    }
                }
            }
        }
        if rows.len() == 1 {
            rows.push(MenuItem::label("search_hint", if query.is_empty() {
                "Например: карта, броня, транспорт, метки" } else { "Ничего не найдено" }, ""));
        }
        if let Some(page) = self.ui.menu.page_mut("duo_search") {
            page.items = rows;
            page.selected = 0;
            page.scroll_offset = 0;
            if page.items.get(1).is_some_and(MenuItem::is_selectable) { page.selected = 1; }
            page.sync_scroll();
        }
        self.ui.mark_dirty();
    }

    /// True while Settings waits for a key press to rebind a key.
    pub fn is_binding(&self) -> bool { self.binding.is_some() || self.feature_binding.is_some() }
    pub fn binding_accepts_nav(&self) -> bool { matches!(self.binding,Some(BindTarget::Nav(_))) }
    pub fn binding_accepts_ctrl(&self) -> bool { matches!(self.binding,Some(BindTarget::Shortcut(_))) }
    pub(crate) fn cycle_duo_tab(&mut self, step:isize) {
        let pages = ["duo","duo_solo","duo_garage","duo_routes","duo_interface","settings","duo_search"];
        let current = self.ui.menu.page_stack.get(1).map(String::as_str);
        let index = pages.iter().position(|p| Some(*p)==current);
        let next = match index { Some(i)=>(i as isize+step).rem_euclid(pages.len() as isize) as usize, None=>if step>0 {0}else{pages.len()-1} };
        self.ui.with_menu_mut(|m| { m.page_stack.truncate(1); m.push_page(pages[next]); });
    }

    /// Show the outcome of an explicit write.
    pub(crate) fn saved_feedback(&mut self,ok:bool){
        let s=if ok{"Настройки сохранены"}else{"Не удалось записать DUO.ini"};
        self.set_label_value("duo_storage","d_save_status",s);
        crate::toasts::push(if ok{crate::toasts::ToastKind::Info}else{crate::toasts::ToastKind::Warn},s,std::time::Instant::now());
    }
    /// True while connected to a session.
    pub fn session_connected(&self) -> bool {
        self.session.is_connected()
    }

    /// Ends a rebind: `Some(vk)` sets the key (swapping with the other key if it already has
    /// it), `None` cancels.
    pub fn finish_binding(&mut self, vk: Option<u32>) -> MenuSideEffects {
        if self.feature_binding.is_some(){return self.finish_feature_binding(vk);}
        let mut fx = MenuSideEffects::default();
        let Some(target) = self.binding.take() else {
            return fx;
        };
        if let Some(vk) = vk {
            let old = *target.slot(&mut self.config);
            let conflicts: Vec<_> = BindTarget::ALL.into_iter()
                .filter(|t| *t != target && *t.slot(&mut self.config) == vk).collect();
            // The swap must be valid in both contexts (Ctrl shortcuts cannot become nav keys).
            if target.accepts(vk) && !matches!(vk&0xff,0x75|0x76) && !self.config.feature_binds.values().any(|k|*k&0xff==vk&0xff) && conflicts.iter().all(|t| t.accepts(old)) && conflicts.len()<=1 {
                for t in conflicts { *t.slot(&mut self.config) = old; }
                *target.slot(&mut self.config) = vk;
                fx.save_config = true;
                fx.keybinds_changed = true;
                crate::toasts::push(crate::toasts::ToastKind::Info,"Клавиша сохранена",std::time::Instant::now());
            } else {
                crate::toasts::push(crate::toasts::ToastKind::Warn,"Конфликт клавиш: выберите другую",std::time::Instant::now());
            }
        }
        self.sync_key_rows();
        self.refresh_hud();
        fx
    }

    fn sync_key_rows(&mut self) {
        for t in BindTarget::ALL {
            let name = vk_display_name(*t.slot(&mut self.config));
            self.set_choice_text("settings", t.row(), &name);
        }
        let labels=self.config.duo.nav_keys.map(vk_display_name);
        self.ui.with_menu_mut(|m| m.nav_labels=labels);
        self.set_item_label("duo_extras","settings_voice",&format!("Голосовой чат ({})",vk_display_name(self.config.voice_key)));
    }

    fn set_choice_text(&mut self, page_id: &str, item_id: &str, text: &str) {
        let page_id=if item_id.starts_with("bind_"){"duo_controls"}else if matches!(item_id,"settings_duel_accept_key"|"settings_duel_decline_key"|"settings_chat_key"|"settings_interact_key"){"duo_extras"}else{page_id};
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut(page_id)
                && let Some(item) = page.items.iter_mut().find(|i| i.id == item_id)
                && let MenuItemKind::Choice { options, selected } = &mut item.kind
            {
                *options = vec![text.to_owned()];
                *selected = 0;
            }
        });
    }

    /// Opens the menu straight onto the Chat box, ready to type (the chat key). Only while
    /// connected and when the menu is closed; returns whether it opened.
    /// The aimed-at player's page (0.7.0, interact key): Players > that player, menu opened.
    pub fn open_player_page(&mut self, player_id: u16) -> bool {
        if self.ui.menu.is_open() || !self.can_open_player(player_id) {
            return false;
        }
        self.selected_player_id = Some(player_id);
        self.sync_player_action_page();
        self.ui.with_menu_mut(|m| {
            if m.page("players").is_none() || m.page("player_action").is_none() {
                return false;
            }
            m.page_stack = vec!["root".into(),"duo".into(),"duo_team".into()];
            let ok = m.push_page("players") && m.push_page("player_action");
            if ok {
                m.open_menu();
            } else {
                m.page_stack = vec!["root".to_owned()];
            }
            ok
        })
    }

    pub fn open_chat(&mut self) -> bool {
        if !self.session.is_connected() || self.ui.menu.is_open() {
            return false;
        }
        self.quick_return=self.ui.menu.page_stack.clone();
        let opened = self.ui.with_menu_mut(|m| {
            if m.page("chat").is_none() {
                return false;
            }
            m.page_stack = vec!["root".into(),"duo".into(),"duo_team".into()];
            if !m.push_page("chat") {
                return false;
            }
            m.open_menu();
            if let Some(page) = m.page_mut("chat")
                && let Some(idx) = page.items.iter().position(|i| i.id == "chat_input")
            {
                page.selected = idx;
                if let MenuItemKind::TextInput(field) = &mut page.items[idx].kind {
                    field.clear();
                    field.begin_edit();
                }
            }
            true
        });
        self.quick_chat = opened;
        self.refresh_hud();
        opened
    }

    /// One key in "Переместить меню" mode: arrows nudge 1 % per press (held keys repeat), Enter keeps the
    /// spot, Esc puts it back.
    fn move_menu_event(&mut self, event: InputEvent) -> MenuSideEffects {
        let mut fx = MenuSideEffects::default();
        let (dx, dy) = match event {
            InputEvent::Left => (-1, 0),
            InputEvent::Right => (1, 0),
            InputEvent::Up => (0, -1),
            InputEvent::Down => (0, 1),
            InputEvent::Select | InputEvent::Back | InputEvent::ToggleOpen => {
                let (ox, oy) = self.moving.take().unwrap_or_default();
                if matches!(event, InputEvent::Select) {
                    fx.save_config = true; // the saved mp.ini line is the record of where it went
                } else {
                    self.config.ui_offset_x = ox;
                    self.config.ui_offset_y = oy;
                    self.ui.set_menu_placement(self.config.menu_placement());
                }
                self.set_item_label("duo_interface", "settings_ui_move", "Переместить меню");
                return fx;
            }
            _ => return fx,
        };
        let clamp = |v: i8, d: i8| v.saturating_add(d).clamp(vicelink_mp_ui::MIN_OFFSET_PCT, vicelink_mp_ui::MAX_OFFSET_PCT);
        self.config.ui_offset_x = clamp(self.config.ui_offset_x, dx);
        self.config.ui_offset_y = clamp(self.config.ui_offset_y, dy);
        self.ui.set_menu_placement(self.config.menu_placement());
        fx
    }

    /// Restore the page from before the quick-chat shortcut.
    fn finish_quick_chat_if_done(&mut self, was_typing: bool) {
        if !self.quick_chat {
            return;
        }
        let still_in_chat = self.ui.menu.is_open()
            && self.ui.menu.current_page_id() == "chat"
            && (self.ui.is_typing_text() || !was_typing);
        if still_in_chat {
            return;
        }
        self.quick_chat = false;
        self.ui.with_menu_mut(|m| {
            m.close_menu();
            m.page_stack=std::mem::take(&mut self.quick_return);
            if m.page_stack.is_empty(){m.page_stack.push("root".into());}
        });
    }

    /// Updates the About page fields only when values change (avoids unnecessary UI rebuilds).
    pub fn update_about(&mut self, snapshot: AboutSnapshot) {
        if self.about == snapshot {
            return;
        }
        self.about = snapshot;
        if self.ui.menu.is_open() {
            self.sync_about_labels();
        }
    }

    /// Recomputes corner HUD text:
    /// - While connected: always shows top-left `<rtt> ms · <n>/<max> · Host: <host>` (plus any
    ///   short presence notice) and bottom-right `MP 1.0.1`.
    /// - While disconnected: preserves Gate 1 rules (Preview HUD toggle, bottom-right version
    ///   while menu is open and `show_hud` is on, 0 quads when closed and Preview HUD is off).
    /// Shows the scoreboard while `held` (the key is down, the menu closed, connected).
    pub fn set_scoreboard_held(&mut self, held: bool) {
        if self.scoreboard_held != held {
            self.scoreboard_held = held;
            self.refresh_hud();
        }
    }

    /// Rows for the held scoreboard: everyone in the roster, most kills first.
    fn build_scoreboard(&self) -> vicelink_mp_ui::Scoreboard {
        let board = crate::sync::combat::board();
        let mut rows: Vec<vicelink_mp_ui::ScoreRow> = self
            .session
            .roster
            .iter()
            .map(|p| {
                let sc = board.get(&p.id).copied().unwrap_or_default();
                let is_local = p.id == self.session.local_player_id;
                vicelink_mp_ui::ScoreRow {
                    name: p.name.clone(),
                    kills: sc.kills,
                    deaths: sc.deaths,
                    ping_ms: if is_local { self.session.rtt_ms } else { (p.ping_ms > 0).then_some(u32::from(p.ping_ms)) },
                    is_local,
                    is_host: !self.session.host_name.is_empty() && p.name == self.session.host_name,
                }
            })
            .collect();
        rows.sort_by(|a, b| b.kills.cmp(&a.kills).then(a.deaths.cmp(&b.deaths)).then(a.name.cmp(&b.name)));
        let server = if self.session.server_name.is_empty() { "Игроки".to_owned() } else { self.session.server_name.clone() };
        vicelink_mp_ui::Scoreboard {
            title: format!("{server}   {}/{}", self.session.roster.len(), self.session.max_players),
            rows,
        }
    }

    /// Who talks right now (you first), for the mid-right voice list (0.9.0).
    fn voice_rows(&self, now: std::time::Instant) -> Vec<vicelink_mp_ui::VoiceRow> {
        use vicelink_mp_ui::VoiceRow;
        let mut v = Vec::new();
        if crate::voice::talking() {
            v.push(VoiceRow { name: self.session.local_player_name.clone(), me: true });
        }
        for id in crate::voice::speaking(now) {
            if let Some(p) = self.session.roster.iter().find(|p| p.id == id) {
                v.push(VoiceRow { name: p.name.clone(), me: false });
            }
        }
        v
    }

    /// Seconds in the current session (the status pill's clock).
    fn session_secs(&self) -> Option<u32> {
        self.connected_since.map(|t| t.elapsed().as_secs().min(u64::from(u32::MAX)) as u32)
    }

    /// Redraws the HUD when the status pill's clock moves to the next second, or when the
    /// server-update banner changes (bar, seconds, phase).
    pub fn hud_clock_tick(&mut self) {
        self.duo_tick();
        if let Some((secs, reason)) = crate::toasts::take_update_notice() {
            if secs == 0 {
                self.clear_server_notice();
            } else {
                self.show_server_notice("Обновление сервера", &reason, secs);
            }
        }
        // Back on the server after the restart: the banner's job is done.
        let now = crate::input::monotonic_ms();
        if self.session.is_connected()
            && self.server_notice.as_ref().is_some_and(|n| n.phase(now) != Some(vicelink_mp_ui::NoticePhase::Countdown))
        {
            self.rejoin_tried_ms = None;
            self.clear_server_notice();
        }
        if self.session.is_connected() && self.session_secs() != self.clock_shown {
            self.refresh_hud();
        } else if let Some(n) = &self.server_notice {
            let view = n.view(crate::input::monotonic_ms());
            if view.is_none() {
                self.server_notice = None;
            }
            if view != self.ui.hud.notice {
                self.refresh_hud();
            }
        }
    }

    /// Shows the server-update banner: `title`, `reason`, and a countdown of `secs` seconds,
    /// then "Restarting…", "Reconnecting…", and it goes away by itself. The server event that
    /// calls this is wired separately.
    pub fn show_server_notice(&mut self, title: &str, reason: &str, secs: u32) {
        let now = crate::input::monotonic_ms();
        let ends = now + u64::from(secs) * 1000;
        // Each server mark re-syncs the count; within 1.5 s keep the running banner (its bar).
        if let Some(n) = &self.server_notice
            && n.phase(now) == Some(vicelink_mp_ui::NoticePhase::Countdown)
            && n.reason == reason
            && n.ends_at_ms.abs_diff(ends) < 1500
        {
            return;
        }
        self.server_notice = Some(vicelink_mp_ui::ServerNotice::starting(title, reason, now, secs));
        self.refresh_hud();
    }

    /// After an update restart, while the banner says "Restarting…"/"Reconnecting…": the server
    /// to rejoin every 5 s (a joined player only; a host's own server is not restarting).
    pub fn take_rejoin(&mut self, hosting: bool) -> Option<String> {
        let now = crate::input::monotonic_ms();
        let waiting = self.server_notice.as_ref().and_then(|n| n.phase(now)).is_some_and(|p| p != vicelink_mp_ui::NoticePhase::Countdown);
        if hosting || !waiting || self.session.is_connected() || self.session.is_connecting() || self.config.last_server.is_empty() {
            return None;
        }
        if self.rejoin_tried_ms.is_some_and(|t| now.saturating_sub(t) < 5000) {
            return None;
        }
        self.rejoin_tried_ms = Some(now);
        Some(self.config.last_server.clone())
    }

    /// Removes the server-update banner (update cancelled, or back online).
    pub fn clear_server_notice(&mut self) {
        if self.server_notice.take().is_some() {
            self.refresh_hud();
        }
    }

    /// The status pill (0.14.0) for the current session state, if any.
    fn status_pill(&mut self) -> Option<StatusPill> {
        use crate::session::SessionState;
        if !self.session.is_connected() {
            self.connected_since = None;
            self.clock_shown = None;
        }
        match &self.session.state {
            SessionState::Connected => {
                let since = *self.connected_since.get_or_insert_with(std::time::Instant::now);
                let secs = since.elapsed().as_secs().min(u64::from(u32::MAX)) as u32;
                self.clock_shown = Some(secs);
                let title = if !self.session.server_name.is_empty() {
                    self.session.server_name.clone()
                } else if self.session.is_hosting || self.session.host_name.is_empty() {
                    format!("Сервер игрока {}", self.config.player_name)
                } else {
                    format!("Сервер игрока {}", self.session.host_name)
                };
                let players = self.session.player_count.min(usize::from(u16::MAX)) as u16;
                Some(StatusPill {
                    state: PillState::Live,
                    title,
                    players: Some((players, u16::from(self.session.max_players.max(1)))),
                    hosting: Some(self.session.is_hosting),
                    elapsed_s: Some(secs),
                    event: self.hud_notice.clone(),
                })
            }
            SessionState::Connecting { target } => Some(StatusPill {
                state: PillState::Connecting,
                title: format!("Подключение к {target}\u{2026}"),
                ..StatusPill::default()
            }),
            _ => self.hud_notice.clone().filter(|s| !s.is_empty()).map(|title| StatusPill {
                state: PillState::Ended,
                title,
                ..StatusPill::default()
            }),
        }
    }

    pub fn refresh_hud(&mut self) {
        let status = self.status_pill();
        let notice_ms = crate::input::monotonic_ms();
        if self.server_notice.as_ref().is_some_and(|n| n.view(notice_ms).is_none()) {
            self.server_notice = None;
        }
        let notice = self.server_notice.clone();
        let notice = notice.as_ref();
        if self.session.is_connected() {
            let host_display = if self.session.host_name.is_empty() {
                self.config.player_name.as_str()
            } else {
                self.session.host_name.as_str()
            };
            let top_left = Self::format_connected_top_left(
                self.session.rtt_ms,
                self.session.player_count,
                self.session.max_players,
                host_display,
                self.hud_notice.as_deref(),
            );
            let chat_open = self.ui.menu.is_open() && self.ui.menu.current_page_id() == "chat";
            let chat = crate::chat::visible_lines(std::time::Instant::now(), chat_open);
            let now = std::time::Instant::now();
            let board = self.scoreboard_held.then(|| self.build_scoreboard());
            let (accept, decline) = (
                crate::config::vk_display_name(self.config.duel_accept_key),
                crate::config::vk_display_name(self.config.duel_decline_key),
            );
            let duel = crate::duel::hud(now, &self.session.local_player_name, (&accept, &decline));
            // "[G]  Name" while the crosshair is on someone (not mid-duel, not in the menu).
            let prompt = (self.config.interact_key != 0 && !self.ui.menu.is_open() && crate::duel::opponent().is_none())
                .then(crate::sync::markers::aimed_player)
                .flatten()
                .and_then(|id| self.session.roster.iter().find(|p| p.id == id))
                .map(|p| format!("{}\t{}", crate::config::vk_display_name(self.config.interact_key), p.name));
            let hud = Hud::new(top_left, Self::version_badge())
                .with_chat(chat)
                .with_ping(self.session.rtt_ms)
                .with_overlays(crate::toasts::visible(now), crate::toasts::card(now), board)
                .with_people(self.voice_rows(now), crate::toasts::player_banner(now))
                .with_duel(duel, prompt);
            let hud = hud.with_server_notice(notice, notice_ms);
            self.ui.set_hud(match status {
                Some(s) => hud.with_status(s),
                None => hud,
            });
        } else if let Some(s) = status {
            let top = self.hud_notice.clone().unwrap_or_default();
            self.ui.set_hud(Hud::new(top, Self::version_badge()).with_status(s).with_server_notice(notice, notice_ms));
        } else if notice.is_some() {
            // Dropped by the restart: the banner keeps saying "Reconnecting…".
            self.ui.set_hud(Hud::new("", Self::version_badge()).with_server_notice(notice, notice_ms));
        } else if self.preview_hud {
            let hud = Hud::new(
                Self::format_preview_top_left(&self.config.player_name),
                Self::version_badge(),
            );
            self.ui.set_hud(hud);
        } else if self.ui.menu.is_open() && self.config.show_hud {
            let hud = Hud::new("", Self::version_badge());
            self.ui.set_hud(hud);
        } else {
            self.ui.clear_hud();
        }
        self.duo_tick();
    }

    fn apply_action(&mut self, action: UiAction, fx: &mut MenuSideEffects) {
        match action {
            UiAction::Opened => {
                self.deck_sync();
                if self.ui.menu.current_page_id()=="duo_deck"{self.deck_refresh();}
                self.duo_refresh();
                self.sync_about_labels();
                self.sync_host_page();
                if self.ui.menu.current_page_id() == "browser" {
                    self.begin_browser_refresh(fx);
                }
            }
            UiAction::Closed => {
                fx.menu_closed = true;
                // No character yet: the picker comes back (the player can still Leave from the menu).
                if self.session.is_connected() && !crate::coop::active() && crate::profile::is_loaded() && !crate::profile::has_character() {
                    self.force_picker_if_needed();
                    fx.menu_closed = false;
                } else if crate::profile::is_previewing() {
                    // 0.13.0: closing the menu keeps the character being tried (only Cancel undoes it).
                    self.keep_tried_character();
                }
            }
            UiAction::PageChanged(page_id) => {
                if page_id=="duo_deck"{self.deck_refresh();}
                if page_id=="garage_catalog"{self.garage_search("",None);}
                self.duo_refresh();
                if page_id == "profile" || page_id == "character" {
                    if page_id == "profile" && crate::profile::is_previewing() {
                        self.keep_tried_character();
                    }
                    self.sync_character_pages();
                }
                if page_id == "about" {
                    self.sync_about_labels();
                } else if page_id == "host" {
                    self.sync_host_page();
                } else if page_id == "browser" {
                    self.begin_browser_refresh(fx);
                } else if page_id == "friends" {
                    self.sync_friends_page();
                } else if page_id == "players" {
                    self.selected_player_id = None;
                } else if page_id == "player_action" {
                    let target_id = self
                        .ui
                        .menu
                        .page("players")
                        .and_then(MenuPage::selected_item)
                        .and_then(|item| parse_player_item_id(&item.id));
                    if let Some(pid) = target_id
                        && self.can_open_player(pid)
                    {
                        self.selected_player_id = Some(pid);
                        self.sync_player_action_page();
                    } else {
                        self.selected_player_id = None;
                        self.ui.with_menu_mut(|m| {
                            if m.current_page_id() == "player_action" {
                                m.pop_page();
                            }
                        });
                    }
                }
            }
            UiAction::Triggered(id) if id.starts_with("deck_open:") => self.deck_open(&id[10..],fx),
            UiAction::ChoiceChanged{id,index,..} if id=="deck_filter"=>{self.deck_filter=index.min(3);self.deck_refresh();},
            UiAction::ChoiceChanged{id,index,..} if id=="deck_style"=>{self.config.deck_style=index.min(2) as u8;self.deck_refresh();fx.save_config=true;},
            UiAction::Triggered(id) if id == "settings_ui_move" => {
                self.moving = Some((self.config.ui_offset_x, self.config.ui_offset_y));
                self.set_item_label("duo_interface", "settings_ui_move", "Стрелки для перемещения, Enter сохранить, Esc отменить");
            }
            UiAction::Triggered(id) if id == "chat_quick_send" => {
                let i = self
                    .ui
                    .menu
                    .page("chat")
                    .and_then(|p| p.items.iter().find(|i| i.id == "chat_quick"))
                    .and_then(|i| match &i.kind {
                        MenuItemKind::Choice { selected, .. } => Some(*selected),
                        _ => None,
                    })
                    .unwrap_or(0);
                if let Some(text) = QUICK_MESSAGES.get(i).and_then(|m| crate::chat::sanitize_message(m))
                    && self.session.is_connected()
                {
                    fx.session_action = Some(MenuSessionAction::SendChat(text));
                }
            }
            UiAction::Triggered(id) if id.starts_with("pick_m_") => {
                let cat = crate::characters::categories().get(self.pick_category).copied().unwrap_or("");
                let shown = crate::characters::shown_in(cat, false);
                if let Some(e) = id["pick_m_".len()..].parse::<usize>().ok().and_then(|i| shown.get(i)) {
                    let worn = crate::sync::character::status().body_model == e.key;
                    if worn && self.pick_trying.as_ref().is_some_and(|c| c.model == e.key) {
                        // Second Enter on the person you are wearing: keep them.
                        self.keep_tried_character();
                    } else {
                        self.try_character(crate::profile::Character { model: e.key, outfit: 0, name: crate::characters::pretty(e.name) });
                    }
                }
            }
            UiAction::Triggered(id) if id.starts_with("prof_slot_") => {
                let saved = crate::profile::current().saved;
                if let Some(c) = id["prof_slot_".len()..].parse::<usize>().ok().and_then(|i| saved.get(i)).cloned() {
                    let _ = crate::profile::choose(c);
                    self.sync_character_pages();
                }
            }
            UiAction::Triggered(id) if id == "pick_confirm" => self.keep_tried_character(),
            UiAction::Triggered(id) if id == "pick_cancel" => {
                crate::profile::cancel_preview();
                self.pick_trying = None;
                if crate::profile::has_character() || !self.session.is_connected() {
                    self.ui.with_menu_mut(|m| {
                        if m.current_page_id() == "character" {
                            m.pop_page();
                        }
                    });
                }
                self.sync_character_pages();
            }
            UiAction::Triggered(id) if id == "prof_choose" => {
                self.ui.with_menu_mut(|m| {
                    m.push_page("character");
                });
                self.sync_character_pages();
            }
            UiAction::Triggered(id) if id == "prof_story" => {
                let _ = crate::profile::play_story();
                self.pick_trying = None;
                self.sync_character_pages();
            }
            UiAction::Triggered(id) if id == "prof_delete" => {
                self.ui.with_menu_mut(|m| {
                    m.show_confirm(
                        ConfirmDialog::new(
                            CONFIRM_DELETE_PROFILE_ID,
                            "Удалить мой профиль",
                            "Все сохранённые персонажи и их облики будут удалены с этого ПК. При входе придётся выбрать героя заново.",
                        )
                        .with_labels("Удалить", "Оставить"),
                    );
                });
            }
            UiAction::ChoiceChanged { id, index, .. } if id == "pick_cat" => {
                self.pick_category = index;
                self.sync_character_pages();
            }
            UiAction::ChoiceChanged { id, index, .. } if id == "prof_look" => {
                let st = crate::sync::character::status();
                if let Some(mut c) = crate::profile::current().character {
                    let outfit = if index == 0 { 0 } else { st.looks.get(index - 1).copied().unwrap_or(0) };
                    if c.outfit != outfit {
                        c.outfit = outfit;
                        let _ = crate::profile::choose(c);
                    }
                }
            }
            UiAction::Triggered(id) if id.starts_with("friend_rm_") => {
                if let Ok(i) = id["friend_rm_".len()..].parse::<usize>()
                    && i < self.config.friends.len()
                {
                    self.config.friends.remove(i);
                    crate::friends::set_friends(self.config.friends.clone());
                    fx.save_config = true;
                    self.sync_friends_page();
                    self.sync_players_page();
                }
            }
            UiAction::Triggered(id) if id.starts_with("garage_cat:") => {
                if let Ok(cat)=id[11..].parse::<u8>(){if cat<(rd::GROUPS.len() as u8){
                    self.garage_search("",Some(cat));self.ui.with_menu_mut(|m|{m.push_page("garage_catalog");});
                }}
            }
            UiAction::Triggered(id) if id.starts_with("garage_car:") => self.garage_select(&id[11..],fx),
            UiAction::Triggered(id) => match id.as_str() {
                "account_sign_in" => fx.account_action = Some(AccountAction::SignIn),
                "account_cancel" => fx.account_action = Some(AccountAction::Cancel),
                "account_sign_out" => fx.account_action = Some(AccountAction::SignOut),
                "browser_refresh" => {
                    self.begin_browser_refresh(fx);
                }
                "join_connect" => {
                    // Typed but not confirmed with Enter still counts.
                    if let Some(pw) = self.read_text_field("join", "join_password") {
                        let clean = crate::config::sanitize_password(&pw);
                        if clean != self.config.join_password {
                            self.config.join_password = clean;
                            fx.save_config = true;
                        }
                    }
                    let raw = self
                        .read_text_field("join", "join_address")
                        .unwrap_or_default();
                    let _ = self.request_join_address(&raw, fx);
                }
                "duo_launch" => self.duo_launch(fx),
                id if id.starts_with("d_")=>self.duo_action(id,fx),
                "host_stop" => {
                    self.host_copy_feedback = None;
                    fx.session_action = Some(MenuSessionAction::StopHosting);
                }
                "host_copy_link" => {
                    if let Some(link) = self.host.share_link.clone() {
                        fx.session_action = Some(MenuSessionAction::CopyHostLink(link));
                    } else {
                        self.set_host_copy_feedback("Ссылка ещё не готова");
                    }
                }
                "leave" => {
                    fx.session_action = Some(MenuSessionAction::Leave);
                }
                "player_friend" => {
                    if let Some(pid) = self.selected_player_id
                        && let Some(fid) = crate::friends::player_id_of(pid)
                        && let Some(player) = self.session.roster.iter().find(|p| p.id == pid)
                    {
                        let name = player.name.clone();
                        if let Some(i) = self.config.friends.iter().position(|f| f.id == Some(fid)) {
                            self.config.friends.remove(i);
                        } else {
                            crate::friends::upsert(
                                &mut self.config.friends,
                                crate::friends::Friend { name, tag: crate::friends::tag_of(fid), id: Some(fid) },
                            );
                        }
                        crate::friends::set_friends(self.config.friends.clone());
                        fx.save_config = true;
                        self.sync_players_page();
                        self.sync_friends_page();
                    }
                }
                "player_teleport" => {
                    if let Some(target_id) = self.selected_player_id
                        && self.can_open_player(target_id)
                    {
                        // The server answers (off / ask / on); the reply shows as a toast or chat line.
                        fx.session_action = Some(MenuSessionAction::SendChat(format!("/tp #{target_id}")));
                        self.ui.with_menu_mut(Menu::close_menu);
                    }
                }
                "player_duel" => {
                    if let Some(target_id) = self.selected_player_id
                        && self.can_open_player(target_id)
                    {
                        match crate::duel::challenge(target_id, crate::profile::has_character()) {
                            Ok(cmd) => {
                                // The server answers (invite sent / refused) as a chat line.
                                fx.session_action = Some(MenuSessionAction::SendChat(cmd));
                                self.ui.with_menu_mut(Menu::close_menu);
                            }
                            Err(why) => {
                                crate::toasts::push(crate::toasts::ToastKind::Warn, why, std::time::Instant::now());
                                self.refresh_hud();
                            }
                        }
                    }
                }
                "player_kick" => {
                    if let Some(target_id) = self.selected_player_id
                        && self.can_kick_player(target_id)
                        && let Some(player) =
                            self.session.roster.iter().find(|p| p.id == target_id)
                    {
                        fx.session_action = Some(MenuSessionAction::KickPlayer {
                            player_id: target_id,
                            player_name: player.name.clone(),
                        });
                        self.selected_player_id = None;
                        self.ui.with_menu_mut(|m| {
                            if m.current_page_id() == "player_action" {
                                m.pop_page();
                            }
                        });
                    }
                }
                other => {
                    if let Some(idx) = parse_browser_server_item_id(other)
                        && let Some(row) = self.browser_rows.get(idx).cloned()
                        && !row.is_full
                    {
                        self.join_browser_address(&row.address, fx);
                    }
                }
            },
            UiAction::TextSubmitted { id, value } if id == "friends_add" => {
                let msg = match crate::friends::parse_code(&value) {
                    Some((name, tag)) => {
                        // A player here now with that code: save them with their id and real name.
                        let online = self.session.roster.iter().find_map(|p| {
                            let id = crate::friends::player_id_of(p.id)?;
                            (crate::friends::tag_of(id) == tag && p.name.eq_ignore_ascii_case(&name)).then(|| (p.name.clone(), id))
                        });
                        let code = match &online {
                            Some((n, id)) => crate::friends::code_of(n, *id),
                            None => format!("{name}#{tag:04}"),
                        };
                        let friend = match online {
                            Some((n, id)) => crate::friends::Friend { name: n, tag, id: Some(id) },
                            None => crate::friends::Friend { name, tag, id: None },
                        };
                        let known = friend.id.is_some();
                        let added = crate::friends::upsert(&mut self.config.friends, friend);
                        crate::friends::set_friends(self.config.friends.clone());
                        fx.save_config = true;
                        match (added, known) {
                            (false, _) => format!("{code} уже в друзьях"),
                            (true, true) => format!("{code} добавлен в друзья и сейчас в сети"),
                            (true, false) => format!("Код {code} сохранён до встречи в игре"),
                        }
                    }
                    None => "Введите код в формате Имя#1234".to_owned(),
                };
                self.sync_friends_page();
                self.set_text_field("friends", "friends_add", "");
                self.set_label_value("friends", "friends_status", &msg);
            }
            UiAction::TextSubmitted { id, value } => match id.as_str() {
                "duo_search_query" => self.update_duo_search(&value),
                "garage_query"=>self.garage_search(&value,None),
                "settings_password" => {
                    let clean = crate::config::sanitize_password(&value);
                    self.set_text_field("host_settings", "settings_password", &clean);
                    self.config.server_password = clean;
                    fx.save_config = true;
                }
                "join_password" => {
                    let clean = crate::config::sanitize_password(&value);
                    self.set_text_field("join", "join_password", &clean);
                    self.config.join_password = clean;
                    fx.save_config = true;
                }
                "join_address" => {
                    let clean = sanitize_server_address(&value);
                    self.set_text_field("join", "join_address", &clean);
                    self.config.last_server = clean.clone();
                    fx.save_config = true;
                    let msg = if clean.is_empty() {
                        "Сохранённый адрес удалён"
                    } else {
                        "Для входа выберите «Подключиться»"
                    };
                    self.set_label_value("join", "join_status", msg);
                }
                "settings_name" => {
                    let clean = sanitize_player_name(&value);
                    self.set_text_field("duo_extras", "settings_name", &clean);
                    if self.config.player_name != clean {
                        self.config.player_name = clean;
                        fx.save_config = true;
                    }
                }
                "chat_input" => {
                    if let Some(text) = crate::chat::sanitize_message(&value)
                        && self.session.is_connected()
                    {
                        fx.session_action = Some(MenuSessionAction::SendChat(text));
                    }
                    self.set_text_field("chat", "chat_input", "");
                }
                "settings_port" => {
                    if let Ok(port) = value.trim().parse::<u16>()
                        && port != 0
                    {
                        if self.config.server_port != port {
                            self.config.server_port = port;
                            fx.save_config = true;
                        }
                        self.set_text_field("host_settings", "settings_port", &port.to_string());
                    } else {
                        // Revert invalid port input to current valid value.
                        let cur = self.config.server_port.to_string();
                        self.set_text_field("host_settings", "settings_port", &cur);
                    }
                }
                _ => {}
            },
            UiAction::ToggleChanged { id, value } if id.starts_with("d_") => self.duo_setting(&id,value as usize,fx),
            UiAction::ChoiceChanged { id, index, .. } if id.starts_with("d_") => self.duo_setting(&id,index,fx),
            UiAction::ToggleChanged { id, value } => match id.as_str() {
                "settings_public" => {
                    if value && !self.config.use_tunnel {
                        // Revert toggle until the user explicitly confirms the privacy warning.
                        self.set_toggle_value("host_settings", "settings_public", false);
                        self.ui.with_menu_mut(|m| {
                            m.show_confirm(
                                ConfirmDialog::new(
                                    CONFIRM_PUBLIC_NO_TUNNEL_ID,
                                    "Открыть доступ к серверу?",
                                    PUBLIC_NO_TUNNEL_MESSAGE,
                                )
                                .with_labels("Открыть доступ", "Отмена"),
                            );
                        });
                    } else {
                        self.config.public = value;
                        fx.save_config = true;
                    }
                }
                "settings_tunnel" => {
                    self.config.use_tunnel = value;
                    fx.save_config = true;
                    if !self.host.active {
                        self.host = HostStatusSnapshot::idle(value);
                        self.sync_host_page();
                    }
                }
                "settings_preview_hud" => {
                    self.preview_hud = value;
                }
                "settings_profiler" => {
                    self.config.profile = value;
                    fx.save_config = true;
                    fx.profiler_changed = Some(value);
                }
                "settings_voice_toggle" => {
                    self.config.voice_toggle = value;
                    fx.save_config = true;
                }
                "settings_voice" => {
                    self.config.voice = value;
                    crate::voice::set_enabled(value);
                    fx.save_config = true;
                }
                "settings_light_world" => {
                    self.config.light_world = value;
                    crate::config::set_live_light_world(value);
                    fx.save_config = true;
                }
                "settings_empty_world" => {
                    self.config.empty_world = value;
                    set_live_empty_world(value);
                    fx.save_config = true;
                    fx.empty_world_changed = Some(value);
                }
                "settings_pvp" => {
                    self.config.pvp = value;
                    crate::sync::combat::set_host_pvp_setting(value);
                    fx.save_config = true;
                }
                "settings_npc_sync" => {
                    self.config.npc_sync = value;
                    fx.save_config = true;
                }
                _ => {}
            },
            UiAction::ChoiceChanged { id, .. } if BindTarget::ALL.iter().any(|t| t.row() == id) => {
                let target = BindTarget::ALL.into_iter().find(|t| t.row() == id).unwrap_or(BindTarget::MenuKey);
                self.binding = Some(target);
                self.set_choice_text("settings", target.row(), PRESS_A_KEY);
            }
            UiAction::ChoiceChanged { id, index, .. } if matches!(id.as_str(), "duel_first_to" | "duel_minutes" | "duel_arena" | "duel_weapons") => {
                let c = &mut self.config;
                let changed = match id.as_str() {
                    "duel_first_to" => DUEL_KILL_CHOICES.get(index).is_some_and(|&k| std::mem::replace(&mut c.duel_first_to, k) != k),
                    "duel_minutes" => DUEL_MINUTE_CHOICES.get(index).is_some_and(|&m| std::mem::replace(&mut c.duel_minutes, m) != m),
                    "duel_weapons" => index <= 1 && std::mem::replace(&mut c.duel_own_weapons, index == 0) != (index == 0),
                    _ => DUEL_ARENA_CHOICES.get(index).is_some_and(|&a| std::mem::replace(&mut c.duel_arena_m, a) != a),
                };
                if changed {
                    fx.save_config = true;
                    // Hosting now: the server takes the new rules for the next duel.
                    if self.session.is_hosting && self.session_connected() {
                        let c = &self.config;
                        fx.session_action = Some(MenuSessionAction::SendChat(format!(
                            "/duelrules {} {} {} {}",
                            c.duel_first_to,
                            c.duel_minutes,
                            c.duel_arena_m,
                            if c.duel_own_weapons { "own" } else { "set" }
                        )));
                    }
                }
            }
            UiAction::ChoiceChanged { id, index, .. } if id == "settings_invite_sound" => {
                if let Ok(n) = u8::try_from(index)
                    && usize::from(n) <= crate::sound::GAME_SOUNDS.len()
                {
                    self.config.invite_sound = n;
                    crate::sound::set_invite_choice(n);
                    let _ = crate::sound::play_choice(n);
                    fx.save_config = true;
                }
            }
            UiAction::ChoiceChanged { id, index, .. } if id == "settings_pad_combo" => {
                if let Some(&(combo, _)) = PAD_COMBO_CHOICES.get(index)
                    && self.config.pad_combo != combo
                {
                    self.config.pad_combo = combo;
                    fx.save_config = true;
                    fx.keybinds_changed = true;
                }
            }
            UiAction::ChoiceChanged { id, index, .. } => {
                if id == "settings_ui_anchor"
                    && let Some(&anchor) = MenuAnchor::ALL.get(index)
                    && self.config.ui_anchor != anchor
                {
                    self.config.ui_anchor = anchor;
                    let placement = self.config.menu_placement();
                    self.ui.set_menu_placement(placement);
                    fx.save_config = true;
                }
            }
            UiAction::Confirmed(id) if id == CONFIRM_DELETE_PROFILE_ID => {
                let _ = crate::profile::delete();
                self.pick_trying = None;
                self.sync_character_pages();
                self.force_picker_if_needed();
            }
            UiAction::Confirmed(id) => {
                if id == CONFIRM_PUBLIC_NO_TUNNEL_ID {
                    self.config.public = true;
                    self.set_toggle_value("host_settings", "settings_public", true);
                    fx.save_config = true;
                }
            }
            UiAction::Cancelled(id) => {
                if id == CONFIRM_PUBLIC_NO_TUNNEL_ID {
                    self.config.public = false;
                    self.set_toggle_value("host_settings", "settings_public", false);
                }
            }
            UiAction::ServerSelected(entry) => {
                if !entry.is_full {
                    self.join_browser_address(&entry.address, fx);
                }
            }
        }
    }

    fn join_browser_address(&mut self, address: &str, fx: &mut MenuSideEffects) {
        match self.request_join_address(address, fx) {
            Ok(()) => {
                self.ui.with_menu_mut(Menu::close_menu);
                fx.menu_closed = true;
            }
            Err(err) => {
                self.browser_error = Some(err);
                self.sync_browser_page();
            }
        }
    }

    fn request_join_address(
        &mut self,
        raw: &str,
        fx: &mut MenuSideEffects,
    ) -> Result<(), String> {
        let clean = sanitize_server_address(raw);
        match parse_join_target(&clean) {
            Ok(target) => {
                if self.config.last_server != clean {
                    self.config.last_server = clean.clone();
                    self.set_text_field("join", "join_address", &clean);
                    fx.save_config = true;
                }
                self.set_label_value(
                    "join",
                    "join_status",
                    &format!("Подключение к {}...", target.display()),
                );
                fx.session_action = Some(MenuSessionAction::Join(clean));
                Ok(())
            }
            Err(err) => {
                self.set_label_value("join", "join_status", &err);
                Err(err)
            }
        }
    }

    fn begin_browser_refresh(&mut self, fx: &mut MenuSideEffects) {
        self.browser_loading = true;
        self.browser_error = None;
        self.sync_browser_page();
        fx.refresh_browser = true;
    }

    fn browser_status_text(&self) -> String {
        if self.browser_loading {
            "Загрузка".to_owned()
        } else if let Some(ref reason) = self.browser_error {
            format!("Список серверов недоступен. {reason}")
        } else if self.browser_rows.is_empty() {
            "Пока нет открытых серверов".to_owned()
        } else if self.browser_rows.len() == 1 {
            "1 сервер".to_owned()
        } else {
            format!("Серверов {}", self.browser_rows.len())
        }
    }

    fn sync_browser_page(&mut self) {
        let status_text = self.browser_status_text();
        let mut items = Vec::with_capacity(2 + self.browser_rows.len());
        items.push(MenuItem::action("browser_refresh", "Обновить"));
        items.push(MenuItem::label("browser_status", status_text, ""));
        for (idx, row) in self.browser_rows.iter().enumerate() {
            let ui_entry = UiServerEntry::new(
                &row.name,
                &row.address,
                row.players,
                row.max_players,
                0,
            )
            .with_host_name(&row.host_name)
            .with_region(&row.region)
            .with_uses_tunnel(row.uses_tunnel)
            .with_mp_version(&row.mp_version)
            .with_is_full(row.is_full)
            .with_version_mismatch(row.version_mismatch);
            items.push(
                MenuItem::server_row_with_label(
                    browser_server_item_id(idx),
                    &row.label,
                    ui_entry,
                )
                .with_enabled(!row.is_full),
            );
        }

        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("browser") {
                let prev_selected_id = page.selected_item().map(|i| i.id.clone());
                page.items = items;
                if let Some(prev_id) = prev_selected_id
                    && let Some(idx) = page
                        .items
                        .iter()
                        .position(|i| i.id == prev_id && i.is_selectable())
                {
                    page.selected = idx;
                } else {
                    page.select_first_selectable();
                }
                page.sync_scroll();
            }
        });
    }

    /// Another player in the session (opens the Player page: friend actions, Kick for the host).
    fn can_open_player(&self, player_id: u16) -> bool {
        self.session.is_connected()
            && player_id != 0
            && player_id != self.session.local_player_id
            && self.session.roster.iter().any(|p| p.id == player_id)
    }

    fn can_kick_player(&self, player_id: u16) -> bool {
        self.session.is_connected()
            && self.session.is_hosting
            && player_id != 0
            && player_id != self.session.local_player_id
            && self.session.roster.iter().any(|p| p.id == player_id)
    }

    fn sync_root_session_items(&mut self, connected: bool) {
        if !connected {
            self.selected_player_id = None;
        }
        self.ui.with_menu_mut(|m| {
            if let Some(root) = m.page_mut("root") {
                duo_connection_tiles(root, connected);
            }
            if let Some(t)=m.page_mut("duo_team"){for i in &mut t.items{if matches!(i.id.as_str(),"chat"|"players"|"scoreboard"){i.enabled=connected}}}
            if let Some(t)=m.page_mut("duo"){for i in &mut t.items{if i.id=="leave"{i.enabled=connected}}}

            if !connected {
                while m.page_stack.len() > 1
                    && matches!(m.current_page_id(), "players" | "player_action" | "chat"|"scoreboard")
                {
                    m.pop_page();
                }
            }
        });
    }

    fn sync_players_page(&mut self) {
        let items: Vec<MenuItem> = if !self.session.is_connected() || self.session.roster.is_empty()
        {
            vec![MenuItem::label("players_empty", "В игре никого нет", "")]
        } else {
            let can_kick = self.session.is_hosting;
            self.session
                .roster
                .iter()
                .map(|p| {
                    let is_self = p.id == self.session.local_player_id;
                    let is_host = is_host_player(&self.session, p);
                    let mut base_label = format_player_name_tags(p, is_self, is_host);
                    if crate::friends::is_friend_player(p.id) {
                        base_label.insert_str(0, "* ");
                    }
                    if !is_self {
                        base_label.push_str(&format_player_score(p.id));
                    } else if let Some((cash, bank)) = crate::economy::balance() {
                        // Our money on this server (0.14.0); /money in chat says the same.
                        base_label.push_str(&format!(" \u{00B7} ${cash} \u{00B7} в банке ${bank}"));
                    }
                    let ping = format_player_ping(&self.session, p);
                    let id = player_item_id(p.id);
                    if !is_self || can_kick {
                        // Everyone can open another player (friends); only the host sees Kick there.
                        let label = match ping {
                            Some(ms) => format!("{base_label} \u{00B7} {ms}"),
                            None => base_label,
                        };
                        if !is_self {
                            MenuItem::submenu(id, label, "player_action")
                        } else {
                            MenuItem::label(id, label, "")
                        }
                    } else {
                        MenuItem::label(id, base_label, ping.unwrap_or_default())
                    }
                })
                .collect()
        };

        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("players") {
                let prev_selected_id = page.selected_item().map(|i| i.id.clone());
                page.items = items;
                if let Some(prev_id) = prev_selected_id
                    && let Some(idx) = page
                        .items
                        .iter()
                        .position(|i| i.id == prev_id && i.is_selectable())
                {
                    page.selected = idx;
                } else {
                    page.select_first_selectable();
                }
                page.sync_scroll();
            }
        });

        self.sync_player_action_page();
        self.sync_scoreboard_page();
    }

    /// Rebuilds the Account page from [`crate::account::status`].
    pub fn sync_account_page(&mut self) {
        let st = crate::account::status();
        let mut items = vec![MenuItem::label(
            "account_status",
            "Fluxer",
            match (&st.name, st.busy) {
                (Some(n), _) => format!("Вы вошли как {n}"),
                (None, true) => "Выполняется вход...".to_owned(),
                (None, false) => "Вы не вошли".to_owned(),
            },
        )];
        if !st.line.is_empty() {
            items.push(MenuItem::label("account_line", "", &st.line));
        }
        items.push(match (&st.name, st.busy) {
            (Some(_), _) => MenuItem::action("account_sign_out", "Выйти из аккаунта"),
            (None, true) => MenuItem::action("account_cancel", "Отменить вход"),
            (None, false) => MenuItem::action("account_sign_in", "Войти через Fluxer"),
        });
        let (pvp, duels) = crate::stats::lines(&crate::stats::current());
        items.push(MenuItem::label("account_stats_pvp", "Бои", pvp));
        items.push(MenuItem::label("account_stats_duel", "Дуэли", duels));
        items.push(MenuItem::label("account_why", "После входа", "Подтверждённое имя и сетевая статистика"));
        items.push(MenuItem::label(
            "account_note",
            "",
            "Вход по желанию через браузер. Пароль остаётся у Fluxer.",
        ));
        use vicelink_mp_ui::icons::ui;
        let items = sectioned(
            items,
            &[
                (
                    ui::SHIELD,
                    "Fluxer",
                    &[("account_status", if st.name.is_some() { ui::CHECK } else { ui::PERSON }), ("account_line", ui::ARROW), ("account_sign_in", ui::ARROW), ("account_cancel", ui::CROSS), ("account_sign_out", ui::QUIT)],
                ),
                (ui::PROGRESS, "Ваша статистика", &[("account_stats_pvp", ui::HEALTH), ("account_stats_duel", ui::RACING)]),
                (ui::HELP, "Зачем входить", &[("account_why", ui::STAR), ("account_note", ui::LOCK)]),
            ],
        );
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("account") {
                page.items = items;
                page.selected = page.selected.min(page.items.len().saturating_sub(1));
                if !page.items.get(page.selected).is_some_and(MenuItem::is_selectable) {
                    page.select_first_selectable();
                }
                page.sync_scroll();
            }
        });
    }

    fn sync_friends_page(&mut self) {
        let my_code = crate::friends::code_of(&self.config.player_name, self.config.friend_key);
        let mut items = vec![
            MenuItem::label("friends_my_code", "Ваш код", my_code),
            MenuItem::text_input(
                "friends_add",
                "Добавить по коду",
                TextInputField::new("Имя#1234, затем Enter", 40),
            ),
            MenuItem::label("friends_status", "Статус", ""),
        ];
        if self.config.friends.is_empty() {
            items.push(MenuItem::label("friends_empty", "Список друзей пуст", ""));
        }
        for (i, f) in self.config.friends.iter().enumerate() {
            let seen = if f.id.is_some() { "" } else { " (ещё не встречались)" };
            items.push(MenuItem::action(format!("friend_rm_{i}"), format!("* {}{seen}  ·  Enter удалит друга", f.code())));
        }
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("friends") {
                let sel = page.selected;
                page.items = items;
                page.selected = sel.min(page.items.len().saturating_sub(1));
                if !page.items.get(page.selected).is_some_and(MenuItem::is_selectable) {
                    page.select_first_selectable();
                }
                page.sync_scroll();
            }
        });
    }

    fn sync_scoreboard_page(&mut self) {
        let board = crate::sync::combat::board();
        let mut rows: Vec<(String, crate::sync::combat::Score)> = self
            .session
            .roster
            .iter()
            .map(|p| {
                let you = p.id == self.session.local_player_id;
                let name = if you { format!("{} (вы)", p.name) } else { p.name.clone() };
                (name, board.get(&p.id).copied().unwrap_or_default())
            })
            .collect();
        rows.sort_by(|a, b| b.1.kills.cmp(&a.1.kills).then(a.1.deaths.cmp(&b.1.deaths)).then(a.0.cmp(&b.0)));
        let items: Vec<MenuItem> = if rows.is_empty() {
            vec![MenuItem::label("scoreboard_empty", "В игре никого нет", "")]
        } else {
            rows.into_iter()
                .enumerate()
                .map(|(i, (name, sc))| {
                    MenuItem::label(
                        format!("scoreboard_{i}"),
                        format!("{}. {name}", i + 1),
                        format!("Убито {}  Смертей {}", sc.kills, sc.deaths),
                    )
                })
                .collect()
        };
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("scoreboard") {
                page.items = items;
                page.sync_scroll();
            }
        });
    }

    fn sync_player_action_page(&mut self) {
        let target = self.selected_player_id.and_then(|pid| {
            if self.can_open_player(pid) {
                self.session.roster.iter().find(|p| p.id == pid).cloned()
            } else {
                None
            }
        });

        match target {
            Some(player) => {
                let title = player.name.clone();
                let mut items = Vec::with_capacity(2);
                if let Some(ping) = format_player_ping(&self.session, &player) {
                    items.push(MenuItem::label("player_action_ping", "Задержка", ping));
                }
                if crate::friends::player_id_of(player.id).is_some() {
                    let label = if crate::friends::is_friend_player(player.id) { "Убрать из друзей" } else { "Добавить в друзья" };
                    items.push(MenuItem::action("player_friend", label));
                }
                if self.can_kick_player(player.id) {
                    items.push(MenuItem::action("player_kick", "Исключить"));
                }
                if crate::chat::server_commands() {
                    items.push(MenuItem::action("player_teleport", "Переместиться к игроку"));
                }
                if crate::duel::available() {
                    let label = if crate::duel::opponent() == Some(player.id) { "Соперник в дуэли" } else { "Вызвать на дуэль" };
                    items.push(MenuItem::action("player_duel", label));
                }
                self.ui.with_menu_mut(|m| {
                    if let Some(page) = m.page_mut("player_action") {
                        page.title = title;
                        page.items = items;
                        page.select_first_selectable();
                        page.sync_scroll();
                    }
                });
            }
            None => {
                self.selected_player_id = None;
                self.ui.with_menu_mut(|m| {
                    if m.current_page_id() == "player_action" {
                        m.pop_page();
                    }
                    if let Some(page) = m.page_mut("player_action") {
                        page.title = "Игрок".into();
                        page.items =
                            vec![MenuItem::label("player_action_empty", "Игрок не выбран", "")];
                        page.select_first_selectable();
                    }
                });
            }
        }
    }

    fn sync_host_page(&mut self) {
        let active = self.host.active;
        let can_copy = active && self.host.share_link.is_some();
        let status = self.host.status_line.clone();
        let note = self
            .host_copy_feedback
            .clone()
            .unwrap_or_else(|| self.host.note_line.clone());
        let browser_line = active.then(|| self.host.browser_line.clone()).flatten();

        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("host") {
                for item in &mut page.items {
                    match item.id.as_str() {
                        "duo_launch" | "d_mode" => item.enabled = !active && !self.session.is_connected() && !self.session.is_connecting(),
                        "host_copy_link" => item.enabled = can_copy,
                        "host_stop" => item.enabled = active,
                        "host_status" => {
                            if let MenuItemKind::Label { value } = &mut item.kind {
                                *value = status.clone();
                            }
                        }
                        "host_note" => {
                            if let MenuItemKind::Label { value } = &mut item.kind {
                                *value = note.clone();
                            }
                        }
                        _ => {}
                    }
                }
                match browser_line {
                    Some(line) => {
                        if let Some(item) = page.items.iter_mut().find(|i| i.id == "host_browser") {
                            if let MenuItemKind::Label { value } = &mut item.kind {
                                *value = line;
                            }
                        } else {
                            page.items
                                .push(MenuItem::label("host_browser", "Список серверов", line));
                        }
                    }
                    None => {
                        page.items.retain(|i| i.id != "host_browser");
                    }
                }
                if !page
                    .items
                    .get(page.selected)
                    .is_some_and(MenuItem::is_selectable)
                {
                    page.select_first_selectable();
                }
            }
        });
    }

    fn sync_about_labels(&mut self) {
        self.set_label_value("about", "about_version", &Self::version_badge());
    }

    fn read_text_field(&self, page_id: &str, item_id: &str) -> Option<String> {
        let page = self.ui.menu.page(page_id)?;
        let item = page.items.iter().find(|i| i.id == item_id)?;
        match &item.kind {
            MenuItemKind::TextInput(f) => Some(f.value.clone()),
            _ => None,
        }
    }

    fn set_text_field(&mut self, page_id: &str, item_id: &str, val: &str) {
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut(page_id)
                && let Some(item) = page.items.iter_mut().find(|i| i.id == item_id)
                && let MenuItemKind::TextInput(f) = &mut item.kind
            {
                f.value = val.to_string();
                f.cursor = f.char_len();
            }
        });
    }

    fn set_toggle_value(&mut self, page_id: &str, item_id: &str, new_val: bool) {
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut(page_id)
                && let Some(item) = page.items.iter_mut().find(|i| i.id == item_id)
                && let MenuItemKind::Toggle { value, .. } = &mut item.kind
            {
                *value = new_val;
            }
        });
    }

    /// Connected without a character: open the menu on the picker (Jason/Lucia aren't allowed).
    fn force_picker_if_needed(&mut self) {
        // Co-op: Jason and Lucia may be played (the server gives each to one player).
        if !self.session.is_connected() || !crate::profile::is_loaded() || crate::profile::has_character() || crate::coop::active() {
            return;
        }
        self.ui.with_menu_mut(|m| {
            m.open_menu();
            if m.current_page_id() != "character" {
                m.push_page("character");
            }
        });
        self.sync_character_pages();
    }

    /// Keep the character being tried on, and leave the picker.
    fn keep_tried_character(&mut self) {
        if let Some(c) = self.pick_trying.take() {
            let _ = crate::profile::choose(c);
            self.ui.with_menu_mut(|m| {
                if m.current_page_id() == "character" {
                    m.pop_page();
                }
            });
            self.sync_character_pages();
        } else {
            // A preview with nothing to keep: back to the saved character, never stuck half-way.
            crate::profile::cancel_preview();
        }
    }

    /// Picker "Try": wear `c` for a moment (at most once per [`TRY_EVERY`]).
    fn try_character(&mut self, c: crate::profile::Character) {
        let now = std::time::Instant::now();
        if self.last_try.is_some_and(|t| now.duration_since(t) < TRY_EVERY) {
            self.set_label_value("character", "pick_info", "Подождите...");
            return;
        }
        self.last_try = Some(now);
        crate::profile::preview(&c);
        self.pick_trying = Some(c);
        self.sync_character_pages();
    }

    fn sync_character_pages(&mut self) {
        let prof = crate::profile::current();
        let st = crate::sync::character::status();
        let connected = self.session.is_connected();
        let state = if st.state.is_empty() { "Вы вне игры".to_owned() } else { st.state.clone() };

        // Profile page.
        let mut items = vec![
            MenuItem::label(
                "prof_character",
                "Персонаж",
                prof.character.as_ref().map_or_else(|| "Ещё не выбран".to_owned(), |c| c.name.clone()),
            ),
            MenuItem::label("prof_state", "Статус", &state),
            MenuItem::action("prof_choose", "Выбрать персонажа"),
        ];
        if let Some(c) = &prof.character {
            let wearing = st.body_model == c.model && !st.looks.is_empty();
            let mut opts = vec!["По умолчанию".to_owned()];
            if wearing {
                opts.extend((1..=st.looks.len()).map(|i| format!("Облик {i} из {}", st.looks.len())));
            }
            let sel = if c.outfit == 0 { 0 } else { st.looks.iter().position(|&o| o == c.outfit).map_or(0, |i| i + 1) };
            items.push(MenuItem::choice("prof_look", "Облик", opts, sel).with_enabled(wearing));
        }
        for (i, c) in prof.saved.iter().enumerate() {
            let now = prof.character.as_ref() == Some(c);
            items.push(MenuItem::action(format!("prof_slot_{i}"), format!("Сохранённый герой · {}{}", c.name, if now { "  (выбран)" } else { "" })).with_enabled(!now));
        }
        if crate::coop::active() && prof.character.is_some() {
            items.push(MenuItem::action("prof_story", "Вернуть сюжетного героя"));
        }
        items.push(MenuItem::action("prof_delete", "Удалить мой профиль"));

        // Picker page.
        let cats = crate::characters::categories();
        self.pick_category = self.pick_category.min(cats.len().saturating_sub(1));
        let cat = cats.get(self.pick_category).copied().unwrap_or("");
        let shown = crate::characters::shown_in(cat, false);
        let (asked, _) = crate::characters::check_progress();
        let info = match &self.pick_trying {
            Some(c) if st.body_model == c.model => format!("Выбран {}. Ещё раз Enter для сохранения", c.name),
            Some(c) => format!("Примерка {} · {state}", c.name),
            None if !connected => "Для примерки войдите в игру".to_owned(),
            None if prof.character.is_none() => "Выберите героя. Сюжетные роли доступны в кооперативе".to_owned(),
            None => "Выберите персонажа для примерки".to_owned(),
        };
        let trying = self.pick_trying.as_ref().map(|c| (c.model, st.body_model == c.model));
        let mut pick = vec![
            MenuItem::choice("pick_cat", "Категория", cats.iter().map(|c| match *c {
                "Story Characters" => "Сюжетные персонажи",
                "Police & Law" => "Служители закона",
                "Service & Workers" => "Работники и служащие",
                "Gangs" => "Банды",
                "Ambient Female" => "Жительницы",
                "Ambient Male" => "Жители",
                other => other,
            }.to_owned()).collect(), self.pick_category),
            MenuItem::label("pick_info", "", info),
            MenuItem::action("pick_confirm", format!("{}Сохранить персонажа", ic(vicelink_mp_ui::icons::ui::CHECK))).with_enabled(self.pick_trying.is_some()),
            MenuItem::action("pick_cancel", format!("{}{}", ic(vicelink_mp_ui::icons::ui::CROSS), if prof.character.is_none() && connected { "Завершить примерку" } else { "Отмена" })),
        ];
        if shown.is_empty() {
            let why = if asked == 0 { "Проверяем доступные модели..." } else { "Нет доступных моделей" };
            pick.push(MenuItem::label("pick_none", why, ""));
        }
        for (i, e) in shown.iter().enumerate() {
            let mark = if self.pick_trying.as_ref().is_some_and(|c| c.model == e.key) { ic(vicelink_mp_ui::icons::ui::ARROW) } else { String::new() };
            pick.push(MenuItem::action(format!("pick_m_{i}"), format!("{mark}{}", crate::characters::pretty(e.name))).with_enabled(connected));
        }

        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut("character") {
                page.enter_hint = Some(match &trying {
                    Some((model, true)) if *model != 0 => "Примерка \u{00B7} повторите для выбора".to_owned(),
                    _ => "Примерить".to_owned(),
                });
            }
            for (id, new_items) in [("profile", items), ("character", pick)] {
                if let Some(page) = m.page_mut(id) {
                    let sel = page.selected;
                    page.items = new_items;
                    page.selected = sel.min(page.items.len().saturating_sub(1));
                    if !page.items.get(page.selected).is_some_and(MenuItem::is_selectable) {
                        page.select_first_selectable();
                    }
                    page.sync_scroll();
                }
            }
        });
    }

    fn set_item_label(&mut self, page_id: &str, item_id: &str, label: &str) {
        self.ui.with_menu_mut(|m| {
            if let Some(item) = m.page_mut(page_id).and_then(|p| p.items.iter_mut().find(|i| i.id == item_id)) {
                item.label = label.to_owned();
            }
        });
    }

    fn set_label_value(&mut self, page_id: &str, item_id: &str, new_val: &str) {
        self.ui.with_menu_mut(|m| {
            if let Some(page) = m.page_mut(page_id)
                && let Some(item) = page.items.iter_mut().find(|i| i.id == item_id)
                && let MenuItemKind::Label { value } = &mut item.kind
            {
                *value = new_val.to_string();
            }
        });
    }
}

fn browser_server_item_id(index: usize) -> String {
    format!("browser_server_{index}")
}

fn parse_browser_server_item_id(item_id: &str) -> Option<usize> {
    item_id.strip_prefix("browser_server_")?.parse::<usize>().ok()
}

fn player_item_id(player_id: u16) -> String {
    format!("player_{player_id}")
}

fn parse_player_item_id(item_id: &str) -> Option<u16> {
    item_id.strip_prefix("player_")?.parse::<u16>().ok()
}

fn is_host_player(session: &SessionSnapshot, player: &RosterPlayer) -> bool {
    if session.is_hosting {
        player.id == session.local_player_id
    } else {
        !session.host_name.is_empty() && player.name.eq_ignore_ascii_case(&session.host_name)
    }
}

/// `" · K 2 / D 1"` while PvP is on or once there is any score with this player, else empty.
fn format_player_score(player_id: u16) -> String {
    let s = crate::sync::combat::score_for(player_id);
    if crate::sync::combat::session_pvp() || s.kills > 0 || s.deaths > 0 {
        format!(" \u{00B7} Убито {} / Смертей {}", s.kills, s.deaths)
    } else {
        String::new()
    }
}

fn format_player_ping(session: &SessionSnapshot, player: &RosterPlayer) -> Option<String> {
    if player.id == session.local_player_id
        && let Some(rtt) = session.rtt_ms
    {
        return Some(format!("{rtt} мс"));
    }
    (player.ping_ms > 0).then(|| format!("{} мс", player.ping_ms))
}

fn format_player_name_tags(player: &RosterPlayer, is_self: bool, is_host: bool) -> String {
    let mut s = player.name.clone();
    if is_self {
        s.push_str(" (вы)");
    }
    if is_host {
        s.push_str(" (ведущий)");
    }
    s
}

/// 1v1 rules offered in "Параметры дуэлей" (host).
const DUEL_KILL_CHOICES: [u8; 8] = [3, 5, 10, 15, 20, 25, 30, 50];
const DUEL_MINUTE_CHOICES: [u16; 10] = [0, 5, 10, 15, 20, 30, 45, 60, 90, 120];
const DUEL_ARENA_CHOICES: [u16; 6] = [40, 60, 80, 100, 150, 200];

/// Index of `v` in `list`, or of the closest value (a hand-edited mp.ini may hold any number).
/// Puts `items` into titled sections: a header row (icon + title) then each listed id, with its
/// icon in front of its label. Ids not listed keep their order at the end; unknown ids are skipped.
fn sectioned(mut items: Vec<MenuItem>, sections: &[(u8, &str, &[(&str, u8)])]) -> Vec<MenuItem> {
    let mut out = Vec::with_capacity(items.len() + sections.len());
    for (icon, title, rows) in sections {
        let start = out.len();
        for (id, row_icon) in *rows {
            if let Some(pos) = items.iter().position(|i| i.id == *id) {
                let mut item = items.remove(pos);
                item.label = format!("{}{}", ic(*row_icon), item.label.trim_start());
                out.push(item);
            }
        }
        if out.len() > start {
            out.insert(start, MenuItem::label(format!("sec_{}", title.to_lowercase().replace(' ', "_")), format!("{}{title}", ic(*icon)), ""));
        }
    }
    out.extend(items);
    out
}

/// The text character that draws UI icon `key` (see `vicelink_mp_ui::icons::ui`).
fn ic(key: u8) -> String {
    vicelink_mp_ui::icons::icon_char(key).to_string()
}

fn closest_index<T: Copy + Into<i32>>(list: &[T], v: T) -> usize {
    let v: i32 = v.into();
    (0..list.len()).min_by_key(|&i| (list[i].into() - v).abs()).unwrap_or(0)
}

fn duel_minutes_label(m: u16) -> String {
    if m == 0 { "Без ограничений".to_owned() } else { format!("{m} мин") }
}

/// One-press chat lines on the Chat page.
const QUICK_MESSAGES: [&str; 8] = [
    "Сюда!",
    "За мной",
    "Подожди меня",
    "Уже в пути",
    "Осторожно!",
    "Подвези меня",
    "Готовы?",
    "Отличная игра!",
];

include!("duo.rs");

fn build_mp_menu(
    config: &MpConfig,
    preview_hud: bool,
    about: &AboutSnapshot,
    host_status: &HostStatusSnapshot,
) -> Menu {
    use vicelink_mp_ui::icons::ui;
    let root=duo_home();
    let search=MenuPage::new("duo_search", "Поиск по меню", vec![
        MenuItem::text_input("duo_search_query", "Поиск", TextInputField::new("Введите название функции", 64)),
        MenuItem::label("search_hint", "Например: карта, броня, транспорт, метки", ""),
    ]).with_wide(true);

    let browser = MenuPage::new(
        "browser",
        "Список серверов",
        vec![
            MenuItem::action("browser_refresh", "Обновить"),
            MenuItem::label("browser_status", "Загрузка", ""),
        ],
    )
    .with_max_visible_rows(12)
    .with_wide(true);

    let mut host=duo_create(&config.duo);
    for i in &mut host.items{
        match i.id.as_str(){
            "d_mode"|"duo_launch"=>i.enabled=!host_status.active,
            "host_status"=>duo_label(i,&host_status.status_line),
            "host_note"=>duo_label(i,&host_status.note_line),
            "host_copy_link"=>i.enabled=host_status.active&&host_status.share_link.is_some(),
            "host_stop"=>i.enabled=host_status.active,
            _=>{}
        }
    }
    let join = MenuPage::new(
        "join",
        "Подключение",
        vec![
            MenuItem::text_input(
                "join_address",
                "Ссылка или адрес",
                TextInputField::new("Вставьте ссылку или IP и порт (Ctrl+V)", 128)
                    .with_value(&config.last_server),
            ),
            MenuItem::text_input(
                "join_password",
                "Пароль",
                TextInputField::new("Если установлен на сервере", vicelink_mp_proto::MAX_PASSWORD_BYTES)
                    .with_value(&config.join_password),
            ),
            MenuItem::action("join_connect", "Подключиться"),
            MenuItem::label("join_status", "Статус", "Готово"),
            MenuItem::submenu("server_browser","Открытые серверы","browser"),
        ],
    )
    .with_wide(true);

    let players = MenuPage::new(
        "players",
        "Игроки",
        vec![MenuItem::label("players_empty", "В игре никого нет", "")],
    )
    .with_max_visible_rows(12)
    .with_wide(true);

    let friends = MenuPage::new(
        "friends",
        "Друзья",
        vec![MenuItem::label("friends_my_code", "Ваш код", crate::friends::code_of(&config.player_name, config.friend_key))],
    )
    .with_max_visible_rows(12)
    .with_wide(true);

    let scoreboard = MenuPage::new(
        "scoreboard",
        "Результаты боёв",
        vec![MenuItem::label("scoreboard_empty", "В игре никого нет", "")],
    )
    .with_max_visible_rows(12)
    .with_wide(true);

    let mut chat_items = vec![MenuItem::text_input(
        "chat_input",
        "Сообщение",
        TextInputField::new("Введите текст и нажмите Enter", crate::chat::MAX_CHAT_INPUT_CHARS),
    )];
    // 0.9.0: two rows instead of one per message — pick with Left/Right, send with Enter.
    chat_items.push(MenuItem::choice(
        "chat_quick",
        "Быстрая фраза",
        QUICK_MESSAGES.iter().map(|m| (*m).to_owned()).collect(),
        0,
    ));
    chat_items.push(MenuItem::action("chat_quick_send", "Отправить фразу"));
    let chat = MenuPage::new("chat", "Чат", chat_items)
    .with_wide(true);

    let player_action = MenuPage::new(
        "player_action",
        "Игрок",
        vec![MenuItem::label("player_action_empty", "Игрок не выбран", "")],
    )
    .with_wide(true);

    let settings = MenuPage::new(
        "settings",
        "Настройки",
        vec![
            MenuItem::text_input(
                "settings_name",
                "Ваше имя",
                TextInputField::new("Введите имя игрока", 32).with_value(&config.player_name),
            ),
            MenuItem::toggle("settings_preview_hud", "Предпросмотр интерфейса", preview_hud),
            MenuItem::toggle("settings_profiler", "Данные производительности", config.profile),
            MenuItem::choice(
                "settings_ui_anchor",
                "Положение меню",
                MenuAnchor::ALL
                    .iter()
                    .map(|a| a.display_name().to_owned())
                    .collect(),
                MenuAnchor::ALL
                    .iter()
                    .position(|&a| a == config.ui_anchor)
                    .unwrap_or(4),
            ),
            MenuItem::action("settings_ui_move", "Переместить меню").with_detail("Стрелки для движения, Enter сохранить, Esc отменить"),
            MenuItem::choice(
                "settings_menu_key",
                "Открыть меню",
                vec![vk_display_name(config.menu_key)],
                0,
            ),
            MenuItem::choice(
                "settings_chat_key",
                "Открыть чат",
                vec![vk_display_name(config.chat_key)],
                0,
            ),
            MenuItem::choice(
                "settings_interact_key",
                "Профиль игрока под прицелом",
                vec![vk_display_name(config.interact_key)],
                0,
            ),
            MenuItem::choice(
                "settings_duel_accept_key",
                "Принять вызов",
                vec![vk_display_name(config.duel_accept_key)],
                0,
            ),
            MenuItem::choice(
                "settings_duel_decline_key",
                "Отклонить вызов",
                vec![vk_display_name(config.duel_decline_key)],
                0,
            ),
            MenuItem::choice("settings_invite_sound", "Звук вызова на дуэль", crate::sound::choice_labels(), usize::from(config.invite_sound)),
            MenuItem::choice(
                "settings_pad_combo",
                "Меню с геймпада",
                PAD_COMBO_CHOICES.iter().map(|(_, l)| (*l).to_owned()).collect(),
                PAD_COMBO_CHOICES
                    .iter()
                    .position(|(c, _)| *c == config.pad_combo)
                    .unwrap_or(0),
            ),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(14);
    let mut profile_controls=duo_extras();
    let mut local=vec![
        MenuItem::submenu("d_storage_go","Сохранение настроек","duo_storage"),
        MenuItem::submenu("d_controls_go","Управление и быстрые клавиши","duo_controls"),
        MenuItem::label("sec_general","Меню и управление",""),
    ];
    let mut network=Vec::new();
    let mut appearance=Vec::new();
    for row in settings.items {
        match row.id.as_str(){
            "settings_name"|"settings_invite_sound"|"settings_duel_accept_key"|"settings_duel_decline_key"|"settings_chat_key"|"settings_interact_key"=>network.push(row),
            "settings_preview_hud"|"settings_ui_anchor"|"settings_ui_move"=>appearance.push(row),
            _=>local.push(row)
        }
    }
    network.append(&mut profile_controls.items);
    network.extend([
            MenuItem::toggle(
                "settings_voice",
                format!("Голосовой чат ({})", crate::config::vk_display_name(config.voice_key)),
                config.voice,
            ),
            MenuItem::toggle(
                "settings_voice_toggle",
                "  Переключать микрофон нажатием",
                config.voice_toggle,
            ),
    ]);
    profile_controls=MenuPage::new("duo_extras","Сетевой профиль",network).with_wide(true);
    local.push(MenuItem::submenu("about","О моде","about"));
    let settings=MenuPage::new("settings","Настройки",local).with_wide(true);
    let mut key_config=config.clone();
    let mut bind_rows=vec![MenuItem::label("sec_bind_nav","Навигация","")];
    for t in BindTarget::ALL.into_iter().filter(|t|t.is_extra()) {
        if t==BindTarget::VoiceKey { bind_rows.push(MenuItem::label("sec_bind_online","Связь и игроки","")); }
        if t==BindTarget::Shortcut(0) { bind_rows.push(MenuItem::label("sec_bind_actions","Быстрые действия","")); }
        bind_rows.push(MenuItem::choice(t.row(),t.label(),vec![vk_display_name(*t.slot(&mut key_config))],0));
    }
    bind_rows.push(MenuItem::label("bind_recovery","Аварийный выход","Esc / Ctrl+F2"));
    let controls=MenuPage::new("duo_controls","Управление",bind_rows).with_wide(true).with_max_visible_rows(12);
    let mut interface=duo_interface(&config.duo);
    interface.items.insert(0, MenuItem::label("sec_display", "Расположение и просмотр", ""));
    interface.items.splice(1..1, appearance);
    interface.select_first_selectable();
    // Session permissions, visible to the host before or during a session.
    let host_settings = MenuPage::new(
        "host_settings",
        "Правила игры",
        vec![
            MenuItem::toggle("settings_pvp", "Урон между игроками", config.pvp),
            MenuItem::toggle("settings_npc_sync", "Общие прохожие со следующей игры", config.npc_sync),
            MenuItem::submenu("duel_settings", "Параметры дуэлей", "duel_settings"),
            MenuItem::text_input(
                "settings_password",
                "Пароль при следующем запуске",
                TextInputField::new("Пароль для закрытой игры", vicelink_mp_proto::MAX_PASSWORD_BYTES)
                    .with_value(&config.server_password),
            ),
            MenuItem::toggle("settings_tunnel", "Туннель Cloudflare", config.use_tunnel),
            MenuItem::text_input(
                "settings_port",
                "Порт сервера",
                TextInputField::new("27460", 5).with_value(config.server_port.to_string()),
            ),
        ],
    );
    let host_settings = MenuPage::new(
        host_settings.id.clone(),
        "Правила игры",
        sectioned(
            host_settings.items,
            &[
                (ui::RACING, "Бои", &[("settings_pvp", ui::HEALTH), ("duel_settings", ui::RACING)]),
                (
                    ui::MAP,
                    "Мир",
                    &[
                        ("settings_npc_sync", ui::GANGS),
                    ],
                ),
                (
                    ui::SHIELD,
                    "Ваш сервер",
                    &[
                        ("settings_password", ui::LOCK),
                        ("settings_tunnel", ui::SHIELD),
                        ("settings_port", ui::SETTINGS),
                    ],
                ),
            ],
        ),
    )
    .with_wide(true)
    .with_max_visible_rows(14);

    // 0.9.0: no technical rows (paths, hook owner, position); those stay in the log.
    let _ = about;
    let about_page = MenuPage::new(
        "about",
        "О моде",
        vec![
            MenuItem::label("about_version", "Версия", MpMenuController::version_badge()),
            MenuItem::label("about_duo", "Разделы", "F11 или Ctrl+F2"),
            MenuItem::label("about_what", "Основа", "Vice Link от NextMP"),
            MenuItem::label("about_host", "Своя игра", "Онлайн · Создать игру"),
            MenuItem::label("about_help", "Журнал", "mods\\ViceLink\\ViceLink.log"),
            // Required credit (LICENSE-ATTRIBUTION.md, GPL-3.0 7(b)/(c)); Vice Link is a modified version.
            MenuItem::label("about_mod", "Vice Link", "Доработка GotTwoApples MP"),
            MenuItem::label("about_credit", "Авторы", "TideOPL и соавторы GotTwoApples"),
            MenuItem::label("about_credit_original","Based on GotTwoApples by TideOPL and contributors:",""),
            MenuItem::label("about_credit_url", "https://github.com/TideOPL/GotTwoApples",""),
        ],
    )
    .with_wide(true);

    let profile = MenuPage::new("profile", "Профиль", vec![MenuItem::label("prof_character", "Персонаж", "")])
        .with_max_visible_rows(12)
        .with_wide(true);
    let character = MenuPage::new("character", "Выбор персонажа", vec![MenuItem::label("pick_info", "", "")])
        .with_max_visible_rows(14)
        .with_wide(true);

    let account = MenuPage::new("account", "Аккаунт", vec![MenuItem::label("account_status", "Fluxer", "Вы не вошли")])
        .with_wide(true);

    let duel_settings = MenuPage::new(
        "duel_settings",
        "Параметры дуэлей",
        vec![
            MenuItem::choice(
                "duel_first_to",
                "Убийств до победы",
                DUEL_KILL_CHOICES.iter().map(|k| format!("До {k}")).collect(),
                closest_index(&DUEL_KILL_CHOICES, config.duel_first_to),
            ),
            MenuItem::choice(
                "duel_minutes",
                "Ограничение времени",
                DUEL_MINUTE_CHOICES.iter().map(|&m| duel_minutes_label(m)).collect(),
                closest_index(&DUEL_MINUTE_CHOICES, config.duel_minutes),
            ),
            MenuItem::choice(
                "duel_arena",
                "Размер арены",
                DUEL_ARENA_CHOICES.iter().map(|a| format!("{a} м")).collect(),
                closest_index(&DUEL_ARENA_CHOICES, config.duel_arena_m),
            ),
            MenuItem::choice(
                "duel_weapons",
                "Снаряжение",
                vec!["Своё".into(), "Набор для дуэли (останется у вас)".into()],
                usize::from(!config.duel_own_weapons),
            ),
            MenuItem::label("duel_rules_note", "Когда время выйдет", "Победа по счёту, при равенстве ничья"),
        ],
    )
    .with_wide(true);

    Menu::new(vec![
        root,
        search,
        MenuPage::new("duo_deck","Command Deck",vec![MenuItem::label("deck_load","Быстрый доступ","")]).with_wide(true).with_max_visible_rows(12),
        garage_catalog_page(),garage_categories_page(),garage_options_page(&config.duo),
        profile_controls,duo_solo(),duo_cheats(&config.duo),duo_health(),duo_team(),duo_signals(config),duo_storage(&config.duo),duo_service(),interface,duo_garage(&config.duo),duo_routes(&config.duo),duo_meter_style(&config.duo),duo_page(),duo_speed_page(&config.duo),duo_world_page(&config.duo),duo_time_page(&config.duo),duo_sky_page(&config.duo),duo_city_page(&config.duo),duo_story_page(&config.duo),duo_hero_page(config),
        profile,
        account,
        character,
        browser,
        host,
        host_settings,
        duel_settings,
        join,
        players,
        scoreboard,
        friends,
        player_action,
        chat,
        settings,
        controls,
        about_page,
    ])
    .with_placement(config.menu_placement())
}

include!("deck.rs");

#[cfg(test)]
mod tests {

    #[test]
    fn duo_search_links_original_pages_and_keeps_navigation_on_reopen() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);
        select_row(&mut ctrl, "search");
        ctrl.handle_event(InputEvent::Select);
        ctrl.update_duo_search("броня");
        let search = ctrl.ui.menu.page("duo_search").unwrap();
        assert!(search.items.iter().any(|i| i.id == "search_duo_health"));
        assert!(search.items.iter().skip(1).all(|i| matches!(i.kind, MenuItemKind::Submenu { .. })));
        select_row(&mut ctrl, "search_duo_health");
        ctrl.handle_event(InputEvent::Select);
        select_row(&mut ctrl, "d_vest");
        ctrl.handle_event(InputEvent::ToggleOpen);
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert_eq!(ctrl.ui.menu.current_page_id(), "duo_health");
        assert_eq!(ctrl.ui.menu.current_page().unwrap().selected_item().unwrap().id, "d_vest");
    }

    #[test]
    fn duo_appearance_controls_have_one_owner() {
        let ctrl = test_controller();
        for id in ["settings_preview_hud", "settings_ui_move", "settings_ui_anchor"] {
            assert!(ctrl.ui.menu.page("duo_interface").unwrap().items.iter().any(|i| i.id == id));
            assert!(!ctrl.ui.menu.page("settings").unwrap().items.iter().any(|i| i.id == id));
        }
    }

    #[test]
    fn sections_put_a_header_then_their_rows_and_keep_the_rest_in_order() {
        let items = vec![MenuItem::action("a", "A"), MenuItem::action("b", "  B"), MenuItem::action("c", "C")];
        let out = sectioned(items, &[(1, "First Part", &[("b", 2), ("missing", 3)]), (4, "Empty", &[("nope", 5)])]);
        let ids: Vec<&str> = out.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["sec_first_part", "b", "a", "c"], "no header for a section with no rows");
        assert_eq!(out[1].label, format!("{}B", ic(2)), "icon in front, old indent dropped");
        assert!(!out[0].is_selectable());
    }

    /// Puts the cursor on row `id` of the open page (pages are grouped now, so no Down counting).
    fn select_row(ctrl: &mut MpMenuController, id: &str) {
        let page = ctrl.ui.menu.current_page_mut().expect("a page is open");
        page.selected = page.items.iter().position(|i| i.id == id).expect("row on this page");
    }

    use super::*;
    use crate::host::DIRECT_HOST_NOTE;
    use vicelink_mp_ui::{FontAtlas, build_layout};

    fn test_controller_with_tunnel(use_tunnel: bool) -> MpMenuController {
        let mut cfg = MpConfig::default();
        cfg.player_name = "Tide".into();
        cfg.use_tunnel = use_tunnel;
        let about = AboutSnapshot {
            load_path: r"G:\GTA 6 Xbox\LarpCity\mods\GotTwoApplesMP.dll".into(),
            our_menu_detected: true,
            hookhub_owner: "dxgi.dll (Menu)".into(),
            player_pos: Some([120.5, -340.2, 18.0]),
        };
        MpMenuController::new(cfg, about)
    }

    #[test]
    fn keybinds_rebind_swap_cancel_and_controller_combo() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("settings"));
        let keys_page=|id:&str|if matches!(id,"settings_menu_key"|"settings_pad_combo"){"settings"}else{"duo_extras"};
        let select_row = |ctrl: &mut MpMenuController, id: &str| {
            if ctrl.ui.menu.current_page_id()!=keys_page(id){
               ctrl.ui.menu.pop_page();assert!(ctrl.ui.menu.push_page(keys_page(id)));
            }
            ctrl.ui.with_menu_mut(|m| {
                let page = m.page_mut(keys_page(id)).unwrap();
                page.selected = page.items.iter().position(|i| i.id == id).unwrap();
            });
        };
        let row_text = |ctrl: &MpMenuController, id: &str| {
            ctrl.ui
                .menu
                .page(keys_page(id))
                .unwrap()
                .items
                .iter()
                .find(|i| i.id == id)
                .unwrap()
                .right_text()
                .unwrap_or_default()
        };
        assert_eq!(row_text(&ctrl, "settings_menu_key"), "F11");
        assert_eq!(row_text(&ctrl, "settings_chat_key"), "]");

        // Menu key -> F3.
        select_row(&mut ctrl, "settings_menu_key");
        ctrl.handle_event(InputEvent::Select);
        assert!(ctrl.is_binding());
        assert_eq!(row_text(&ctrl, "settings_menu_key"), PRESS_A_KEY);
        let fx = ctrl.finish_binding(Some(0x72));
        assert!(fx.save_config && fx.keybinds_changed);
        assert!(!ctrl.is_binding());
        assert_eq!(ctrl.config.menu_key, 0x72);
        assert_eq!(row_text(&ctrl, "settings_menu_key"), "F3");

        // Chat key -> F3 swaps: chat F3, menu gets the old chat key.
        select_row(&mut ctrl, "settings_chat_key");
        ctrl.handle_event(InputEvent::Select);
        ctrl.finish_binding(Some(0x72));
        assert_eq!((ctrl.config.chat_key, ctrl.config.menu_key), (0x72, 0xDD));

        // The 1v1 keys bind the same way, and swap with any other row.
        select_row(&mut ctrl, "settings_duel_accept_key");
        ctrl.handle_event(InputEvent::Select);
        assert_eq!(row_text(&ctrl, "settings_duel_accept_key"), PRESS_A_KEY);
        ctrl.finish_binding(Some(0x72));
        assert_eq!((ctrl.config.duel_accept_key, ctrl.config.chat_key), (0x72, 0x59), "chat took Y");
        assert_eq!(row_text(&ctrl, "settings_chat_key"), "Y");
        select_row(&mut ctrl, "settings_chat_key");
        ctrl.handle_event(InputEvent::Select);
        ctrl.finish_binding(Some(0x72));
        assert_eq!((ctrl.config.chat_key, ctrl.config.duel_accept_key), (0x72, 0x59));

        // Cancel keeps it.
        ctrl.handle_event(InputEvent::Select);
        let fx = ctrl.finish_binding(None);
        assert!(!fx.save_config);
        assert_eq!(ctrl.config.chat_key, 0x72);
        assert_eq!(row_text(&ctrl, "settings_chat_key"), "F3");

        // Controller combo cycles to LB + D-pad Right.
        select_row(&mut ctrl, "settings_pad_combo");
        let fx = ctrl.handle_event(InputEvent::Select);
        assert!(fx.keybinds_changed && fx.save_config);
        assert_eq!(ctrl.config.pad_combo, PadCombo::LbDpadRight);

        assert!(!crate::input::is_bindable_vk(0x1B) && !crate::input::is_bindable_vk(0x0D));
        assert!(crate::input::is_bindable_vk(0xDD) && crate::input::is_bindable_vk(0x54));
    }

    #[test]
    fn chat_key_opens_box_enter_sends_and_closes_esc_cancels() {
        let mut ctrl = test_controller();
        assert!(!ctrl.open_chat(), "no chat box outside a session");

        let connected = SessionSnapshot {
            state: SessionState::Connected,
            local_player_id: 1,
            local_player_name: "Tide".into(),
            host_name: "Tide".into(),
            max_players: 8,
            player_count: 1,
            ..SessionSnapshot::default()
        };
        ctrl.sync_session(&connected, &HostStatusSnapshot::idle(true), None);
        assert!(ctrl.ui.menu.page("duo_team").unwrap().items.iter().any(|i| i.id=="chat" && i.enabled));

        assert!(ctrl.open_chat());
        assert!(ctrl.ui.menu.is_open());
        assert_eq!(ctrl.ui.menu.current_page_id(), "chat");
        assert!(ctrl.ui.is_typing_text());

        for ch in "hi all".chars() {
            ctrl.handle_event(InputEvent::Char(ch));
        }
        let fx = ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, Some(MenuSessionAction::SendChat("hi all".into())));
        assert!(!ctrl.ui.menu.is_open(), "quick chat closes after sending");
        assert_eq!(ctrl.ui.menu.current_page_id(), "root");

        // Esc cancels without sending and closes too; the box is empty next time.
        assert!(ctrl.open_chat());
        ctrl.handle_event(InputEvent::Char('x'));
        let fx = ctrl.handle_event(InputEvent::Back);
        assert_eq!(fx.session_action, None);
        assert!(!ctrl.ui.menu.is_open());
        assert!(ctrl.open_chat());
        assert_eq!(ctrl.read_text_field("chat", "chat_input").as_deref(), Some(""));
        let fx = ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, None, "empty message is not sent");

        // Quick message: pick the second one with Right, then Send (menu opened normally).
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("chat"));
        assert_eq!(ctrl.ui.menu.page("chat").unwrap().items.len(), 3, "chat page is the box + 2 quick rows");
        select_row(&mut ctrl, "chat_quick");
        ctrl.handle_event(InputEvent::Right);
        select_row(&mut ctrl, "chat_quick_send");
        let fx = ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, Some(MenuSessionAction::SendChat(QUICK_MESSAGES[1].into())));
    }

    fn test_controller() -> MpMenuController {
        test_controller_with_tunnel(MpConfig::default().use_tunnel)
    }

    #[test]
    fn hud_is_invisible_when_closed_and_shows_version_or_preview_correctly() {
        let mut ctrl = test_controller();

        // Initially closed and Preview HUD off -> strictly invisible (0 quads).
        assert!(!ctrl.ui.is_visible());
        assert!(ctrl.ui.hud.is_empty());

        // Open menu -> bottom-right shows "DUO 2.5 RU · Vice Link 0.17.1", top-left stays empty.
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.is_open());
        assert_eq!(ctrl.ui.hud.top_left, "");
        assert_eq!(ctrl.ui.hud.bottom_right, "DUO 2.5 RU · Vice Link 0.17.1");

        // Navigate to Interface -> Preview HUD -> turn On.
        select_row(&mut ctrl, "interface");
        ctrl.handle_event(InputEvent::Select);
        assert_eq!(ctrl.ui.menu.current_page_id(), "duo_interface");

        select_row(&mut ctrl, "settings_preview_hud");
        ctrl.handle_event(InputEvent::Select);
        assert!(ctrl.preview_hud);
        assert_eq!(ctrl.ui.hud.top_left, "— мс · 1/8 · Ведущий Tide");
        assert_eq!(ctrl.ui.hud.bottom_right, "DUO 2.5 RU · Vice Link 0.17.1");

        // Close menu -> Preview HUD stays visible with both corners.
        let fx = ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(fx.menu_closed);
        assert!(!ctrl.ui.menu.is_open());
        assert!(ctrl.ui.is_visible());
        assert_eq!(ctrl.ui.hud.top_left, "— мс · 1/8 · Ведущий Tide");
        assert_eq!(ctrl.ui.hud.bottom_right, "DUO 2.5 RU · Vice Link 0.17.1");

        // Verify layout renders the em-dash and middle dot without falling back to '?'; with the
        // menu closed the only shapes are the status pill's shadow, fill and outline (0.15.0).
        let atlas = FontAtlas::builtin();
        assert!(atlas
            .glyph_in_tier(vicelink_mp_ui::FontTier::Small, '—')
            .is_some());
        let layout = build_layout(&ctrl.ui, &atlas, 1920, 1080);
        assert!(!layout.quads.is_empty());
        assert_eq!(layout.quads.iter().filter(|q| !q.is_shadowed_text()).count(), 3);
    }

    #[test]
    fn duel_settings_default_save_and_reach_the_server_while_hosting() {
        let mut ctrl = test_controller();
        let page = ctrl.ui.menu.page("duel_settings").expect("duel settings page");
        let shown = |id: &str| match &page.items.iter().find(|i| i.id == id).unwrap().kind {
            MenuItemKind::Choice { options, selected } => options[*selected].clone(),
            _ => unreachable!(),
        };
        assert_eq!((shown("duel_first_to").as_str(), shown("duel_minutes").as_str(), shown("duel_arena").as_str()), ("До 10", "30 мин", "60 м"));
        assert_eq!(closest_index(&DUEL_KILL_CHOICES, 12u8), 2, "a hand-edited 12 shows as 10");
        // Not hosting: saved for next time, nothing sent.
        let mut fx = MenuSideEffects::default();
        ctrl.apply_action(UiAction::ChoiceChanged { id: "duel_minutes".into(), index: 0, value: String::new() }, &mut fx);
        assert!(fx.save_config && fx.session_action.is_none());
        assert_eq!(ctrl.config.duel_minutes, 0);
        // Hosting: the server hears the new rules.
        ctrl.session.is_hosting = true;
        ctrl.session.state = SessionState::Connected;
        let mut fx = MenuSideEffects::default();
        ctrl.apply_action(UiAction::ChoiceChanged { id: "duel_first_to".into(), index: 1, value: String::new() }, &mut fx);
        assert!(matches!(fx.session_action, Some(MenuSessionAction::SendChat(ref t)) if t == "/duelrules 5 0 60 own"));
        let mut fx = MenuSideEffects::default();
        ctrl.apply_action(UiAction::ChoiceChanged { id: "duel_weapons".into(), index: 1, value: String::new() }, &mut fx);
        assert!(!ctrl.config.duel_own_weapons);
        assert!(matches!(fx.session_action, Some(MenuSessionAction::SendChat(ref t)) if t == "/duelrules 5 0 60 set"));
    }

    #[test]
    fn update_notice_shows_cancels_and_rejoins_only_after_the_restart() {
        let mut ctrl = test_controller();
        ctrl.config.last_server = "203.0.113.5:27460".into();
        crate::toasts::set_update_notice(60, "New version".into());
        ctrl.hud_clock_tick();
        assert_eq!(ctrl.server_notice.as_ref().map(|n| n.reason.as_str()), Some("New version"));
        assert_eq!(ctrl.take_rejoin(false), None, "no rejoin while counting down");
        crate::toasts::set_update_notice(0, String::new());
        ctrl.hud_clock_tick();
        assert!(ctrl.server_notice.is_none(), "cancel clears the banner");
        // The count is over: rejoin the last server, at most every 5 s, never as the host.
        ctrl.server_notice = Some(vicelink_mp_ui::ServerNotice { title: "Обновление сервера".into(), reason: "x".into(), starts_at_ms: 0, ends_at_ms: 0 });
        assert_eq!(ctrl.take_rejoin(true), None);
        assert_eq!(ctrl.take_rejoin(false).as_deref(), Some("203.0.113.5:27460"));
        assert_eq!(ctrl.take_rejoin(false), None);
    }

    #[test]
    fn connected_hud_shows_live_rtt_players_host_notice_and_leave_item() {
        let mut ctrl = test_controller();
        assert!(!ctrl.ui.is_visible());

        // Not connected -> no Leave item on Online page.
        assert!(
            !ctrl
                .ui
                .menu
                .page("duo")
                .unwrap()
                .items
                .iter()
                .any(|i| i.id == "leave" && i.enabled)
        );

        let connected_snap = SessionSnapshot {
            state: SessionState::Connected,
            local_player_id: 1,
            local_player_name: "Tide".into(),
            server_name: "Tide's game".into(),
            host_name: "Tide".into(),
            max_players: 8,
            player_count: 3,
            rtt_ms: Some(46),
            clock_offset_ms: 0,
            is_hosting: true,
            target_display: "127.0.0.1:27460".into(),
            roster: vec![],
        };
        let host_snap = HostStatusSnapshot {
            active: true,
            use_tunnel: true,
            port: 27460,
            status_line: "Hosting · share link: https://vice-demo.trycloudflare.com".into(),
            note_line: "Public IP hidden via Cloudflare Tunnel".into(),
            share_link: Some("https://vice-demo.trycloudflare.com".into()),
            browser_line: None,
        };

        ctrl.sync_session(&connected_snap, &host_snap, None);
        // Live HUD is always shown while connected, even when menu is closed.
        assert!(ctrl.ui.is_visible());
        assert_eq!(ctrl.ui.hud.top_left, "46 мс · 3/8 · Ведущий Tide");
        assert_eq!(ctrl.ui.hud.bottom_right, "DUO 2.5 RU · Vice Link 0.17.1");

        // With presence notice active.
        ctrl.sync_session(&connected_snap, &host_snap, Some("Alex вошёл в игру"));
        assert_eq!(ctrl.ui.hud.top_left, "46 мс · 3/8 · Ведущий Tide · Alex вошёл в игру");

        // Leave item is visible on Online page while connected.
        assert!(
            ctrl.ui
                .menu
                .page("duo")
                .unwrap()
                .items
                .iter()
                .any(|i| i.id == "leave" && i.enabled)
        );

        // Open menu -> trigger Leave -> emits MenuSessionAction::Leave.
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("duo"));
        let leave_idx = ctrl
            .ui
            .menu
            .page("duo")
            .unwrap()
            .items
            .iter()
            .position(|i| i.id == "leave" && i.enabled)
            .expect("leave item on Online page while connected");
        ctrl.ui.menu.page_mut("duo").unwrap().selected = leave_idx;
        let fx = ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, Some(MenuSessionAction::Leave));

        // Disconnect returns to Gate 1 behavior (empty HUD when menu closed and preview off).
        ctrl.handle_event(InputEvent::ToggleOpen); // close menu
        ctrl.sync_session(
            &SessionSnapshot::default(),
            &HostStatusSnapshot::idle(false),
            None,
        );
        assert!(!ctrl.ui.is_visible());
        assert!(
            !ctrl
                .ui
                .menu
                .page("duo")
                .unwrap()
                .items
                .iter()
                .any(|i| i.id == "leave" && i.enabled)
        );
    }

    #[test]
    fn private_creation_has_no_public_or_duplicate_world_controls(){
        let ctrl=test_controller();let rules=ctrl.ui.menu.page("host_settings").unwrap();
        assert!(rules.items.iter().any(|i|i.id=="settings_tunnel"));
        for removed in ["host_time","host_next_weather","host_freeze_time","settings_empty_world","settings_light_world","settings_public","settings_max_players","settings_voice"] {
            assert!(!rules.items.iter().any(|i|i.id==removed));
        }
    }

    #[test]
    fn join_paste_submit_connect_and_profiler_toggle_work() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("join"));

        // Direct Ctrl+V paste while join_address is highlighted saves `last_server`.
        let fx_paste = ctrl.handle_event(InputEvent::Paste(
            "  https://vice-demo.trycloudflare.com\r\n".into(),
        ));
        assert!(fx_paste.save_config);
        assert_eq!(ctrl.config.last_server, "https://vice-demo.trycloudflare.com");

        // Move past Password to Connect and trigger -> emits Join action.
        ctrl.handle_event(InputEvent::Down);
        ctrl.handle_event(InputEvent::Down);
        let fx_conn = ctrl.handle_event(InputEvent::Select);
        assert_eq!(
            fx_conn.session_action,
            Some(MenuSessionAction::Join(
                "https://vice-demo.trycloudflare.com".into()
            ))
        );

        // Toggle Profiler in Settings -> emits profiler_changed = Some(true) + save_config.
        ctrl.handle_event(InputEvent::Back); // back to root
        assert!(ctrl.ui.menu.push_page("settings"));
        select_row(&mut ctrl, "settings_profiler");
        let fx_prof = ctrl.handle_event(InputEvent::Select);
        assert!(fx_prof.save_config);
        assert_eq!(fx_prof.profiler_changed, Some(true));
        assert!(ctrl.config.profile);
    }

    #[test]
    fn about_page_displays_version_path_menu_status_owner_and_player_pos() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("about"));

        ctrl.update_about(AboutSnapshot {
            load_path: r"C:\LarpCity\mods\GotTwoApplesMP.dll".into(),
            our_menu_detected: false,
            hookhub_owner: "GotTwoApplesMP (Standalone)".into(),
            player_pos: Some([10.25, 20.5, 30.75]),
        });

        let page = ctrl.ui.menu.page("about").expect("about page");
        let val = |id: &str| {
            page.items
                .iter()
                .find(|i| i.id == id)
                .and_then(MenuItem::right_text)
        };
        assert_eq!(val("about_version").as_deref(), Some("DUO 2.5 RU · Vice Link 0.17.1"));
        // Technical rows (load path, hook owner, position) are not shown to players any more.
        for gone in ["about_load_path", "about_menu_detected", "about_hub_owner", "about_player_pos"] {
            assert!(val(gone).is_none(), "{gone} still on the About page");
        }
        assert!(val("about_credit").is_some(), "the required credit line must stay");
    }

    #[test]
    fn host_page_actions_direct_note_and_player_name_live_hud_update() {
        let mut ctrl = test_controller_with_tunnel(false);
        ctrl.handle_event(InputEvent::ToggleOpen);

        // Server Browser opens with Refresh on top and requests a background fetch.
        assert!(ctrl.ui.menu.push_page("join"));
        select_row(&mut ctrl,"server_browser");
        let fx_browser = ctrl.handle_event(InputEvent::Select);
        assert!(fx_browser.refresh_browser);
        assert_eq!(ctrl.ui.menu.current_page_id(), "browser");
        assert_eq!(
            ctrl.ui.menu.current_page().unwrap().items[0].label,
            "Обновить"
        );
        assert_eq!(
            ctrl.ui.menu.current_page().unwrap().items[1].label,
            "Загрузка"
        );
        ctrl.handle_event(InputEvent::Back);

        // Host page: Start Hosting action + direct UPnP note when tunnel is off.
        ctrl.ui.menu.pop_page();
        select_row(&mut ctrl,"host");
        ctrl.handle_event(InputEvent::Select);
        assert_eq!(ctrl.ui.menu.current_page_id(), "duo");
        select_row(&mut ctrl,"duo_host");
        ctrl.handle_event(InputEvent::Select);
        assert_eq!(ctrl.ui.menu.current_page_id(), "host");
        let host_page = ctrl.ui.menu.current_page().unwrap();
        assert_eq!(host_page.items[0].id, "d_mode");
        assert_eq!(
            host_page
                .items
                .iter()
                .find(|i| i.id == "host_note")
                .and_then(MenuItem::right_text)
                .as_deref(),
            Some(DIRECT_HOST_NOTE)
        );
        ctrl.config.server_password="test".into();select_row(&mut ctrl,"duo_launch");
        let fx_host = ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx_host.session_action, Some(MenuSessionAction::StartHosting));
        ctrl.handle_event(InputEvent::Back);

        // Settings -> enable Preview HUD, then edit Player Name -> HUD updates immediately.
        assert!(ctrl.ui.menu.push_page("duo_extras"));
        ctrl.preview_hud = true;
        ctrl.refresh_hud();
        assert_eq!(ctrl.ui.hud.top_left, "— мс · 1/8 · Ведущий Tide");

        // Selected item 0 is settings_name.
        ctrl.handle_event(InputEvent::Select); // begin edit
        assert!(ctrl.ui.is_typing_text());
        for _ in 0..4 {
            ctrl.handle_event(InputEvent::Backspace);
        }
        for ch in "Lucia".chars() {
            ctrl.handle_event(InputEvent::Char(ch));
        }
        let fx = ctrl.handle_event(InputEvent::Select);
        assert!(fx.save_config);
        assert_eq!(ctrl.config.player_name, "Lucia");
        assert_eq!(ctrl.ui.hud.top_left, "— мс · 1/8 · Ведущий Lucia");
    }

    #[test]
    fn personal_profile_controls_are_available_to_both_peers(){
        let ctrl=test_controller();let profile=ctrl.ui.menu.page("duo_extras").unwrap();
        for row in ["settings_name","settings_voice","settings_voice_toggle","settings_chat_key"] {
            assert!(profile.items.iter().any(|i|i.id==row));
            assert!(!ctrl.ui.menu.page("settings").unwrap().items.iter().any(|i|i.id==row));
        }
    }

    #[test]
    fn stable_groups_and_players_pops_on_kick() {
        let mut ctrl = test_controller();
        let root_ids = |c: &MpMenuController| -> Vec<String> {
            c.ui.menu
                .page("root")
                .unwrap()
                .items
                .iter()
                .map(|i| i.id.clone())
                .collect()
        };

        // Idle -> Players hidden.
        assert_eq!(
            root_ids(&ctrl),
            vec!["host","profile","garage","routes","interface","settings","search"]
        );

        // Connecting -> Players still hidden.
        let connecting = SessionSnapshot {
            state: SessionState::Connecting {
                target: "127.0.0.1:27460".into(),
            },
            ..SessionSnapshot::default()
        };
        ctrl.sync_session(&connecting, &HostStatusSnapshot::idle(true), None);
        assert!(!root_ids(&ctrl).iter().any(|id| id == "players"));

        // Connected -> Players visible strictly between Join and Settings.
        let connected = SessionSnapshot {
            state: SessionState::Connected,
            local_player_id: 2,
            local_player_name: "Alex".into(),
            server_name: "Tide's game".into(),
            host_name: "Tide".into(),
            max_players: 8,
            player_count: 2,
            rtt_ms: Some(38),
            clock_offset_ms: 0,
            is_hosting: false,
            target_display: "127.0.0.1:27460".into(),
            roster: vec![
                RosterPlayer {
                    id: 1,
                    name: "Tide".into(),
                    ping_ms: 12,
                },
                RosterPlayer {
                    id: 2,
                    name: "Alex".into(),
                    ping_ms: 38,
                },
            ],
        };
        ctrl.sync_session(&connected, &HostStatusSnapshot::idle(true), None);
        assert_eq!(
            root_ids(&ctrl),
            vec!["host","profile","garage","routes","interface","settings","search"]
        );

        // Navigate into Players page, then simulate getting kicked by the host.
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("players"));
        assert_eq!(ctrl.ui.menu.current_page_id(), "players");

        let kicked = SessionSnapshot {
            state: SessionState::Disconnected {
                reason: KICKED_BY_HOST_REASON.into(),
            },
            ..SessionSnapshot::default()
        };
        ctrl.sync_session(
            &kicked,
            &HostStatusSnapshot::idle(true),
            Some(KICKED_BY_HOST_REASON),
        );

        // Leave and Players are disabled. The root order stays fixed.
        assert_eq!(
            root_ids(&ctrl),
            vec!["host","profile","garage","routes","interface","settings","search"]
        );
        assert_eq!(ctrl.ui.menu.current_page_id(), "root");

        // Join status and HUD notice both show the exact kick reason.
        let join_status = ctrl
            .ui
            .menu
            .page("join")
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "join_status")
            .and_then(MenuItem::right_text);
        assert_eq!(join_status.as_deref(), Some(KICKED_BY_HOST_REASON));
        assert_eq!(ctrl.ui.hud.top_left, KICKED_BY_HOST_REASON);

        // Closing menu while HUD notice is still active keeps the kick notice visible on HUD.
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.is_visible());
        assert_eq!(ctrl.ui.hud.top_left, KICKED_BY_HOST_REASON);

        // Once the HUD notice expires, HUD clears cleanly back to invisible (0 quads).
        ctrl.sync_session(&kicked, &HostStatusSnapshot::idle(true), None);
        assert!(!ctrl.ui.is_visible());
    }

    #[test]
    fn players_page_host_can_kick_others_not_self_and_non_host_is_read_only() {
        // 1. Host view: self marked (you) (host) & non-selectable, others offer Kick.
        let mut host_ctrl = test_controller();
        let host_snap = HostStatusSnapshot {
            active: true,
            use_tunnel: false,
            port: 27460,
            status_line: "Hosting on 127.0.0.1:27460".into(),
            note_line: DIRECT_HOST_NOTE.into(),
            share_link: Some("127.0.0.1:27460".into()),
            browser_line: None,
        };
        let mut host_session = SessionSnapshot {
            state: SessionState::Connected,
            local_player_id: 1,
            local_player_name: "Tide".into(),
            server_name: "Tide's game".into(),
            host_name: "Tide".into(),
            max_players: 8,
            player_count: 3,
            rtt_ms: Some(1),
            clock_offset_ms: 0,
            is_hosting: true,
            target_display: "127.0.0.1:27460".into(),
            roster: vec![
                RosterPlayer {
                    id: 1,
                    name: "Tide".into(),
                    ping_ms: 1,
                },
                RosterPlayer {
                    id: 2,
                    name: "Alex".into(),
                    ping_ms: 46,
                },
                RosterPlayer {
                    id: 3,
                    name: "Bob".into(),
                    ping_ms: 0,
                },
            ],
        };
        host_ctrl.sync_session(&host_session, &host_snap, None);

        // Open menu and navigate to Players via root submenu.
        host_ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(host_ctrl.ui.menu.push_page("duo_team"));
        select_row(&mut host_ctrl,"players");
        host_ctrl.handle_event(InputEvent::Select);
        assert_eq!(host_ctrl.ui.menu.current_page_id(), "players");

        let players_page = host_ctrl.ui.menu.page("players").unwrap();
        assert_eq!(players_page.items.len(), 3);
        assert_eq!(players_page.items[0].label, "Tide (вы) (ведущий) · 1 мс");
        assert!(
            !players_page.items[0].is_selectable(),
            "host must not be able to select/kick themselves"
        );
        assert_eq!(players_page.items[1].label, "Alex · 46 мс");
        assert!(players_page.items[1].is_selectable());
        assert_eq!(players_page.items[2].label, "Bob");
        assert!(players_page.items[2].is_selectable());
        // Initial cursor skips non-selectable self and lands on Alex (index 1).
        assert_eq!(players_page.selected, 1);

        // Move to Bob (index 2) and ensure a ping-only roster refresh preserves selection on Bob.
        host_ctrl.handle_event(InputEvent::Down);
        assert_eq!(host_ctrl.ui.menu.page("players").unwrap().selected, 2);
        host_session.roster[2].ping_ms = 64;
        host_ctrl.sync_session(&host_session, &host_snap, None);
        assert_eq!(host_ctrl.ui.menu.page("players").unwrap().selected, 2);
        assert_eq!(
            host_ctrl.ui.menu.page("players").unwrap().items[2].label,
            "Bob · 64 ms"
        );

        // Identical snapshot does not rebuild UI or bump generation.
        let gen_before = host_ctrl.ui.generation();
        host_ctrl.sync_session(&host_session, &host_snap, None);
        assert_eq!(host_ctrl.ui.generation(), gen_before);

        // Select Bob -> opens player_action page titled "Bob" offering "Исключить".
        host_ctrl.handle_event(InputEvent::Select);
        assert_eq!(host_ctrl.ui.menu.current_page_id(), "player_action");
        let action_page = host_ctrl.ui.menu.page("player_action").unwrap();
        assert_eq!(action_page.title, "Bob");
        assert_eq!(action_page.selected_item().unwrap().id, "player_kick");
        assert_eq!(action_page.selected_item().unwrap().label, "Исключить");

        // Trigger Kick -> emits KickPlayer(3, "Bob") and returns to Players page.
        let fx_kick = host_ctrl.handle_event(InputEvent::Select);
        assert_eq!(
            fx_kick.session_action,
            Some(MenuSessionAction::KickPlayer {
                player_id: 3,
                player_name: "Bob".into(),
            })
        );
        assert_eq!(host_ctrl.ui.menu.current_page_id(), "players");

        // Solo host (only self in roster) cannot open player_action or kick self.
        host_session.roster.retain(|p| p.id == 1);
        host_session.player_count = 1;
        host_ctrl.sync_session(&host_session, &host_snap, None);
        let fx_self = host_ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx_self.session_action, None);
        assert_eq!(host_ctrl.ui.menu.current_page_id(), "players");

        // 2. Non-host view: read-only list with (host), (you), and ping; Select does nothing.
        let mut guest_ctrl = test_controller();
        let guest_session = SessionSnapshot {
            state: SessionState::Connected,
            local_player_id: 2,
            local_player_name: "Alex".into(),
            server_name: "Tide's game".into(),
            host_name: "Tide".into(),
            max_players: 8,
            player_count: 3,
            rtt_ms: Some(42),
            clock_offset_ms: 0,
            is_hosting: false,
            target_display: "127.0.0.1:27460".into(),
            roster: vec![
                RosterPlayer {
                    id: 1,
                    name: "Tide".into(),
                    ping_ms: 12,
                },
                RosterPlayer {
                    id: 2,
                    name: "Alex".into(),
                    ping_ms: 42,
                },
                RosterPlayer {
                    id: 3,
                    name: "Bob".into(),
                    ping_ms: 0,
                },
            ],
        };
        guest_ctrl.sync_session(&guest_session, &HostStatusSnapshot::idle(false), None);
        guest_ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(guest_ctrl.ui.menu.push_page("players"));

        let gpage = guest_ctrl.ui.menu.page("players").unwrap();
        assert_eq!(gpage.items.len(), 3);
        // Others open a Player page (friend actions) for guests too; the guest's own row stays a label.
        assert_eq!(gpage.items[0].label, "Tide (ведущий) \u{00B7} 12 мс");
        assert_eq!(gpage.items[1].label, "Alex (вы)");
        assert_eq!(gpage.items[1].right_text().as_deref(), Some("42 ms"));
        assert!(!gpage.items[1].is_selectable());
        assert_eq!(gpage.items[2].label, "Bob");

        // Opening another player as a guest never offers Kick.
        let fx_guest = guest_ctrl.handle_event(InputEvent::Select);
        assert_eq!(fx_guest.session_action, None);
        assert_eq!(guest_ctrl.ui.menu.current_page_id(), "player_action");
        let apage = guest_ctrl.ui.menu.page("player_action").unwrap();
        assert!(apage.items.iter().all(|i| i.id != "player_kick"), "guest must not see Kick");
    }

    #[test]
    fn coop_servers_say_so_in_the_list() {
        let mut e: MasterServerEntry = serde_json::from_str(
            r#"{"server_id":"a","name":"Story","host_name":"H","players":1,"max_players":4,"mp_version":"x","proto_version":3,"address":"1.2.3.4:1","uses_tunnel":false}"#,
        )
        .unwrap();
        assert!(!format_browser_row(&e).label.contains("Вдвоём"));
        e.coop = true;
        assert!(format_browser_row(&e).label.contains("Вдвоём"));
    }

    #[test]
    fn browser_rows_format_sanitise_full_version_mismatch_cap_and_join() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);

        // Open Server Browser -> triggers refresh_browser & shows Loading.
        assert!(ctrl.ui.menu.push_page("join"));
        select_row(&mut ctrl,"server_browser");
        let fx_open = ctrl.handle_event(InputEvent::Select);
        assert!(fx_open.refresh_browser);
        assert_eq!(ctrl.ui.menu.current_page_id(), "browser");
        assert_eq!(ctrl.ui.menu.page("browser").unwrap().items[0].label, "Обновить");
        assert_eq!(ctrl.ui.menu.page("browser").unwrap().items[1].label, "Загрузка");

        // Empty list -> "Пока нет открытых серверов".
        ctrl.apply_browser_result(Ok(vec![]));
        assert_eq!(
            ctrl.ui.menu.page("browser").unwrap().items[1].label,
            "Пока нет открытых серверов"
        );

        // Error -> "Couldn't reach the server list: <reason>".
        ctrl.apply_browser_result(Err("timed out".into()));
        assert_eq!(
            ctrl.ui.menu.page("browser").unwrap().items[1].label,
            "Список серверов недоступен. timed out"
        );

        // Pressing Refresh triggers another fetch.
        let fx_ref = ctrl.handle_event(InputEvent::Select);
        assert!(fx_ref.refresh_browser);
        assert_eq!(ctrl.ui.menu.page("browser").unwrap().items[1].label, "Загрузка");

        // Deliver servers: normal, full, version mismatch, dirty untrusted name.
        let make_entry = |id: &str, name: &str, host: &str, players: u16, max: u16, ver: &str, addr: &str| {
            MasterServerEntry {
                server_id: id.into(),
                name: name.into(),
                host_name: host.into(),
                players,
                max_players: max,
                mp_version: ver.into(),
                proto_version: 3,
                address: addr.into(),
                uses_tunnel: addr.starts_with("https://"),
                coop: false,
                region: None,
                last_seen: 1_700_000_000,
            }
        };

        let servers = vec![
            make_entry(
                "01",
                "Full Lobby",
                "Alice",
                8,
                8,
                MP_VERSION,
                "https://full-room.trycloudflare.com",
            ),
            make_entry(
                "02",
                "Tide's\n\x00 session",
                "Tide\u{202E}",
                3,
                8,
                MP_VERSION,
                "https://tide-room.trycloudflare.com",
            ),
            make_entry(
                "03",
                "Older Build",
                "Bob",
                2,
                8,
                "1.0.0",
                "203.0.113.5:27460",
            ),
        ];
        ctrl.apply_browser_result(Ok(servers));

        let page = ctrl.ui.menu.page("browser").unwrap();
        assert_eq!(page.items[1].label, "Серверов 3");
        assert_eq!(page.items[2].label, "Full Lobby   8/8   Alice (нет мест)");
        assert!(!page.items[2].is_selectable(), "full server must not be selectable");
        assert_eq!(page.items[3].label, "Tide's session   3/8   Tide");
        assert!(page.items[3].is_selectable());
        assert_eq!(page.items[4].label, "Older Build   2/8   Bob (v1.0.0)");
        assert!(page.items[4].is_selectable());

        // Down from Refresh skips Status label AND skips Full Lobby, landing on Tide's session!
        ctrl.handle_event(InputEvent::Down);
        assert_eq!(ctrl.ui.menu.page("browser").unwrap().selected, 3);

        // Selecting Tide's session joins via the exact Join by Link path, updates last_server,
        // and closes the menu for a fluid transition.
        let fx_join = ctrl.handle_event(InputEvent::Select);
        assert_eq!(
            fx_join.session_action,
            Some(MenuSessionAction::Join(
                "https://tide-room.trycloudflare.com".into()
            ))
        );
        assert!(fx_join.save_config);
        assert!(fx_join.menu_closed);
        assert!(!ctrl.ui.menu.is_open());
        assert_eq!(
            ctrl.config.last_server,
            "https://tide-room.trycloudflare.com"
        );

        // Reopen menu, move down to Older Build, and select -> joins direct IP:port and closes.
        ctrl.handle_event(InputEvent::ToggleOpen);
        ctrl.handle_event(InputEvent::Down);
        let fx_direct = ctrl.handle_event(InputEvent::Select);
        assert_eq!(
            fx_direct.session_action,
            Some(MenuSessionAction::Join("203.0.113.5:27460".into()))
        );
        assert!(fx_direct.menu_closed);
        assert!(!ctrl.ui.menu.is_open());

        // Cap at 30 rows while preserving master's exact order.
        let many: Vec<MasterServerEntry> = (0..45)
            .map(|i| {
                make_entry(
                    &format!("{i:032x}"),
                    &format!("Room #{i:02}"),
                    "Управление сервером",
                    1,
                    8,
                    MP_VERSION,
                    "203.0.113.10:27460",
                )
            })
            .collect();
        ctrl.apply_browser_result(Ok(many));
        let page = ctrl.ui.menu.page("browser").unwrap();
        assert_eq!(ctrl.browser_rows().len(), MAX_BROWSER_ROWS);
        assert_eq!(page.items.len(), 2 + MAX_BROWSER_ROWS);
        assert_eq!(page.items[1].label, "Серверов 30");
        assert!(page.items[2].label.starts_with("Room #00"));
        assert!(page.items[31].label.starts_with("Room #29"));
    }

    #[test]
    fn host_page_shows_browser_listing_line_only_when_present() {
        let mut ctrl = test_controller();
        let mut snap = HostStatusSnapshot {
            active: true,
            use_tunnel: true,
            port: 27460,
            status_line: "Hosting".into(),
            note_line: "Tunnel".into(),
            share_link: Some("https://abc.trycloudflare.com".into()),
            browser_line: None,
        };
        ctrl.sync_session(&SessionSnapshot::default(), &snap, None);
        assert!(
            !ctrl
                .ui
                .menu
                .page("host")
                .unwrap()
                .items
                .iter()
                .any(|i| i.id == "host_browser")
        );

        snap.browser_line = Some("Listed in server browser".into());
        ctrl.sync_session(&SessionSnapshot::default(), &snap, None);
        let val = ctrl
            .ui
            .menu
            .page("host")
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "host_browser")
            .and_then(MenuItem::right_text);
        assert_eq!(val.as_deref(), Some("Listed in server browser"));

        snap.browser_line = Some("Listing failed: timed out".into());
        ctrl.sync_session(&SessionSnapshot::default(), &snap, None);
        let val = ctrl
            .ui
            .menu
            .page("host")
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "host_browser")
            .and_then(MenuItem::right_text);
        assert_eq!(val.as_deref(), Some("Listing failed: timed out"));

        snap.browser_line = None;
        ctrl.sync_session(&SessionSnapshot::default(), &snap, None);
        assert!(
            !ctrl
                .ui
                .menu
                .page("host")
                .unwrap()
                .items
                .iter()
                .any(|i| i.id == "host_browser")
        );
    }

    #[test]
    fn ui_position_settings_apply_live_and_shift_layout() {
        let mut ctrl = test_controller();
        assert_eq!(ctrl.config.ui_anchor, MenuAnchor::Left);
        assert_eq!(ctrl.ui.menu.placement.anchor, MenuAnchor::Left);
        assert_eq!(ctrl.config.ui_offset_y, -25);
        assert_eq!(ctrl.ui.menu.placement.offset_y_pct, -25);

        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("duo_interface"));

        let atlas = FontAtlas::builtin();
        let left_rect = build_layout(&ctrl.ui, &atlas, 1920, 1080)
            .menu_panel
            .expect("left panel");

        // Jump to Menu Position and switch Left -> Center.
        let anchor_idx = ctrl
            .ui
            .menu
            .page("duo_interface")
            .unwrap()
            .items
            .iter()
            .position(|i| i.id == "settings_ui_anchor")
            .unwrap();
        ctrl.ui.menu.page_mut("duo_interface").unwrap().selected = anchor_idx;

        let g_before = ctrl.ui.generation();
        let fx_anchor = ctrl.handle_event(InputEvent::Right);
        assert!(fx_anchor.save_config);
        assert_eq!(ctrl.config.ui_anchor, MenuAnchor::Center);
        assert_eq!(ctrl.ui.menu.placement.anchor, MenuAnchor::Center);
        assert!(ctrl.ui.generation() > g_before);

        let center_rect = build_layout(&ctrl.ui, &atlas, 1920, 1080)
            .menu_panel
            .expect("center panel");
        assert!(
            center_rect.x > left_rect.x,
            "Center anchor ({}) should sit right of Left ({})",
            center_rect.x,
            left_rect.x
        );

        // Move menu: arrows move it live (1 % a press), Esc puts it back, Enter keeps it.
        select_row(&mut ctrl, "settings_ui_move");
        ctrl.handle_event(InputEvent::Select);
        ctrl.handle_event(InputEvent::Right);
        ctrl.handle_event(InputEvent::Down);
        assert_eq!((ctrl.config.ui_offset_x, ctrl.config.ui_offset_y), (1, -24));
        let fx_cancel = ctrl.handle_event(InputEvent::Back);
        assert!(!fx_cancel.save_config);
        assert_eq!((ctrl.config.ui_offset_x, ctrl.config.ui_offset_y), (0, -25), "Esc undoes the move");
        assert!(ctrl.ui.menu.is_open(), "Esc leaves move mode, not the menu");

        ctrl.handle_event(InputEvent::Select);
        for _ in 0..5 {
            ctrl.handle_event(InputEvent::Right);
            ctrl.handle_event(InputEvent::Down);
        }
        let fx_keep = ctrl.handle_event(InputEvent::Select);
        assert!(fx_keep.save_config);
        assert_eq!((ctrl.config.ui_offset_x, ctrl.config.ui_offset_y), (5, -20));
        assert_eq!(ctrl.ui.menu.placement.offset_y_pct, -20);

        let shifted_rect = build_layout(&ctrl.ui, &atlas, 1920, 1080)
            .menu_panel
            .expect("offset panel");
        // 0.15.0 rows are roomier, so the tall Settings page at -25 % already sits at the top
        // safe margin (12 px); then the move can only push it down or keep it there.
        assert!(shifted_rect.y > center_rect.y || (center_rect.y == 12.0 && shifted_rect.y >= center_rect.y));
    }

    #[test]
    fn revamp_server_browser_renders_structured_rows_within_quad_cap() {
        let mut ctrl = test_controller();
        ctrl.handle_event(InputEvent::ToggleOpen);
        assert!(ctrl.ui.menu.push_page("join"));
        select_row(&mut ctrl,"server_browser");
        ctrl.handle_event(InputEvent::Select);
        assert_eq!(ctrl.ui.menu.current_page_id(), "browser");

        ctrl.apply_browser_result(Ok(vec![
            MasterServerEntry {
                server_id: "01".into(),
                name: "Vice City RP".into(),
                host_name: "Tide".into(),
                players: 14,
                max_players: 32,
                mp_version: MP_VERSION.into(),
                proto_version: 3,
                address: "https://vice-rp.trycloudflare.com".into(),
                uses_tunnel: true,
                coop: false,
                region: Some("NA".into()),
                last_seen: 1_700_000_000,
            },
            MasterServerEntry {
                server_id: "02".into(),
                name: "Free Roam EU".into(),
                host_name: "Alex".into(),
                players: 8,
                max_players: 8,
                mp_version: MP_VERSION.into(),
                proto_version: 3,
                address: "203.0.113.9:27460".into(),
                uses_tunnel: false,
                coop: true,
                region: Some("EU".into()),
                last_seen: 1_700_000_000,
            },
        ]));

        let atlas = FontAtlas::builtin();
        let out = build_layout(&ctrl.ui, &atlas, 1920, 1080);
        let panel = out.menu_panel.expect("browser panel");
        assert!(panel.w >= 700.0);
        assert!(out.quads.len() <= vicelink_mp_ui::MAX_QUADS);
    }
}
