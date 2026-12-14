// SPDX-License-Identifier: GPL-3.0-or-later
use crate::road as rd;
fn duo_extras() -> MenuPage {
    MenuPage::new(
        "duo_extras",
        "Сетевой профиль",
        vec![MenuItem::submenu("account", "Аккаунт", "account")],
    )
    .with_wide(true)
}
fn duo_interface(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_interface",
        "Интерфейс",
        vec![
            MenuItem::label("sec_ui_size", "Масштаб меню", ""),
            MenuItem::choice(
                "d_zoom",
                "Размер меню",
                rd::ZOOMS.iter().map(|n| format!("{n}%")).collect(),
                d.zoom as usize,
            ),
            MenuItem::label("d_scale_keys", "Быстрые клавиши", "См. Настройки / Управление"),
            MenuItem::action("d_zoom_reset", "Восстановить 100%"),
            flag_duo("d_compact", "Компактные строки", d.compact),
            MenuItem::label("sec_radar", "Мини-карта", ""),
            opts_duo(
                "d_radar_view",
                "Приближение карты (не размер)",
                d.radar,
                &rd::RADAR_NAMES,
            ),
            flag_duo("d_radar_key", "Горячая клавиша приближения", d.radar_key),
            MenuItem::label("sec_ui_layout", "Расположение", ""),
            MenuItem::submenu("d_speed_go", "Спидометр и приборы", "duo_speed"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn duo_speed_page(d: &ds::Settings) -> MenuPage {
    let gap = |id: &str, title: &str, v: u8| {
        MenuItem::choice(
            id,
            title,
            rd::GAPS.iter().map(|n| format!("{n}")).collect(),
            v as usize,
        )
    };
    MenuPage::new(
        "duo_speed",
        "Спидометр",
        vec![
            flag_duo("d_meter", "Показывать за рулём", d.speed),
            opts_duo("d_unit", "Единицы", d.mph as u8, &["км/ч", "мили/ч"]),
            MenuItem::label("sec_place", "Положение на экране", ""),
            opts_duo("d_side", "Нижний угол", d.left as u8, &["Правый", "Левый"]),
            gap("d_inset", "Отступ от края", d.inset),
            gap("d_lift", "Отступ снизу", d.lift),
            opts_duo(
                "d_size",
                "Масштаб прибора",
                d.size,
                &["82%", "100%", "116%", "135%"],
            ),
            MenuItem::action("d_reset_place", "Вернуть вниз справа"),
            MenuItem::label("sec_details", "Данные и оформление", ""),
            flag_duo("d_stats", "Нитро, бензин и двигатель", d.stats),
            MenuItem::submenu("d_style_go", "Вид, подсветка и пробег", "duo_style"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(11)
}
fn duo_meter_style(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_style",
        "Вид и показания",
        vec![
            opts_duo(
                "d_theme",
                "Цвет",
                d.theme,
                &["Мята", "Янтарь", "Роза", "Сирень", "Лайм"],
            ),
            opts_duo(
                "d_opacity",
                "Фон",
                d.opacity,
                &["Лёгкий", "Дымка", "Тёмный", "Сплошной"],
            ),
            flag_duo("d_smooth", "Плавные показания", d.smooth),
            flag_duo("d_bar", "Шкала скорости", d.bar),
            opts_duo(
                "d_limit",
                "Подсветка от, км/ч",
                d.limit,
                &["Выкл", "50", "80", "100", "120", "150", "200"],
            ),
            flag_duo("d_movies", "Скрыть в сюжетных роликах", d.hide_movies),
            MenuItem::label("sec_trip", "За поездку", ""),
            flag_duo("d_record", "Максимальная скорость", d.record),
            flag_duo("d_trip", "Счётчик пути", d.trip),
            MenuItem::action("d_clear", "Сбросить рекорд"),
            MenuItem::action("d_clear_trip", "Обнулить пробег"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(11)
}
fn duo_garage(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_garage",
        "Транспорт",
        vec![
            MenuItem::label("d_vehicle_result", "Статус", "Выберите машину"),
            MenuItem::label("sec_car_list", "Поиск и категории", ""),
            MenuItem::submenu("garage_search","Поиск всех машин","garage_catalog").with_detail("Название или ключ модели 0x…"),
            MenuItem::submenu("garage_categories","Категории транспорта","garage_categories").with_detail("Выберите машину в списке"),
            MenuItem::submenu("garage_opts","Параметры спавна","garage_options"),
            MenuItem::label("sec_car_selected","Выбранный транспорт",""),
            opts_duo("d_class", "Категория", d.car_category, &rd::GROUPS),
            MenuItem::choice(
                "d_model",
                "Модель",
                rd::cars(d.car_category),
                d.car_model as usize,
            ),
            opts_duo(
                "d_distance",
                "Перед игроком",
                d.distance,
                &["7 м", "10 м", "14 м"],
            ),
            flag_duo("d_showcase", "Разрешить 3D-просмотр", d.showcase),
            MenuItem::action("d_preview_once", "Показать / скрыть модель")
                .with_detail("Одиночная игра · Enter · временная модель в мире"),
            MenuItem::action("d_spawn", "Создать выбранный транспорт"),
            MenuItem::action("d_star", "Сделать модель избранной"),
            MenuItem::action("d_fav", "Вызвать избранную").with_enabled(d.favorite.is_some()),
            MenuItem::submenu("d_service", "Обслуживание машины", "duo_service"),
            MenuItem::label("d_show", "Просмотр", "Остановитесь на открытом месте; Enter для просмотра"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn garage_catalog_page()->MenuPage {
    MenuPage::new("garage_catalog","Поиск транспорта",vec![
        MenuItem::text_input("garage_query","Найти машину",TextInputField::new("Например Banshee",64)),
        MenuItem::label("garage_hint","Введите название и нажмите Enter",""),
    ]).with_wide(true).with_max_visible_rows(12)
}
fn garage_categories_page()->MenuPage{
    let rows=rd::GROUPS.iter().enumerate().map(|(i,name)|MenuItem::action(format!("garage_cat:{i}"),*name)
        .with_detail(format!("{} моделей",rd::cars(i as u8).len()))).collect();
    MenuPage::new("garage_categories","Категории транспорта",rows).with_wide(true)
}
fn garage_options_page(d:&ds::Settings)->MenuPage{
    MenuPage::new("garage_options","Параметры спавна",vec![
        opts_duo("d_spawn_place","Место появления",d.spawn_place,&["Впереди","Сбоку"]),
        flag_duo("d_spawn_inside","Сразу за руль (сюжет)",d.spawn_inside),
        flag_duo("d_spawn_replace","Удалять предыдущие (сюжет)",d.spawn_replace),
        MenuItem::choice("d_spawn_limit","Лимит созданных (сюжет)",(2..=20).map(|v|v.to_string()).collect(),d.spawn_limit.clamp(2,20) as usize-2),
        MenuItem::action("d_spawn_delete_last","Удалить последнюю созданную"),
        MenuItem::action("d_spawn_delete_all","Удалить все созданные"),
        MenuItem::label("garage_safe","Защита","Занятые машины не удаляются; только сюжет"),
    ]).with_wide(true)
}
impl MpMenuController{
    fn garage_search(&mut self,query:&str,cat:Option<u8>){
        let mut rows=vec![MenuItem::text_input("garage_query","Поиск по всему каталогу",
            TextInputField::new("Название / 0x…",64).with_value(query)),MenuItem::label("garage_result","Статус",rd::status().0)];
        for (c,n,name,key) in rd::search_cars(query,cat){
            rows.push(MenuItem::action(format!("garage_car:{c}:{n}"),name)
                .with_detail(format!("{} · 0x{key:016X}",rd::GROUPS[c as usize])));
        }
        if rows.len()==2{rows.push(MenuItem::label("garage_none","Модели не найдены",""));}
        self.ui.with_menu_mut(|m|if let Some(p)=m.page_mut("garage_catalog"){
            p.title=cat.map(|c|rd::GROUPS[c as usize].to_owned()).unwrap_or_else(||"Поиск транспорта".into());
            p.items=rows;p.selected=if p.items.get(2).is_some_and(MenuItem::is_selectable){2}else{0};p.scroll_offset=0;p.sync_scroll();
        });
    }
    fn garage_select(&mut self,id:&str,fx:&mut MenuSideEffects){
        let Some((c,n))=id.split_once(':').and_then(|(c,n)|Some((c.parse::<u8>().ok()?,n.parse::<u8>().ok()?)))else{return;};
        if rd::key(c,n).is_none(){return;}
        self.duo_setting("d_class",c as usize,fx);
        self.duo_setting("d_model",n as usize,fx);
        self.ui.with_menu_mut(|m|if let Some(p)=m.page_mut("duo_garage"){
            for i in &mut p.items {if i.id=="d_class"{set_duo_value(i,c);}else if i.id=="d_model"{set_duo_value(i,n);}}
        });
        self.road_action("d_spawn",fx);
    }
}
fn duo_service() -> MenuPage {
    MenuPage::new(
        "duo_service",
        "Обслуживание машины",
        vec![
            MenuItem::label("d_vehicle_result", "Статус", "За рулём"),
            MenuItem::action("d_repair", "Починить машину"),
            MenuItem::action("d_fill", "Заправить до полного бака"),
            MenuItem::action("d_bottle", "Пополнить установленное нитро"),
            MenuItem::action("d_flip", "Поставить на колёса"),
            MenuItem::action("d_stop", "Остановить машину"),
            MenuItem::label("d_body", "Состояние кузова", "—"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(12)
}
fn duo_routes(d: &ds::Settings) -> MenuPage {
    MenuPage::new(
        "duo_routes",
        "Телепорт",
        vec![
            MenuItem::label("d_route_result", "Статус", "Поставьте метку на карте"),
            MenuItem::action("d_pin", "К метке на карте"),
            MenuItem::action("d_undo", "Вернуться назад").with_enabled(rd::status().1),
            flag_duo("d_hotnav", "Горячая клавиша телепорта", d.hotnav),
            MenuItem::label("sec_pins", "Мои места", ""),
            opts_duo("d_slot", "Ячейка", d.spot, &["01", "02", "03", "04", "05"]),
            MenuItem::label(
                "d_point",
                "Координаты",
                rd::point_text(d.places[d.spot as usize]),
            ),
            MenuItem::action("d_save_spot", "Запомнить текущее место"),
            MenuItem::action("d_to_spot", "Перейти к месту")
                .with_enabled(d.places[d.spot as usize].is_some()),
            MenuItem::label("d_pos", "Сейчас", "—"),
            MenuItem::label("d_nav_hint", "Перемещение", "Пешком или за рулём"),
        ],
    )
    .with_wide(true)
    .with_max_visible_rows(11)
}
impl MpMenuController {
    pub(crate) fn next_radar(&mut self, fx: &mut MenuSideEffects) {
        if !self.config.duo.radar_key {
            return;
        }
        let n = (self.config.duo.radar as usize + 1) % rd::RADAR_NAMES.len();
        self.duo_setting("d_radar_view", n, fx);
        if let Some(i) = self
            .ui
            .menu
            .page_mut("duo_interface")
            .and_then(|p| p.items.iter_mut().find(|i| i.id == "d_radar_view"))
        {
            set_duo_value(i, n as u8);
        }
        self.ui.mark_dirty();
        crate::toasts::push(
            crate::toasts::ToastKind::Info,
            &format!("Мини-карта  ·  {}", rd::RADAR_NAMES[n]),
            std::time::Instant::now(),
        );
    }
    pub(crate) fn duo_zoom(&mut self, step: i8) -> bool {
        let v = if step == 0 {
            2
        } else {
            (self.config.duo.zoom as i8 + step).clamp(0, 6) as u8
        };
        if v == self.config.duo.zoom {
            return false;
        }
        self.config.duo.zoom = v;
        self.duo_update_layout();
        true
    }
    fn duo_update_layout(&mut self) {
        let d = &self.config.duo;
        let z = rd::ZOOMS[d.zoom.min(6) as usize];
        if self.ui.menu.zoom != z || self.ui.menu.compact != d.compact {
            self.ui.menu.zoom = z;
            self.ui.menu.compact = d.compact;
            if let Some(i) = self
                .ui
                .menu
                .page_mut("duo_interface")
                .and_then(|p| p.items.iter_mut().find(|i| i.id == "d_zoom"))
            {
                set_duo_value(i, d.zoom)
            }
            self.ui.mark_dirty();
        }
    }
    fn road_refresh(&mut self, page: &str) {
        let (msg, back) = rd::status();
        let msg = match (msg, page) {
            ("Ожидание", "duo_routes") => "Поставьте метку на карте",
            ("Ожидание", "duo_garage") => "Выберите машину",
            _ => msg,
        };
        let d = &self.config.duo;
        let fav = d.favorite.and_then(rd::name);
        let spot = d.places[d.spot as usize];
        let here = rd::here();
        let condition = rd::current(std::time::Instant::now()).body;
        let mut changed = false;
        if let Some(p) = self.ui.menu.page_mut(page) {
            for i in &mut p.items {
                let before = i.clone();
                match i.id.as_str() {
                    "d_vehicle_result" | "d_route_result" | "garage_result" => duo_label(i, msg),
                    "d_undo" => i.enabled = back,
                    "d_pos" => duo_label(
                        i,
                        &here.map_or_else(|| "—".into(), |p| rd::point_text(Some(p))),
                    ),
                    "d_point" => duo_label(i, &rd::point_text(spot)),
                    "d_to_spot" => i.enabled = spot.is_some(),
                    "d_fav" => {
                        i.enabled = fav.is_some();
                        i.label = fav.map_or_else(
                            || "Вызвать избранную".to_string(),
                            |n| format!("Вызвать  ·  {n}"),
                        );
                    }
                    "d_show" => duo_label(i, rd::preview_text()),
                    "d_body" => duo_label(
                        i,
                        &condition.map_or_else(|| "—".into(), |v| format!("{v}%")),
                    ),
                    _ => {}
                }
                changed |= *i != before;
            }
        }
        if changed {
            self.ui.mark_dirty()
        }
    }
    pub(crate) fn road_action(&mut self, id: &str, fx: &mut MenuSideEffects) {
        use rd::Action::*;
        let d = &mut self.config.duo;
        let slot = d.spot as usize;
        let spawn_opts=rd::SpawnOptions{place:d.spawn_place,inside:d.spawn_inside,replace:d.spawn_replace,limit:d.spawn_limit};
        let op = match id {
            "d_pin" => Some(Pin),
            "d_undo" => Some(Undo),
            "d_to_spot" => d.places[slot].map(Spot),
            "d_spawn" => rd::key(d.car_category, d.car_model).map(|k| SpawnConfigured(k,d.distance,spawn_opts)),
            "d_fav" => d.favorite.map(|k| SpawnConfigured(k,d.distance,spawn_opts)),
            "d_spawn_delete_last"=>Some(DeleteSpawned(false)),
            "d_spawn_delete_all"=>Some(DeleteSpawned(true)),
            "d_repair" => Some(Repair),
            "d_fill" => Some(Refuel),
            "d_bottle" => Some(Nitro),
            "d_stop" => Some(Stop),
            "d_flip" => Some(Upright),
            "d_star" => {
                d.favorite = rd::key(d.car_category, d.car_model);
                fx.save_config = true;
                rd::say("Избранная модель сохранена");
                None
            }
            "d_save_spot" => {
                if let Some(p) = rd::here() {
                    d.places[slot] = Some(p);
                    fx.save_config = true;
                    rd::say("Место сохранено")
                } else {
                    rd::say("Дождитесь загрузки мира")
                }
                None
            }
            _ => None,
        };
        if let Some(op) = op {
            if self.session.is_connecting() || (self.session.is_connected() && !self.duo_live()) {
                rd::say("Доступно в сюжете и кооперативе")
            } else if !rd::queue(op) {
                rd::say("Дождитесь конца операции")
            }
        }
        self.duo_refresh();
    }
}
