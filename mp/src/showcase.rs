// SPDX-License-Identifier: GPL-3.0-or-later
//! Game-thread local garage preview. Only one outstanding request. A late
//! completion still goes through identity checks and retirement after F11.
use super::*;
use vicelink_game::vehicle::spawn::{
    destroy_vehicle_checked, preview_key, request_preview, take_previews,
};

#[derive(Clone, Copy)]
struct Ghost {
    raw: u64,
    key: (u32, u64),
}
impl Ghost {
    fn present(self, w: &World) -> bool {
        preview_key(self.raw, w.r) == Some(self.key)
    }
    fn occupied(self, w: &World) -> bool {
        if w.get(w.r.current_vehicle) == Some(self.raw) {
            return true;
        }
        let seats = read_vehicle_seats(w.g, w.base, w.r, None, None, self.raw);
        seats.driver.is_some() || seats.occupants.iter().any(Option::is_some)
    }
    fn style(self, w: &World, display: bool) -> bool {
        if !self.present(w) {
            return false;
        }
        let Some(v) = w.target(self.raw, true) else {
            return false;
        };
        let h = Handle(v.handle);
        let held = w.hold(v.handle, display);
        let collision = w
            .call(
                rva::SET_ENTITY_COLLISION,
                &[h, Bool(!display), Bool(!display), Bool(false)],
            )
            .is_some();
        let opacity = if display {
            w.call(0x03C12E30, &[h, Arg::I32(165), Bool(false)])
        } else {
            w.call(0x03C11D20, &[h])
        };
        held && collision && opacity.is_some()
    }
    fn retire(self, w: &World, styled: bool) {
        if !self.present(w) {
            return;
        }
        if styled {
            self.style(w, false);
        }
        if !self.occupied(w) && self.present(w) {
            let _ = destroy_vehicle_checked(
                w.g,
                w.base,
                w.r,
                None,
                self.raw,
                w.get(w.r.current_vehicle),
            );
        }
    }
}
#[derive(Default)]
pub(super) struct Showcase {
    selected: Option<u64>,
    next: Option<Instant>,
    pending: Option<(u32, u64, Instant)>,
    ghost: Option<Ghost>,
    blocked: bool,
}
impl Showcase {
    fn place(w: &World) -> Option<([f32; 3], f32)> {
        let p = w.player()?;
        if w.busy() || !w.alive(p) {
            return None;
        }
        let v = if w.aboard(p) { w.driver(p)? } else { p };
        let [a, b, c] = entity::read_velocity(w.g, w.base, w.r, v.raw)?;
        if !a.hypot(b).hypot(c).is_finite() || a.hypot(b).hypot(c) > 0.8 {
            return None;
        }
        let mut pos = road::spawn_at(v.mat.pos, v.mat.forward, 0)?;
        pos[2] = w.floor(pos).filter(|z| (*z - pos[2]).abs() <= 4.)? + 0.65;
        Some((pos, v.mat.heading_rad() + 0.95))
    }
    pub(super) fn tick(&mut self, w: &World, now: Instant, allowed: bool) {
        let want = road::display();
        if self.selected != want {
            self.blocked = false;
            self.selected = want;
            self.next = want.map(|_| now + Duration::from_millis(550));
            road::preview_status(if want.is_some() {
                "Задержитесь на модели"
            } else {
                "Выберите модель"
            });
        }
        if want.is_none() && self.pending.is_none() && self.ghost.is_none() {
            return;
        }
        if road::queued() {
            self.blocked = true;
            road::preview_status("Предпросмотр завершён")
        }
        let key = want.filter(|_| allowed && !self.blocked);
        if let Some(g) = self.ghost
            && (key != Some(g.key.1)
                || !g.present(w)
                || g.occupied(w)
                || self.next.is_none_or(|t| t <= now) && Self::place(w).is_none())
        {
            self.ghost = None;
            g.retire(w, true);
            self.next = Some(now + Duration::from_millis(550));
        }
        if self.ghost.is_some() {
            if self.next.is_none_or(|t| t <= now) {
                self.next = Some(now + Duration::from_millis(200))
            }
            return;
        }
        if let Some((id, k, since)) = self.pending {
            if now.saturating_duration_since(since) > Duration::from_secs(12) {
                road::preview_status("Модель ещё не загружена")
            }
            for (i, raw) in take_previews() {
                if i != id {
                    continue;
                }
                self.pending = None;
                let Some(signature) = preview_key(raw, w.r).filter(|q| q.1 == k) else {
                    self.blocked = key == Some(k);
                    road::preview_status("Нет предпросмотра для модели");
                    continue;
                };
                let g = Ghost {
                    raw,
                    key: signature,
                };
                if key != Some(k) || Self::place(w).is_none() || g.occupied(w) {
                    g.retire(w, false);
                    continue;
                }
                if g.style(w, true) {
                    self.ghost = Some(g);
                    self.next = Some(now + Duration::from_millis(200));
                    road::preview_status("Модель показана перед вами");
                } else {
                    g.retire(w, true);
                    self.blocked = true;
                    road::preview_status("Нет предпросмотра для модели")
                }
            }
            return;
        }
        let Some(k) = key else { return };
        if self.next.is_some_and(|t| now < t) {
            return;
        }
        self.next = Some(now + Duration::from_millis(550));
        let Some((p, yaw)) = Self::place(w) else {
            road::preview_status("Остановитесь на ровном месте");
            return;
        };
        if let Some(id) = request_preview(w.g, w.base, w.r, k, p, yaw) {
            self.pending = Some((id, k, now));
            road::preview_status("Загрузка модели…");
        } else {
            self.blocked = true;
            road::preview_status("Нет предпросмотра для модели")
        }
    }
}
