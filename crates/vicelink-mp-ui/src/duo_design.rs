// SPDX-License-Identifier: GPL-3.0-or-later
// Small, self-contained instrument and menu pictograms. Each row is 12 logical pixels.
fn duo_symbol(b: &mut QuadBuilder<'_>, id: &str, x: f32, y: f32, w: f32, col: Rgba) {
    let rows: [u16; 12] = match id {
        "host" | "players" => [
            0, 0x390, 0x7b8, 0x7b8, 0x390, 0, 0x39c, 0x7de, 0xfff, 0xe77, 0xc33, 0,
        ],
        "duo_home_world" => [
            0x0f0, 0x3fc, 0x66e, 0xc73, 0xe33, 0xf03, 0x7cb, 0x1fb, 0x18e, 0x19e, 0xfc, 0x70,
        ],
        "duo_home_story" => [
            0x1f8, 0x7fe, 0x402, 0x402, 0x53a, 0x402, 0x53a, 0x402, 0x53a, 0x402, 0x402, 0x7fe,
        ],
        "profile" => [
            0xf0, 0x198, 0x198, 0x198, 0xf0, 0, 0x1f8, 0x30c, 0x606, 0x606, 0x7fe, 0,
        ],
        "duo_home_speed" => [
            0, 0xf0, 0x30c, 0x606, 0x813, 0x831, 0xa65, 0x8e1, 0x8c1, 0xc03, 0x60e, 0,
        ],
        "settings" => [
            0, 0x180, 0xfff, 0x180, 0, 0x18, 0xfff, 0x18, 0, 0x300, 0xfff, 0x300,
        ],
        "garage" => [
            0, 0x1f8, 0x30c, 0x606, 0x606, 0xfff, 0xfff, 0x99b, 0xfff, 0xfff, 0x606, 0x606,
        ],
        "routes" => [
            0xf0, 0x30c, 0x606, 0x666, 0x666, 0x606, 0x30c, 0x198, 0x090, 0x060, 0x060, 0,
        ],
        "interface" => [
            0, 0xfff, 0x801, 0x801, 0x801, 0x801, 0x801, 0xfff, 0x060, 0x060, 0x1f8, 0,
        ],
        "join" => [
            0x0f0, 0x30c, 0x402, 0x0f0, 0x30c, 0x402, 0x0f0, 0x108, 0, 0x060, 0x060, 0,
        ],
        "host_settings" => [
            0x060, 0x1f8, 0x7fe, 0x402, 0x412, 0x422, 0x54a, 0x482, 0x204, 0x108, 0x090, 0x060,
        ],
        "chat" => [
            0, 0x7fe, 0xc03, 0x801, 0x999, 0x999, 0x801, 0xc03, 0x67e, 0x380, 0x300, 0x200,
        ],
        "leave" => [
            0x7e0, 0x600, 0x610, 0x618, 0x60c, 0x6ff, 0x6ff, 0x60c, 0x618, 0x610, 0x600, 0x7e0,
        ],
        "nitro" => [
            0x018, 0x038, 0x070, 0x0e0, 0x1e0, 0x3fe, 0x7fc, 0x078, 0x070, 0x0e0, 0x1c0, 0x180,
        ],
        "fuel" => [
            0x7c0, 0x7d0, 0x458, 0x44c, 0x7c6, 0x7fa, 0x7ca, 0x7ca, 0x7ce, 0x7c0, 0xfe0, 0xfe0,
        ],
        "motor" => [
            0, 0x1f0, 0x040, 0x3fc, 0x204, 0xa06, 0xe06, 0xa06, 0x204, 0x13c, 0x0e0, 0,
        ],
        _ => [0, 0, 0, 0, 0x777, 0x777, 0x777, 0, 0, 0, 0, 0],
    };
    let cell = w / 12.;
    for (j, m) in rows.iter().enumerate() {
        let mut i = 0;
        while i < 12 {
            if m & (1 << (11 - i)) == 0 {
                i += 1;
                continue;
            }
            let start = i;
            while i < 12 && m & (1 << (11 - i)) != 0 {
                i += 1
            }
            let x0 = (x + start as f32 * cell).round();
            let y0 = (y + j as f32 * cell).round();
            b.push_rect(
                x0,
                y0,
                (x + i as f32 * cell - x0).round().max(1.),
                (y + (j + 1) as f32 * cell - y0).round().max(1.),
                col,
            );
        }
    }
}

fn duo_tiles(
    b: &mut QuadBuilder<'_>,
    menu: &Menu,
    page: &MenuPage,
    vw: f32,
    vh: f32,
    s: f32,
) -> Rect {
    let compact = menu.compact;
    let rows = page.items.len().div_ceil(3);
    let tile_h = if compact { 58. } else { 104. };
    let h = 92. + rows as f32 * (tile_h + 10.) + 57.;
    let s = s.min((vh - 16.) / (h + 24.)).min(vw / 812.);
    let w = (762. * s).round();
    let (full, panel) = menu_frame(b, menu, w, (h * s).round(), vw, vh, s);
    let x = panel.x + 20. * s;
    let y = panel.y;
    let mint = t::ACCENT;
    let lilac = Rgba::new(192, 174, 255, 255);
    let peach = Rgba::new(255, 191, 137, 255);
    let blue = Rgba::new(126, 201, 255, 255);
    let rose = Rgba::new(255, 135, 157, 255);
    let dark = Rgba::new(7, 28, 37, 255);
    b.push_round_rect(x, y + 17. * s, 49. * s, 21. * s, 6. * s, mint);
    b.push_text(x + 10. * s, y + 20. * s, 13. * s, "DUO", dark, false);
    b.push_text(
        x + 60. * s,
        y + 21. * s,
        12. * s,
        "2.3 RU   /   ИГРОВОЕ МЕНЮ",
        t::TEXT2,
        false,
    );
    b.push_text(x, y + 45. * s, 27. * s, &page.title, t::TEXT, false);
    let session = page.items.iter().any(|i| i.id == "host" && i.detail.starts_with("В игре"));
    let status = if session {
        "В СЕССИИ"
    } else {
        "ВНЕ СЕССИИ"
    };
    let col = if session { mint } else { t::MUTED };
    let px = 12. * s;
    let tx = panel.right() - 20. * s - b.atlas.measure_text(px, status).width;
    b.push_round_rect(tx - 16. * s, y + 24. * s, 7. * s, 7. * s, 4. * s, col);
    b.push_text(tx, y + 20. * s, px, status, col, false);
    let tw = ((w - 60. * s) / 3.).floor();
    for (i, item) in page.items.iter().enumerate() {
        let xx = (x + (i % 3) as f32 * (tw + 10. * s)).round();
        let yy = (y + (91. + (i / 3) as f32 * (tile_h + 10.)) * s).round();
        let sel = i == page.selected && item.is_selectable();
        let r = 12. * s;
        let th = (tile_h * s).round();
        let c = if !item.enabled {
            t::DISABLED
        } else {
            match item.id.as_str() {
                "garage" | "duo_home_speed" | "routes" => peach,
                "duo_home_story" | "duo_home_world" | "profile" => lilac,
                "leave" => rose,
                "settings" | "interface" | "extras" | "host_settings" => blue,
                _ => mint,
            }
        };
        if sel {
            b.push_gradient(xx, yy, tw, th, r, c, t::alpha(c, 226));
            b.push_outline(xx, yy, tw, th, r, 1.3 * s, Rgba::new(239, 255, 252, 131));
        } else {
            b.push_gradient(
                xx,
                yy,
                tw,
                th,
                r,
                Rgba::new(34, 45, 63, 247),
                Rgba::new(25, 34, 49, 247),
            );
            b.push_outline(xx, yy, tw, th, r, s.max(1.), Rgba::new(151, 187, 224, 31));
        }
        let title = if sel {
            dark
        } else if item.enabled {
            t::TEXT
        } else {
            t::DISABLED
        };
        let secondary = if sel {
            Rgba::new(23, 52, 63, 255)
        } else if item.enabled {
            t::TEXT2
        } else {
            t::DISABLED
        };
        duo_symbol(
            b,
            &item.id,
            xx + 16. * s,
            yy + if compact { 18. } else { 13. } * s,
            22. * s,
            if sel { dark } else { c },
        );
        let dx = if compact { 51. } else { 15. };
        let px = if compact { 16. } else { 18. } * s;
        let text = b
            .atlas
            .truncate_to_width(px, &item.label, tw - (dx + 10.) * s);
        b.push_text(
            xx + dx * s,
            yy + if compact { 19. } else { 44. } * s,
            px,
            &text,
            title,
            false,
        );
        if !compact {
            let tag = format!("{:02}", i + 1);
            b.push_text(
                xx + tw - 33. * s,
                yy + 15. * s,
                12. * s,
                &tag,
                if sel { dark } else { t::MUTED },
                false,
            );
            let detail = b
                .atlas
                .truncate_to_width(14. * s, &item.detail, tw - 24. * s);
            b.push_text(
                xx + 15. * s,
                yy + 71. * s,
                14. * s,
                &detail,
                secondary,
                false,
            );
        }
    }
    draw_revamp_footer(
        b,
        panel,
        20. * s,
        panel.bottom() - 46. * s,
        46. * s,
        menu,
        page,
        s,
    );
    full
}
