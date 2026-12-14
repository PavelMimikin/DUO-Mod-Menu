// SPDX-License-Identifier: GPL-3.0-or-later
// Independent DUO 2.3 RU modification of Vice Link by NextMP. Included by menu.rs.
use crate::duo_state as ds;
use crate::sync::world_env as env_duo;

// Stable primary groups. Network state never reorders this page.
fn duo_home() -> MenuPage {
    let group = |id: &str, name: &str, page: &str, detail: &str| {
        MenuItem::submenu(id, name, page).with_detail(detail)
    };
    MenuPage::new(
        "root",
        "Главное меню",
        vec![
            group("host", "Онлайн", "duo", "Создать игру, подключиться, напарник и метки"),
            group("profile", "Обычная игра", "duo_solo", "Читы, здоровье и броня"),
            group("garage", "Транспорт", "duo_garage", "Каталог, предпросмотр, избранное и ремонт"),
            group("routes", "Телепорт", "duo_routes", "Точка на карте, сохранённые места и возврат"),
            group("interface", "Интерфейс", "duo_interface", "Размер и положение меню, карта и спидометр"),
            group("settings", "Настройки", "settings", "Управление, сохранение и диагностика"),
            group("search", "Поиск по меню", "duo_search", "Найдите нужную функцию по названию"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(10)
}
fn duo_connection_tiles(root: &mut MenuPage, connected: bool) {
    if let Some(i) = root.items.iter_mut().find(|i| i.id == "host") {
        i.detail = if connected {
            "В игре • игроки, общие метки и настройки сессии"
        } else {
            "Создать игру, подключиться, напарник и метки"
        }
        .to_owned();
    }
}
fn duo_page() -> MenuPage {
    MenuPage::new(
        "duo",
        "Онлайн",
        vec![
            MenuItem::label("duo_result", "Статус", "Нет подключения"),
            MenuItem::submenu("duo_host", "Создать игру", "host").with_detail("Сюжет, свободная игра или тест с ботом"),
            MenuItem::submenu("duo_join", "Подключиться к другу", "join").with_detail("Ссылка, адрес и пароль"),
            MenuItem::submenu("duo_group", "Игроки и общение", "duo_team").with_detail("Участники, чат, друзья"),
            MenuItem::submenu("duo_ping", "Ники и метки", "duo_signals").with_detail("Отображение игроков, общая точка и звук"),
            MenuItem::submenu("duo_tools", "Тестовый напарник", "duo_bot").with_detail("Поведение и команды бота"),
            MenuItem::submenu("duo_hero_page", "Сетевой персонаж", "duo_hero"),
            MenuItem::submenu("duo_story_page", "Миссии и готовность", "duo_story"),
            MenuItem::submenu("duo_weather_page", "Общий мир", "duo_world"),
            MenuItem::submenu("host_settings", "Правила и подключение", "host_settings"),
            MenuItem::submenu("duo_account", "Сетевой профиль", "duo_extras"),
            MenuItem::action("leave", "Выйти из сессии").with_enabled(false),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn duo_create(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "host",
        "Онлайн   /   Создать игру",
        vec![
            opts_duo(
                "d_mode",
                "Режим",
                d.mode,
                &["Сюжет вдвоём", "Свободная игра", "Тест с ботом"],
            ),
            MenuItem::label("d_mode_help", "Как играем", mode_help(d.mode)),
            MenuItem::action("duo_launch", "Создать закрытую игру"),
            MenuItem::action("host_copy_link", "Скопировать ссылку").with_enabled(false),
            MenuItem::action("host_stop", "Остановить сервер").with_enabled(false),
            MenuItem::label("host_status", "Статус", "Ожидание"),
            MenuItem::label("host_note", "Сеть", ""),
        ],
    )
    .with_wide(true)
}
fn mode_help(mode: u8) -> &'static str {
    match mode {
        1 => "Без ожидания сцен и голосований",
        2 => "Второе место займёт бот",
        _ => "Сцены и решения вместе",
    }
}
fn duo_solo() -> MenuPage {
    MenuPage::new(
        "duo_solo",
        "Обычная игра",
        vec![
            MenuItem::label("solo_hint", "Доступ", "Вне сетевой сессии"),
            MenuItem::submenu("d_boosts", "Читы", "duo_cheats"),
            MenuItem::submenu("d_restore", "Здоровье и броня", "duo_health"),
            MenuItem::label("solo_note", "Совет", "Включите нужные эффекты в игре"),
            MenuItem::label("solo_note2", "Онлайн", "Личные эффекты отключаются"),
        ],
    )
    .with_wide(true)
}
fn duo_cheats(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_cheats",
        "Обычная игра   /   Читы",
        vec![
            flag_duo("d_god", "Бессмертие", d.god),
            flag_duo("d_regen", "Автолечение", d.regen),
            flag_duo("d_armor", "Восстанавливать броню", d.armor),
            flag_duo("d_car_god", "Неуязвимая машина", d.car_god),
            flag_duo("d_fuel_auto", "Автозаправка при низком уровне", d.auto_fuel),
            MenuItem::action("d_clean", "Выключить все читы"),
            MenuItem::label("solo_state", "Действие", "Только в одиночной игре"),
        ],
    )
    .with_wide(true)
}
fn duo_health() -> MenuPage {
    MenuPage::new(
        "duo_health",
        "Здоровье и броня",
        vec![
            MenuItem::action("d_heal", "Восстановить здоровье"),
            MenuItem::action("d_vest", "Восстановить броню"),
            MenuItem::action("d_both", "Восстановить всё"),
            MenuItem::label("d_health_result", "Статус", "Ожидание"),
        ],
    )
    .with_wide(true)
}
fn duo_team() -> MenuPage {
    MenuPage::new(
        "duo_team",
        "Игроки и общение",
        vec![
            MenuItem::submenu("players", "Игроки", "players").with_enabled(false),
            MenuItem::submenu("chat", "Чат", "chat").with_enabled(false),
            MenuItem::submenu("scoreboard", "Счёт в сессии", "scoreboard").with_enabled(false),
            MenuItem::submenu("friends", "Друзья", "friends"),
        ],
    )
    .with_wide(true)
}
fn duo_signals(c: &MpConfig) -> MenuPage {
    let d = &c.duo;
    MenuPage::new(
        "duo_signals",
        "Ники и метки",
        vec![
            MenuItem::label("sec_friend", "Напарник", ""),
            flag_duo("d_marks", "Ник над персонажем", c.nameplates),
            flag_duo("d_radar", "Игрок на карте", c.player_blips),
            MenuItem::label("sec_mark", "Общая метка", ""),
            MenuItem::action("d_ping", "Отметить моё место   ·   Ctrl+P"),
            MenuItem::action("d_ping_map", "Отправить точку с карты"),
            MenuItem::action("d_unping", "Убрать мою метку"),
            flag_duo("d_pings", "Видеть метки команды", d.pings),
            flag_duo("d_chime", "Короткий звук", d.chime),
            opts_duo(
                "d_near",
                "Видимость в мире",
                d.near,
                &["40 м", "80 м", "120 м"],
            ),
            MenuItem::label("d_pin_info", "Статус", "Только в сетевой игре"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(11)
}
fn duo_bot(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_bot",
        "Тестовый напарник",
        vec![
            MenuItem::label("d_bot_status", "Статус", "Выберите «Тест с ботом»"),
            opts_duo(
                "d_follow",
                "Поведение",
                d.follow,
                &["Следовать", "Ждать", "К метке"],
            ),
            opts_duo("d_gap", "Дистанция", d.gap, &["2 м", "4 м", "7 м"]),
            flag_duo("d_passenger", "Садиться пассажиром", d.passenger),
            MenuItem::action("d_regroup", "Позвать к себе"),
            MenuItem::action("d_reply_pin", "Попросить отметить позицию"),
            MenuItem::action("d_bot_toggle", "Отключить бота"),
            MenuItem::label("d_bot_note", "Назначение", "Проверка сессии без друга"),
        ],
    )
    .with_wide(true)
}
fn duo_storage(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_storage",
        "Сохранение настроек",
        vec![
            flag_duo("d_autosave", "Автосохранение", d.autosave),
            MenuItem::action("d_write", "Сохранить сейчас"),
            MenuItem::label("d_storage", "Файл", "ViceLink / DUO.ini"),
            MenuItem::label("d_save_status", "Статус", "Настройки загружены"),
            MenuItem::label("d_context", "При открытии", "Последний пункт этой сессии"),
        ],
    )
    .with_wide(true)
}
fn flag_duo(id: &str, title: &str, v: bool) -> MenuItem {
    MenuItem::toggle_with_text(id, title, v, "Вкл", "Выкл")
}
fn opts_duo(id: &str, title: &str, n: u8, names: &[&str]) -> MenuItem {
    MenuItem::choice(
        id,
        title,
        names.iter().map(|s| s.to_string()).collect(),
        n as usize,
    )
}
include!("cockpit.rs");
fn duo_world_page(d: &ds::Settings) -> MenuPage {
    let r = d.rules;
    MenuPage::new(
        "duo_world",
        "Мир и время",
        vec![
            MenuItem::label("d_access", "Режим", "Настройка ведущего"),
            MenuItem::label("d_sky", "Мир ведущего", "Ожидание"),
            MenuItem::action("d_push", "Повторно отправить настройки мира"),
            opts_duo(
                "d_interval",
                "Сверка мира",
                d.interval,
                &["1 с", "3 с", "5 с", "15 с"],
            ),
            flag_duo("d_exact", "Сверять часы до минуты", r.exact),
            flag_duo("d_protect", "Сбросить фиксацию на задании", r.protect),
            MenuItem::label("sec_world", "Разделы мира", ""),
            MenuItem::submenu("d_times", "Время суток", "duo_time"),
            MenuItem::submenu("d_weather_go", "Погода", "duo_sky"),
            MenuItem::submenu("d_population", "Транспорт и прохожие", "duo_city"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(10)
}
fn duo_time_page(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_time",
        "Время суток",
        vec![
            MenuItem::label("d_access", "Режим", ""),
            MenuItem::label("d_sky", "У ведущего", ""),
            MenuItem::choice(
                "d_hour",
                "Час",
                (0..24).map(|i| format!("{i:02}")).collect(),
                d.hour as usize,
            ),
            MenuItem::choice(
                "d_min",
                "Минуты",
                (0..12).map(|i| format!("{:02}", i * 5)).collect(),
                d.minute_slot as usize,
            ),
            MenuItem::action("d_time", "Применить время"),
            MenuItem::action("d_dawn", "Рассвет   06:00"),
            MenuItem::action("d_day", "Полдень   12:00"),
            MenuItem::action("d_sunset", "Закат   19:30"),
            MenuItem::action("d_night", "Ночь   23:00"),
            MenuItem::action("d_freeze", "Остановить часы"),
            MenuItem::action("d_thaw", "Запустить часы"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn duo_sky_page(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_sky",
        "Погода",
        vec![
            MenuItem::label("d_access", "Режим", ""),
            MenuItem::label("d_sky", "У ведущего", ""),
            MenuItem::action("d_next", "Следующая погода"),
            MenuItem::action("d_prev", "Предыдущая погода"),
            MenuItem::choice(
                "d_weather",
                "Номер погоды",
                (17..=167).map(|i| format!("{i}")).collect(),
                d.weather_index as usize,
            ),
            MenuItem::action("d_set_sky", "Применить номер погоды"),
            MenuItem::action("d_auto", "Вернуть естественную погоду"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(9)
}
fn duo_city_page(d: &ds::Settings) -> MenuPage {
    let r = d.rules;
    let density = &["Обычно", "75%", "50%", "25%"];
    MenuPage::new(
        "duo_city",
        "Транспорт и прохожие",
        vec![
            MenuItem::label("d_access", "Режим", ""),
            MenuItem::label("d_freetitle", "Свободная игра", "Вне миссий"),
            opts_duo("d_traffic", "Плотность машин", r.traffic, density),
            opts_duo("d_crowd", "Плотность прохожих", r.walkers, density),
            flag_duo("d_train", "Случайные поезда", r.trains),
            MenuItem::action("d_city", "Вернуть обычную плотность"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(10)
}
fn duo_story_page(d: &ds::Settings) -> MenuPage {
    let r = d.rules;
    MenuPage::new(
        "duo_story",
        "Миссии и готовность",
        vec![
            MenuItem::label("sec_party", "Готовность команды", ""),
            MenuItem::label("d_mission", "Задание", "Ожидание"),
            flag_duo("d_ready", "Я готов", false),
            MenuItem::label("d_friend", "Напарник", "Ожидание"),
            flag_duo("d_alert", "Уведомления о готовности", d.ready_alerts),
            flag_duo("d_hints", "Подсказки о сценах", d.mission_tips),
            MenuItem::label("sec_story_rules", "Сюжетные сцены", ""),
            MenuItem::label("d_rules", "Правила", "Задаёт ведущий"),
            flag_duo("d_scene", "Ждать перед роликами", r.scenes),
            flag_duo("d_steps", "Ждать у дверей и кнопок", r.steps),
            opts_duo(
                "d_wait",
                "Предел ожидания",
                r.wait,
                &["15 с", "30 с", "45 с", "60 с"],
            ),
            flag_duo("d_vote", "Общий пропуск роликов", r.skip),
            flag_duo("d_reply", "Голосование за реплики", r.dialogue),
            MenuItem::action("d_standard", "Вернуть сюжетные правила"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(14)
}
fn duo_hero_page(c: &MpConfig) -> MenuPage {
    MenuPage::new(
        "duo_hero",
        "Сетевой персонаж",
        vec![
            MenuItem::label("sec_looks", "Мой герой", ""),
            MenuItem::submenu("d_looks", "Модель, образ и сохранённые герои", "profile"),
            flag_duo("d_pose", "Передавать позы", c.pose_sync),
            flag_duo("d_seat", "Анимация посадки", c.enter_vehicle_anim),
            MenuItem::label("sec_roles", "Роли по сюжету", ""),
            MenuItem::label("d_early", "Начало игры", "Джейсон и помощник"),
            MenuItem::label("d_late", "Когда открыта Люсия", "Разные герои"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn set_duo_value(item: &mut MenuItem, val: u8) {
    match &mut item.kind {
        MenuItemKind::Choice { selected, options } => {
            *selected = (val as usize).min(options.len().saturating_sub(1))
        }
        MenuItemKind::Toggle { value, .. } => *value = val != 0,
        _ => {}
    }
}
fn duo_label(item: &mut MenuItem, text: &str) {
    if let MenuItemKind::Label { value } = &mut item.kind {
        if value != text {
            *value = text.to_string();
        }
    }
}
impl MpMenuController {
    fn duo_live(&self) -> bool {
        self.session.is_connected() && crate::coop::active()
    }
    fn duo_host(&self) -> bool {
        self.duo_live() && self.session.is_hosting
    }
    fn duo_edit(&self) -> bool {
        self.duo_host() || (!self.session.is_connected() && !self.session.is_connecting())
    }
    fn duo_status(&mut self, line: &str) {
        self.set_label_value("duo", "duo_result", line);
        self.set_label_value("host", "host_note", line);
    }
    fn duo_refresh(&mut self) {
        if !self.ui.menu.is_open() {
            return;
        }
        let page = self.ui.menu.current_page_id().to_owned();
        if matches!(page.as_str(), "duo_routes" | "duo_garage" | "duo_service") {
            self.road_refresh(&page);
            return;
        }
        if !matches!(
            page.as_str(),
            "duo"
                | "duo_signals"
                | "duo_bot"
                | "duo_team"
                | "host"
                | "duo_solo"
                | "duo_health"
                | "duo_cheats"
                | "duo_story"
                | "duo_world"
                | "duo_time"
                | "duo_sky"
                | "duo_city"
                | "duo_hero"
        ) {
            return;
        }
        let host = self.duo_host();
        let live = self.duo_live();
        let edit = self.duo_edit();
        let offline =
            !self.session.is_connected() && !self.session.is_connecting() && !self.host.active;
        let friend = live
            && self
                .session
                .roster
                .iter()
                .any(|p| p.id != 0 && p.id != self.session.local_player_id);
        let r = if edit || !live {
            self.config.duo.rules
        } else {
            ds::rules()
        };
        let allow_time = host && !(r.protect && ds::underway());
        let access = if host {
            "Ведущий"
        } else if live && ds::have_rules() {
            "Правила ведущего"
        } else if live {
            "Получаем правила"
        } else if edit {
            "До старта"
        } else {
            "Нужен кооператив"
        };
        let job = match (
            crate::coop::sharing_mission(),
            crate::coop::others_on_mission(),
        ) {
            _ if !live => "Нет сессии",
            _ if crate::coop::holding() != 0 => "Ждём сцену",
            _ if crate::coop::choosing() => "Ждём ответ",
            (true, true) => match ds::same_mission() {
                Some(false) => "Разные задания",
                Some(true) => "Одна миссия",
                None => "Оба на задании",
            },
            (false, true) => "Только напарник",
            (true, false) => "Только вы",
            _ => "Свободная игра",
        };
        let meter = if live {
            ds::sky()
        } else {
            "Нет сессии".to_string()
        };
        let access =
            if host && !allow_time && matches!(page.as_str(), "duo_world" | "duo_time" | "duo_sky")
            {
                "Защита миссии"
            } else {
                access
            };
        let free = if live && !host {
            ds::rules().free
        } else {
            self.config.duo.mode != 0
        };
        let test = host && self.config.duo.mode == 2;
        let mut changed = false;
        if let Some(p) = self.ui.menu.page_mut(&page) {
            for i in &mut p.items {
                let old = i.clone();
                let id = i.id.as_str();
                let rule = match id {
                    "d_exact" => Some(r.exact as u8),
                    "d_protect" => Some(r.protect as u8),
                    "d_traffic" => Some(r.traffic),
                    "d_crowd" => Some(r.walkers),
                    "d_train" => Some(r.trains as u8),
                    "d_scene" => Some(r.scenes as u8),
                    "d_steps" => Some(r.steps as u8),
                    "d_wait" => Some(r.wait),
                    "d_vote" => Some(r.skip as u8),
                    "d_reply" => Some(r.dialogue as u8),
                    _ => None,
                };
                if let Some(v) = rule {
                    i.enabled = edit;
                    set_duo_value(i, v);
                } else {
                    match id {
                        "duo_launch" | "duo_join" | "d_mode" => i.enabled = offline,
                        "duo_story_page" => i.enabled = !free,
                        "duo_host" => {
                            i.enabled = offline || self.host.active;
                            i.label = if self.host.active {
                                "Управление игрой и ссылка"
                            } else {
                                "Создать игру и выбрать режим"
                            }
                            .into();
                        }
                        "d_mode_help" => duo_label(i, mode_help(self.config.duo.mode)),
                        "duo_tools" => i.enabled = test || offline,
                        "d_bot_status" => duo_label(
                            i,
                            match ds::bot_status() {
                                1 => "Подключение",
                                2 => "Бот в игре",
                                3 => "Бот отключён",
                                4 => "Не удалось подключиться",
                                _ => "Выберите «Тест с ботом»",
                            },
                        ),
                        "d_bot_toggle" => {
                            i.enabled = test;
                            i.label = if ds::bot_status() == 2 {
                                "Отключить бота"
                            } else {
                                "Подключить бота"
                            }
                            .into();
                        }
                        "d_regroup" | "d_reply_pin" => i.enabled = test && ds::bot_status() == 2,
                        "d_ping" | "d_ping_map" | "d_unping" => i.enabled = live,
                        "d_pin_info" => duo_label(
                            i,
                            if live {
                                "Общая метка на 20 с"
                            } else {
                                "Только в сетевой игре"
                            },
                        ),
                        "players" | "chat" | "scoreboard" | "leave" => {
                            i.enabled = self.session.is_connected()
                        }
                        "d_boosts" | "d_restore" | "d_heal" | "d_vest" | "d_both" | "d_god"
                        | "d_armor" | "d_regen" | "d_car_god" | "d_fuel_auto" => {
                            i.enabled = offline
                        }
                        "d_health_result" => duo_label(i, rd::status().0),
                        "solo_state" | "solo_hint" => duo_label(
                            i,
                            if offline {
                                "Одиночная игра"
                            } else {
                                "Недоступно в сети"
                            },
                        ),
                        "host_settings" => i.enabled = offline || self.session.is_hosting,
                        "duo_result" => duo_label(
                            i,
                            if offline {
                                if self.config.server_password.is_empty()
                                    && self.config.duo.mode != 2
                                {
                                    "Задайте пароль в разделе правил"
                                } else {
                                    "Нет подключения"
                                }
                            } else if !live {
                                "Подключение или другой режим"
                            } else if test {
                                "Тест с ботом"
                            } else if friend {
                                if free {
                                    "Свободная игра"
                                } else {
                                    "Сюжет вдвоём"
                                }
                            } else {
                                "Ждём напарника"
                            },
                        ),
                        "d_access" if !live && matches!(page.as_str(), "duo_time" | "duo_sky") => {
                            duo_label(i, "Сначала создайте игру")
                        }
                        "d_access" | "d_rules" => duo_label(i, access),
                        "d_sky" => duo_label(i, &meter),
                        "d_push" => i.enabled = host,
                        "d_interval" => {
                            i.enabled = edit;
                            if let MenuItemKind::Choice { options, selected } = &mut i.kind {
                                if edit {
                                    if options.len() == 1 {
                                        *options = vec![
                                            "1 с".into(),
                                            "3 с".into(),
                                            "5 с".into(),
                                            "15 с".into(),
                                        ];
                                    }
                                    *selected = self.config.duo.interval as usize;
                                } else if options.len() != 1 {
                                    *options = vec!["У ведущего".into()];
                                    *selected = 0;
                                }
                            }
                        }
                        "d_standard" | "d_city" => i.enabled = edit,
                        "d_hour" | "d_min" | "d_time" | "d_dawn" | "d_day" | "d_sunset"
                        | "d_night" | "d_next" | "d_prev" | "d_weather" | "d_set_sky"
                        | "d_auto" | "d_freeze" | "d_thaw" => i.enabled = allow_time,
                        "d_mission" => duo_label(i, job),
                        "d_ready" => {
                            i.enabled = friend;
                            set_duo_value(i, ds::ready() as u8);
                        }
                        "d_friend" => duo_label(
                            i,
                            if !friend {
                                "Не подключён"
                            } else if ds::partner_ready() {
                                "Готов"
                            } else {
                                "Не готов"
                            },
                        ),
                        "d_marks" => set_duo_value(i, self.config.nameplates as u8),
                        "d_radar" => set_duo_value(i, self.config.player_blips as u8),
                        _ => {}
                    }
                }
                changed |= *i != old;
            }
            if !p.items.get(p.selected).is_some_and(MenuItem::is_selectable)
                && p.items.iter().any(MenuItem::is_selectable)
            {
                p.select_first_selectable();
                p.sync_scroll();
                changed = true;
            }
        }
        if changed {
            self.ui.mark_dirty();
        }
    }
    fn duo_tick(&mut self) {
        self.duo_update_layout();
        let d = &self.config.duo;
        let looking = self.ui.menu.is_open()
            && self.ui.menu.current_page_id() == "duo_garage"
            && d.showcase
            && !self.session.is_connected()
            && !self.session.is_connecting()
            && !self.host.active
            && self.ui.menu.current_page().and_then(|p| p.selected_item())
                .is_some_and(|i| i.id == "d_preview_once");
        if !looking { self.duo_preview_requested = false; }
        let key = if looking && self.duo_preview_requested {
            rd::key(d.car_category, d.car_model)
        } else { None };
        rd::show(key);
        let now = crate::input::monotonic_ms();
        if now >= self.duo_refresh_ms {
            self.duo_refresh_ms = now.saturating_add(300);
            self.duo_refresh();
        }
        let preview = self.ui.menu.is_open()
            && matches!(self.ui.menu.current_page_id(), "duo_speed" | "duo_style");
        let draw = preview
            || !self.ui.menu.is_open()
            || matches!(self.ui.menu.current_page_id(), "duo_garage" | "duo_service");
        let speed = if draw {
            ds::meter(&self.config.duo, preview)
        } else {
            None
        };
        if speed != self.ui.hud.speed {
            self.ui.hud.speed = speed;
            self.ui.mark_dirty();
        }
    }
    fn duo_setting(&mut self, id: &str, value: usize, fx: &mut MenuSideEffects) {
        let v = value as u8;
        let on = v != 0;
        if id == "d_ready" {
            if self.duo_live() {
                ds::mark_ready(on);
            }
            self.duo_refresh();
            return;
        }
        let allowed = self.duo_edit();
        let d = &mut self.config.duo;
        let mut shared = false;
        match id {
            "d_hour" if allowed => d.hour = v.min(23),
            "d_min" if allowed => d.minute_slot = v.min(11),
            "d_weather" if allowed => d.weather_index = v.min(150),
            "d_mode" if allowed && !self.host.active => d.mode = v.min(2),
            "d_autosave" => {
                d.autosave = on;
                ds::request_save()
            }
            "d_god" => d.god = on,
            "d_armor" => d.armor = on,
            "d_regen" => d.regen = on,
            "d_car_god" => d.car_god = on,
            "d_fuel_auto" => d.auto_fuel = on,
            "d_follow" => d.follow = v.min(2),
            "d_gap" => d.gap = v.min(2),
            "d_passenger" => d.passenger = on,
            "d_chime" => d.chime = on,
            "d_pings" => d.pings = on,
            "d_near" => d.near = v.min(2),
            "d_showcase" => d.showcase = on,
            "d_meter" => d.speed = on,
            "d_unit" => d.mph = on,
            "d_theme" => d.theme = v.min(4),
            "d_size" => d.size = v.min(3),
            "d_lift" => d.lift = v.min(12),
            "d_inset" => d.inset = v.min(12),
            "d_side" => d.left = on,
            "d_stats" => d.stats = on,
            "d_trip" => d.trip = on,
            "d_hotnav" => d.hotnav = on,
            "d_zoom" => d.zoom = v.min(6),
            "d_compact" => d.compact = on,
            "d_radar_view" => d.radar = v.min(4),
            "d_radar_key" => d.radar_key = on,
            "d_slot" => d.spot = v.min(4),
            "d_distance" => d.distance = v.min(2),
            "d_class" => {
                d.car_category = v.min(8);
                d.car_model = 0;
                if let Some(i) = self
                    .ui
                    .menu
                    .page_mut("duo_garage")
                    .and_then(|p| p.items.iter_mut().find(|i| i.id == "d_model"))
                {
                    *i = MenuItem::choice("d_model", "Модель", rd::cars(d.car_category), 0);
                }
                self.ui.mark_dirty();
            }
            "d_model" if rd::key(d.car_category, v).is_some() => d.car_model = v,
            "d_opacity" => d.opacity = v.min(3),
            "d_smooth" => d.smooth = on,
            "d_bar" => d.bar = on,
            "d_record" => d.record = on,
            "d_limit" => d.limit = v.min(6),
            "d_movies" => d.hide_movies = on,
            "d_hints" => d.mission_tips = on,
            "d_alert" => d.ready_alerts = on,
            "d_marks" => {
                self.config.nameplates = on;
                crate::sync::markers::set_nameplates_enabled(on);
            }
            "d_radar" => {
                self.config.player_blips = on;
                crate::sync::markers::set_player_blips_enabled(on);
            }
            "d_pose" => {
                self.config.pose_sync = on;
                crate::config::set_live_pose_sync(on);
            }
            "d_seat" => {
                self.config.enter_vehicle_anim = on;
                crate::sync::players::seat::set_enter_anim_enabled(on);
            }
            _ if allowed => {
                let r = &mut d.rules;
                match id {
                    "d_interval" => d.interval = v.min(3),
                    "d_exact" => r.exact = on,
                    "d_protect" => r.protect = on,
                    "d_traffic" => r.traffic = v.min(3),
                    "d_crowd" => r.walkers = v.min(3),
                    "d_train" => r.trains = on,
                    "d_city" => {
                        r.traffic = 0;
                        r.walkers = 0;
                        r.trains = true;
                    }
                    "d_scene" => r.scenes = on,
                    "d_steps" => r.steps = on,
                    "d_wait" => r.wait = v.min(3),
                    "d_vote" => r.skip = on,
                    "d_reply" => r.dialogue = on,
                    "d_standard" => {
                        r.scenes = true;
                        r.steps = true;
                        r.wait = 3;
                        r.skip = true;
                        r.dialogue = true;
                    }
                    _ => return,
                }
                shared = true;
            }
            _ => return,
        }
        self.config.duo.apply();
        if shared && self.duo_host() {
            ds::resync();
        }
        self.duo_refresh();
        fx.save_config = true;
    }
    fn duo_chosen(&self, id: &str) -> u8 {
        self.ui
            .menu
            .page(if id == "d_weather" {
                "duo_sky"
            } else {
                "duo_time"
            })
            .and_then(|p| p.items.iter().find(|i| i.id == id))
            .and_then(|i| {
                if let MenuItemKind::Choice { selected, .. } = i.kind {
                    Some(selected as u8)
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }
    fn duo_action(&mut self, id: &str, fx: &mut MenuSideEffects) {
        match id {
            "d_write" => ds::request_save(),
            "d_preview_once" => {
                if self.config.duo.showcase && !self.host.active
                    && !self.session.is_connected() && !self.session.is_connecting() {
                    self.duo_preview_requested = !self.duo_preview_requested;
                } else {
                    rd::preview_status("Разрешите 3D-просмотр; только одиночная игра");
                }
            }
            "d_regroup" => ds::bot_cmd(1),
            "d_reply_pin" => ds::bot_cmd(2),
            "d_bot_toggle" => ds::bot_cmd(3),
            "d_clean" => {
                let d = &mut self.config.duo;
                d.god = false;
                d.armor = false;
                d.regen = false;
                d.car_god = false;
                d.auto_fuel = false;
                d.apply();
                for k in ["d_god", "d_regen", "d_armor", "d_car_god", "d_fuel_auto"] {
                    self.set_toggle_value("duo_cheats", k, false)
                }
                self.ui.mark_dirty();
                fx.save_config = true;
            }
            "d_ping" | "d_ping_map" | "d_unping" if self.duo_live() => {
                if id == "d_unping" {
                    let _ = crate::coop::duo_command("/duoping off".into());
                } else {
                    rd::queue(rd::Action::Signal(id == "d_ping_map"));
                }
            }
            "d_heal" | "d_vest" | "d_both"
                if !self.session.is_connected() && !self.session.is_connecting() =>
            {
                rd::queue(rd::Action::Restore(match id {
                    "d_heal" => 1,
                    "d_vest" => 2,
                    _ => 3,
                }));
            }
            "d_clear" => ds::clear_peak(),
            "d_clear_trip" => ds::reset_trip(),
            "d_zoom_reset" => fx.save_config = self.duo_zoom(0),
            "d_reset_place" => {
                let d = &mut self.config.duo;
                d.left = false;
                d.lift = 2;
                d.inset = 2;
                d.size = 1;
                if let Some(p) = self.ui.menu.page_mut("duo_speed") {
                    for i in &mut p.items {
                        let n = match i.id.as_str() {
                            "d_side" => 0,
                            "d_size" => 1,
                            "d_lift" | "d_inset" => 2,
                            _ => continue,
                        };
                        set_duo_value(i, n);
                    }
                }
                self.ui.mark_dirty();
                fx.save_config = true;
            }
            "d_pin" | "d_undo" | "d_to_spot" | "d_spawn" | "d_fav" | "d_repair" | "d_fill"
            | "d_bottle" | "d_stop" | "d_flip" | "d_star" | "d_save_spot" => {
                self.road_action(id, fx)
            }
            "d_standard" | "d_city" => self.duo_setting(id, 0, fx),
            "d_push" if self.duo_host() => ds::resync(),
            _ if !self.duo_host() || (self.config.duo.rules.protect && ds::underway()) => {}
            "d_time" => {
                env_duo::request_host_time(self.duo_chosen("d_hour"), self.duo_chosen("d_min") * 5)
            }
            "d_dawn" => env_duo::request_host_time(6, 0),
            "d_day" => env_duo::request_host_time(12, 0),
            "d_sunset" => env_duo::request_host_time(19, 30),
            "d_night" => env_duo::request_host_time(23, 0),
            "d_freeze" | "d_thaw" => env_duo::request_freeze_time(id == "d_freeze"),
            "d_next" => env_duo::request_next_weather(),
            "d_prev" => env_duo::duo_weather(2),
            "d_auto" => env_duo::duo_weather(1),
            "d_set_sky" => env_duo::duo_weather(self.duo_chosen("d_weather") as u16 + 17),
            _ => {}
        }
    }

    fn duo_launch(&mut self, fx: &mut MenuSideEffects) {
        if self.host.active || self.session.is_connected() || self.session.is_connecting() {
            self.duo_status("Сначала выйдите из сессии");
            return;
        }
        if self.config.server_password.is_empty() && self.config.duo.mode != 2 {
            self.host_copy_feedback = Some("Задайте пароль в разделе правил".into());
            self.duo_status("Задайте пароль в разделе правил");
            return;
        }
        // Keep the user's choice of tunnel or direct networking, port and password.
        self.config.duo.apply();
        self.config.coop = true;
        self.config.public = false;
        self.config.max_players = 2;
        self.ui.with_menu_mut(|menu| {
            // Return to Host, which shows actual connection errors and Copy Link.
            if menu.current_page_id() == "duo" {
                menu.push_page("host");
            }
        });
        crate::sync::combat::set_host_pvp_setting(self.config.pvp);
        self.host_copy_feedback = None;
        self.duo_status("Ожидание");
        fx.save_config = true;
        fx.session_action = Some(MenuSessionAction::StartHosting);
    }
}

#[cfg(test)]
mod duo_tests {
    use super::*;

    #[test]
    fn duo_preserves_network_and_uses_a_private_room() {
        let mut config = MpConfig::default();
        config.server_password = String::from("sample-room");
        config.use_tunnel = false;
        config.server_port = 27461;
        config.max_players = 8;
        config.pvp = true;
        config.public = true;
        config.coop = false;
        config.npc_sync = false;
        let mut ctl = MpMenuController::new(config, AboutSnapshot::default());
        ctl.handle_event(InputEvent::ToggleOpen);
        ctl.handle_event(InputEvent::Select);
        assert_eq!(ctl.ui.menu.current_page_id(), "duo");
        ctl.handle_event(InputEvent::Select);
        let page = ctl.ui.menu.page_mut("host").unwrap();
        page.selected = page
            .items
            .iter()
            .position(|i| i.id == "duo_launch")
            .unwrap();
        let fx = ctl.handle_event(InputEvent::Select);
        assert_eq!(fx.session_action, Some(MenuSessionAction::StartHosting));
        assert!(fx.save_config);
        assert_eq!(ctl.ui.menu.current_page_id(), "host");
        assert!(ctl.config.coop && !ctl.config.npc_sync);
        assert!(!ctl.config.public && ctl.config.pvp && !ctl.config.use_tunnel);
        assert_eq!(ctl.config.max_players, 2);
        assert_eq!(ctl.config.server_password, "sample-room");
        assert_eq!(ctl.config.server_port, 27461);
    }

    #[test]
    fn duo_launch_does_not_replace_an_active_host_or_open_an_unlocked_room() {
        let mut ctl = MpMenuController::new(MpConfig::default(), AboutSnapshot::default());
        ctl.config.server_password.clear();
        let mut fx = MenuSideEffects::default();
        ctl.duo_launch(&mut fx);
        assert!(fx.session_action.is_none() && !fx.save_config);
        ctl.config.server_password = String::from("sample-room");
        ctl.host.active = true;
        ctl.duo_launch(&mut fx);
        assert!(fx.session_action.is_none() && !fx.save_config);
    }
}
