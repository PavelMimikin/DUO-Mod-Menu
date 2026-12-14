// SPDX-License-Identifier: GPL-3.0-or-later
// DUO 2.0. Included in layout.rs so the dial uses the same atlas and GPU batch as F11.
use crate::model::SpeedHud;

fn duo_digit(b: &mut QuadBuilder<'_>, x: f32, y: f32, s: f32, n: u16, ink: Rgba) {
    // Seven rounded strokes, set on a 32 x 54 grid. No additional font is required.
    let bits = [
        0x3f_u8, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f,
    ][(n % 10) as usize];
    for (i, (left, top, w, h)) in [
        (3., 0., 26., 6.),
        (26., 3., 6., 22.),
        (26., 29., 6., 22.),
        (3., 48., 26., 6.),
        (0., 29., 6., 22.),
        (0., 3., 6., 22.),
        (3., 24., 26., 6.),
    ]
    .into_iter()
    .enumerate()
    {
        if bits & (1 << i) != 0 {
            b.push_round_rect(x + left * s, y + top * s, w * s, h * s, s * 1.7, ink);
        }
    }
}

fn duo_bounds(d: &SpeedHud, vw: f32, vh: f32, scale: f32) -> Option<(f32, f32, f32, f32)> {
    if vw < 240. || vh < 160. {
        return None;
    }
    let width = if d.stats { 408. } else { 238. };
    let height = if d.odometer.is_some() {
        136.
    } else if d.segments.is_some() || d.stats {
        110.
    } else {
        86.
    };
    let s = (scale * [0.82, 1., 1.16, 1.35][d.size.min(3) as usize])
        .min(vw / (width + 40.))
        .min(vh / (height + 40.));
    let g = [
        14., 24., 36., 48., 64., 80., 100., 125., 155., 190., 230., 280., 340.,
    ];
    let w = width * s;
    let h = height * s;
    let margin = (12. * s).max(4.);
    let dx = (g[d.inset.min(12) as usize] * scale).clamp(margin, (vw - w - margin).max(margin));
    let x = if d.left { dx } else { vw - w - dx };
    let y =
        (vh - h - g[d.lift.min(12) as usize] * scale).clamp(margin, (vh - h - margin).max(margin));
    Some((x.round(), y.round(), w, h))
}

fn draw_duo_meter(b: &mut QuadBuilder<'_>, d: &SpeedHud, vw: f32, vh: f32, scale: f32) {
    let Some((x, y, w, h)) = duo_bounds(d, vw, vh, scale) else {
        return;
    };
    let s = w / if d.stats { 408. } else { 238. };
    let alpha = [145, 204, 238, 255][d.opacity.min(3) as usize];
    let (cr, cg, cb) = if d.warning {
        (255, 97, 82)
    } else {
        [
            (76, 238, 216),
            (255, 167, 84),
            (255, 128, 172),
            (167, 148, 255),
            (197, 248, 99),
        ][d.theme.min(4) as usize]
    };
    let accent = Rgba::new(cr, cg, cb, 255);
    let white = Rgba::new(246, 250, 255, 255);
    let r = 17. * s;
    b.push_shadow(x, y, w, h, r, 10. * s, 3. * s, Rgba::new(0, 0, 9, 92));
    b.push_gradient(
        x,
        y,
        w,
        h,
        r,
        Rgba::new(18, 30, 46, alpha),
        Rgba::new(5, 11, 22, alpha),
    );
    b.push_outline(x, y, w, h, r, s.max(1.), Rgba::new(186, 226, 255, 49));
    let value = d.value.min(999);
    for (i, q) in [100, 10, 1].into_iter().enumerate() {
        let ink = if q > 1 && value < q {
            Rgba::new(188, 214, 238, 33)
        } else if d.warning {
            accent
        } else {
            white
        };
        duo_digit(
            b,
            x + (17. + 40. * i as f32) * s,
            y + 15. * s,
            s,
            value / q,
            ink,
        );
    }
    b.push_round_rect(
        x + 145. * s,
        y + 15. * s,
        2. * s,
        54. * s,
        s,
        Rgba::new(220, 242, 255, 44),
    );
    let ux = x + 161. * s;
    let uy = y + if d.peak.is_some() || d.preview {
        15.
    } else {
        28.
    } * s;
    b.push_round_rect(ux, uy, 61. * s, 26. * s, 7. * s, accent);
    let units = if d.units_mph {
        "МИЛЬ/Ч"
    } else {
        "КМ/Ч"
    };
    let font = if d.units_mph { 12. * s } else { 16. * s };
    let ext = b.atlas().measure_text(font, units);
    b.push_text(
        (ux + (61. * s - ext.width) / 2.).round(),
        (uy + (26. * s - ext.height) / 2.).round(),
        font,
        units,
        Rgba::new(7, 15, 28, 255),
        false,
    );
    if d.preview || d.peak.is_some() {
        let text = if d.preview {
            "ДЕМО".to_string()
        } else {
            format!("ПИК {}", d.peak.unwrap_or_default())
        };
        let font = 14. * s;
        let ext = b.atlas().measure_text(font, &text);
        b.push_text(
            (ux + (61. * s - ext.width) * 0.5).round(),
            (y + 59. * s - ext.height / 2.).round(),
            font,
            &text,
            if d.preview {
                accent
            } else {
                Rgba::new(196, 213, 231, 255)
            },
            false,
        );
    }
    if d.stats {
        b.push_rect(
            x + 236. * s,
            y + 13. * s,
            1.25 * s,
            83. * s,
            Rgba::new(167, 201, 245, 55),
        );
        let pct = |n: Option<u8>| n.map_or_else(|| "—".to_string(), |v| format!("{}%", v.min(100)));
        let nos = match d.info.nitro {
            Some(0) => "Нет",
            Some(1) => "Есть",
            Some(2) => "Вкл",
            _ => "—",
        };
        let warn = Rgba::new(255, 132, 90, 255);
        let rows = [
            (
                "nitro",
                "Нитро",
                nos.to_owned(),
                if d.info.nitro == Some(2) {
                    accent
                } else {
                    Rgba::new(191, 176, 255, 255)
                },
            ),
            (
                "fuel",
                "Бензин",
                pct(d.info.fuel),
                if d.info.fuel.is_some_and(|p| p <= 15) {
                    warn
                } else {
                    Rgba::new(100, 231, 211, 255)
                },
            ),
            (
                "motor",
                "Мотор",
                pct(d.info.engine),
                if d.info.engine.is_some_and(|p| p < 40) {
                    warn
                } else {
                    Rgba::new(138, 205, 255, 255)
                },
            ),
        ];
        for (i, (pic, name, value, color)) in rows.into_iter().enumerate() {
            let ty = y + (16. + 30. * i as f32) * s;
            let col = if value == "—" || value == "Нет" {
                t::MUTED
            } else {
                color
            };
            duo_symbol(b, pic, x + 250. * s, ty, 17. * s, col);
            b.push_text(x + 275. * s, ty, 14. * s, name, t::TEXT2, false);
            let tx = x + w - 16. * s - b.atlas.measure_text(15. * s, &value).width;
            b.push_text(tx, ty, 15. * s, &value, col, false);
        }
    }
    if let Some(tenths) = d.odometer {
        let units = if d.units_mph { "ми" } else { "км" };
        let line = format!("Путь   {},{} {}", tenths / 10, tenths % 10, units);
        b.push_rect(
            x + 17. * s,
            y + 102. * s,
            w - 34. * s,
            s,
            Rgba::new(167, 201, 245, 56),
        );
        b.push_text(x + 17. * s, y + 110. * s, 14. * s, &line, t::TEXT2, false);
    }
    if let Some(lit) = d.segments {
        for j in 0..24 {
            let color = if j < lit {
                if j >= 20 {
                    Rgba::new(255, 108, 96, 255)
                } else {
                    accent
                }
            } else {
                Rgba::new(191, 220, 246, 52)
            };
            let height = if j % 6 == 5 { 11. } else { 7. };
            b.push_round_rect(
                x + (17. + 8.62 * j as f32) * s,
                y + (89. - height) * s,
                6.1 * s,
                height * s,
                1.5 * s,
                color,
            );
        }
    }
}

#[cfg(test)]
mod duo_preview {
    use super::*;
    fn model() -> SpeedHud {
        SpeedHud {
            value: 128,
            peak: Some(176),
            left: false,
            stats: true,
            odometer: Some(137),
            info: crate::model::CarInfo {
                fuel: Some(64),
                engine: Some(91),
                body: Some(100),
                nitro: Some(2),
            },
            units_mph: false,
            warning: false,
            theme: 0,
            size: 1,
            lift: 2,
            inset: 1,
            opacity: 1,
            preview: false,
            segments: Some(13),
        }
    }
    #[test]
    fn duo_meter_fits_viewport() {
        let atlas = FontAtlas::builtin();
        for (w, h) in [
            (800., 600.),
            (1280., 720.),
            (1920., 1080.),
            (3440., 1440.),
            (3840., 2160.),
        ] {
            for size in 0..4 {
                for lift in 0..13 {
                    for inset in 0..13 {
                        let mut b = QuadBuilder::new(&atlas);
                        b.view = [w, h];
                        let d = SpeedHud {
                            size,
                            lift,
                            inset,
                            ..model()
                        };
                        draw_duo_meter(&mut b, &d, w, h, resolution_scale(h as u32));
                        assert!((85..280).contains(&b.quads.len()));
                        assert!(b.quads.iter().all(|q| q.pos_px[0] >= 0.
                            && q.pos_px[1] >= 0.
                            && q.pos_px[0] + q.size_px[0] <= w + 0.1
                            && q.pos_px[1] + q.size_px[1] <= h + 0.1));
                    }
                }
            }
        }
    }
    #[test]
    fn render_duo_meter() {
        let Ok(dest) = std::env::var("DUO_PREVIEW") else {
            return;
        };
        let atlas = FontAtlas::builtin();
        let (w, h) = (1024, 490);
        let mut b = QuadBuilder::new(&atlas);
        b.view = [w as f32, h as f32];
        let mut scene = crate::preview::Canvas::scene(w, h);
        let d = SpeedHud {
            lift: 2,
            inset: 2,
            ..model()
        };
        draw_duo_meter(&mut b, &d, w as f32, h as f32, 1.85);
        scene.draw(&b.quads, &atlas, None);
        std::fs::write(dest, scene.png()).unwrap();
    }
}
