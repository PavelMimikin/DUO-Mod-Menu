// SPDX-License-Identifier: GPL-3.0-or-later
//! DUO 2.3 RU. Only the host's session rules travel over the network.
//! Local camera, HUD and personal appearance always stay local.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};
use vicelink_mp_ui::model::SpeedHud;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cockpit: u8,
    pub hour: u8,
    pub minute_slot: u8,
    pub weather_index: u8,
    pub mode: u8,
    /// Configurable navigation and action shortcuts. Bit 8 means Ctrl+key for shortcuts only.
    pub nav_keys: [u32; 6],
    pub shortcuts: [u32; 8],
    pub autosave: bool,
    pub pings: bool,
    pub chime: bool,
    pub near: u8,
    pub god: bool,
    pub regen: bool,
    pub armor: bool,
    pub car_god: bool,
    pub auto_fuel: bool,
    pub follow: u8,
    pub gap: u8,
    pub passenger: bool,
    pub showcase: bool,
    pub left: bool,
    pub stats: bool,
    pub trip: bool,
    pub zoom: u8,
    pub compact: bool,
    pub radar: u8,
    pub radar_key: bool,
    pub car_category: u8,
    pub car_model: u8,
    pub distance: u8,
    pub spot: u8,
    pub places: [Option<[i32; 3]>; 5],
    pub hotnav: bool,
    pub favorite: Option<u64>,
    pub speed: bool,
    pub mph: bool,
    pub theme: u8,
    pub size: u8,
    pub lift: u8,
    pub inset: u8,
    pub opacity: u8,
    pub bar: bool,
    pub record: bool,
    pub limit: u8,
    pub smooth: bool,
    pub hide_movies: bool,
    pub mission_tips: bool,
    pub ready_alerts: bool,
    pub interval: u8,
    pub rules: Rules,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            cockpit: 2,
            hour: 12,
            minute_slot: 0,
            weather_index: 0,
            mode: 0,
            nav_keys: [0x26,0x28,0x25,0x27,0x0D,0x08],
            shortcuts: [0x21,0x22,0x130,0x123,0x72,0x150,0x09,0x109],
            autosave: true,
            pings: true,
            chime: true,
            near: 1,
            god: false,
            regen: false,
            armor: false,
            car_god: false,
            auto_fuel: false,
            follow: 0,
            gap: 0,
            passenger: true,
            showcase: false,
            left: false,
            stats: true,
            trip: false,
            zoom: 2,
            compact: false,
            radar: 0,
            radar_key: true,
            car_category: 0,
            car_model: 0,
            distance: 1,
            spot: 0,
            places: [None; 5],
            hotnav: false,
            favorite: None,
            speed: true,
            mph: false,
            theme: 0,
            size: 1,
            lift: 2,
            inset: 2,
            opacity: 1,
            bar: true,
            record: true,
            limit: 0,
            smooth: true,
            hide_movies: true,
            mission_tips: true,
            ready_alerts: true,
            interval: 1,
            rules: Rules::DEFAULT,
        }
    }
}
impl Settings {
    pub fn from_ini(value: &str) -> Self {
        let mut d: Self = serde_json::from_str(value).unwrap_or_default();
        d.theme = d.theme.min(4);
        d.size = d.size.min(3);
        // Old lift/inset were measured from the left and above the radar. Reset only placement.
        if !serde_json::from_str::<serde_json::Value>(value)
            .ok()
            .is_some_and(|v| v.get("cockpit").and_then(|n| n.as_u64()) == Some(2))
        {
            d.lift = 2;
            d.inset = 2;
            d.left = false;
        }
        d.cockpit = 2;
        d.hour = d.hour.min(23);
        d.minute_slot = d.minute_slot.min(11);
        d.weather_index = d.weather_index.min(150);
        d.mode = d.mode.min(1); // migrate the retired training mode to free roam
        let defaults = Self::default();
        for (i,key) in d.nav_keys.iter_mut().enumerate() {
            if !crate::input::is_nav_bindable_vk(*key) { *key=defaults.nav_keys[i]; }
        }
        for (i,key) in d.shortcuts.iter_mut().enumerate() {
            if *key>0x1FE || !crate::input::is_bindable_vk(*key&0xff) { *key=defaults.shortcuts[i]; }
        }
        d.follow = d.follow.min(2);
        d.near = d.near.min(2);
        d.gap = d.gap.min(2);
        d.lift = d.lift.min(12);
        d.inset = d.inset.min(12);
        d.zoom = d.zoom.min(6);
        d.radar = d.radar.min(4);
        d.spot = d.spot.min(4);
        d.car_category = d.car_category.min(8);
        d.distance = d.distance.min(2);
        if crate::road::key(d.car_category, d.car_model).is_none() {
            d.car_model = 0
        }
        d.favorite = d.favorite.filter(|k| crate::road::known(*k));
        d.places = d
            .places
            .map(|p| p.filter(|v| crate::road::decode(*v).is_some()));
        d.opacity = d.opacity.min(3);
        d.limit = d.limit.min(6);
        d.interval = d.interval.min(3);
        d.rules = Rules::decode(d.rules.encode());
        d
    }
    pub fn apply(&self) {
        ENABLED.store(self.speed, Release);
        RADAR.store(self.radar.min(4) as u16, Release);
        let mut r = self.rules;
        r.free = self.mode != 0;
        HOST_RULES.store(r.encode(), Release);
        OPTIONS.store(
            self.god as u32
                | (self.regen as u32) << 1
                | (self.armor as u32) << 2
                | (self.car_god as u32) << 3
                | (self.auto_fuel as u32) << 4
                | (self.pings as u32) << 5
                | (self.chime as u32) << 6
                | (self.near as u32) << 7,
            Release,
        );
        INTERVAL.store([1, 3, 5, 15][self.interval.min(3) as usize], Release);
        TIPS.store(self.mission_tips, Release);
        ALERTS.store(self.ready_alerts, Release);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub scenes: bool,
    pub steps: bool,
    pub skip: bool,
    pub dialogue: bool,
    pub wait: u8,
    pub traffic: u8,
    pub walkers: u8,
    pub trains: bool,
    pub exact: bool,
    pub protect: bool,
    pub free: bool,
}
impl Default for Rules {
    fn default() -> Self {
        Self::DEFAULT
    }
}
impl Rules {
    pub const DEFAULT: Self = Self {
        scenes: true,
        steps: true,
        skip: true,
        dialogue: true,
        wait: 3,
        traffic: 0,
        walkers: 0,
        trains: true,
        exact: true,
        protect: true,
        free: false,
    };
    pub const MAX: u16 = 0x3fff;
    pub const fn encode(self) -> u16 {
        self.scenes as u16
            | (self.steps as u16) << 1
            | (self.skip as u16) << 2
            | (self.dialogue as u16) << 3
            | ((self.wait & 3) as u16) << 4
            | ((self.traffic & 3) as u16) << 6
            | ((self.walkers & 3) as u16) << 8
            | (self.trains as u16) << 10
            | (self.exact as u16) << 11
            | (self.protect as u16) << 12
            | (self.free as u16) << 13
    }
    pub const fn decode(v: u16) -> Self {
        Self {
            scenes: v & 1 != 0,
            steps: v & 2 != 0,
            skip: v & 4 != 0,
            dialogue: v & 8 != 0,
            wait: ((v >> 4) & 3) as u8,
            traffic: ((v >> 6) & 3) as u8,
            walkers: ((v >> 8) & 3) as u8,
            trains: v & 1024 != 0,
            exact: v & 2048 != 0,
            protect: v & 4096 != 0,
            free: v & 8192 != 0,
        }
    }
    pub fn timeout(self) -> u64 {
        [15_000, 30_000, 45_000, 60_000][self.wait as usize]
    }
}
static OPTIONS: AtomicU32 = AtomicU32::new(224);
pub fn options() -> u32 {
    OPTIONS.load(Acquire)
}
static BOT: AtomicU16 = AtomicU16::new(0);
static BOT_CMD: AtomicU16 = AtomicU16::new(0);
pub fn bot_status() -> u16 {
    BOT.load(Acquire)
}
pub fn bot_update(s: u16) {
    BOT.store(s, Release)
}
pub fn bot_cmd(n: u16) {
    BOT_CMD.store(n, Release)
}
pub fn take_bot() -> u16 {
    BOT_CMD.swap(0, AcqRel)
}
static WRITE: AtomicBool = AtomicBool::new(false);
pub fn request_save() {
    WRITE.store(true, Release)
}
pub fn take_save() -> bool {
    WRITE.swap(false, AcqRel)
}
static ENABLED: AtomicBool = AtomicBool::new(true);
static RADAR: AtomicU16 = AtomicU16::new(0);
pub fn radar() -> u8 {
    RADAR.load(Acquire).min(4) as u8
}
pub fn meter_enabled() -> bool {
    ENABLED.load(Acquire)
}
static HOST_RULES: AtomicU16 = AtomicU16::new(Rules::DEFAULT.encode());
static RULES: AtomicU16 = AtomicU16::new(Rules::DEFAULT.encode());
static INTERVAL: AtomicU16 = AtomicU16::new(3);
static TIPS: AtomicBool = AtomicBool::new(true);
static ALERTS: AtomicBool = AtomicBool::new(true);
static REFRESH: AtomicBool = AtomicBool::new(false);
static PARTNER: AtomicU32 = AtomicU32::new(0);
static SELF_READY: AtomicBool = AtomicBool::new(false);
static LOCAL_JOB: AtomicU32 = AtomicU32::new(0);
static REMOTE_JOB: AtomicU32 = AtomicU32::new(0);
pub fn my_mission(hash: u32) {
    LOCAL_JOB.store(hash, Release);
}
pub fn other_mission(hash: u32) {
    REMOTE_JOB.store(hash, Release);
}
pub fn same_mission() -> Option<bool> {
    let a = LOCAL_JOB.load(Acquire);
    let b = REMOTE_JOB.load(Acquire);
    (a != 0 && b != 0).then_some(a == b)
}
static LAST_SKY: AtomicU32 = AtomicU32::new(0);
static SYNCED: AtomicBool = AtomicBool::new(false);
pub fn reset_session() {
    RULES.store(Rules::DEFAULT.encode(), Release);
    REFRESH.store(false, Release);
    SYNCED.store(false, Release);
    LAST_SKY.store(0, Release);
    my_mission(0);
    other_mission(0);
    reset_ready();
    if let Ok(mut f) = SPEED.lock() {
        *f = SpeedFeed::default();
    }
}
pub fn reset_ready() {
    PARTNER.store(0, Release);
    SELF_READY.store(false, Release);
}
pub fn ready() -> bool {
    SELF_READY.load(Acquire)
}
pub fn partner_ready() -> bool {
    PARTNER.load(Acquire) != 0
}
pub fn mark_ready(value: bool) {
    if crate::coop::active() && crate::coop::duo_command(format!("/duoready {}", u8::from(value))) {
        SELF_READY.store(value, Release);
    }
}
pub fn partner(id: u16, yes: bool) {
    let prev = PARTNER.swap(if yes { id as u32 } else { 0 }, AcqRel);
    if yes != (prev != 0) && ALERTS.load(Acquire) && crate::coop::active() {
        crate::toasts::push(
            crate::toasts::ToastKind::Info,
            if yes {
                "DUO / Напарник готов"
            } else {
                "DUO / Напарнику нужно время"
            },
            Instant::now(),
        );
    }
}
pub fn tips() -> bool {
    TIPS.load(Acquire)
}
pub fn rules() -> Rules {
    Rules::decode(RULES.load(Acquire))
}
pub fn use_rules(v: u16) {
    if v <= Rules::MAX {
        RULES.store(v, Release);
        SYNCED.store(true, Release);
    }
}
pub fn have_rules() -> bool {
    SYNCED.load(Acquire)
}
pub fn host_rules() -> u16 {
    HOST_RULES.load(Acquire)
}
pub fn resync() {
    REFRESH.store(true, Release);
}
pub fn take_resync() -> bool {
    REFRESH.swap(false, AcqRel)
}
pub fn interval() -> Duration {
    Duration::from_secs(INTERVAL.load(Acquire) as u64)
}
pub fn underway() -> bool {
    crate::coop::sharing_mission() || crate::coop::others_on_mission() || crate::coop::in_cutscene()
}
pub fn density() -> (u8, u8) {
    let r = rules();
    if !crate::coop::active() || underway() {
        (0, 0)
    } else {
        (r.traffic, r.walkers)
    }
}
pub fn sky_info(w: vicelink_mp_proto::WorldState) {
    LAST_SKY.store(
        1 << 31
            | u32::from(w.hour) << 24
            | u32::from(w.minute) << 16
            | u32::from(w.flags) << 8
            | w.weather.clamp(0, 255) as u32,
        Release,
    );
}
pub fn sky() -> String {
    use vicelink_mp_proto::wflag;
    let v = LAST_SKY.load(Acquire);
    if v == 0 {
        return "Ждём ведущего".into();
    }
    let f = (v >> 8) as u8;
    let time = if f & wflag::APPLY_TIME != 0 {
        format!("{:02}:{:02}", (v >> 24) & 31, (v >> 16) & 63)
    } else {
        "--:--".into()
    };
    let weather = if f & wflag::APPLY_WEATHER != 0 {
        format!("  Погода {}", v & 255)
    } else {
        String::new()
    };
    format!(
        "{time}{weather}{}",
        if f & wflag::FREEZE_TIME != 0 {
            "  Стоп"
        } else {
            ""
        }
    )
}

#[derive(Default)]
struct SpeedFeed {
    metres: f32,
    at: Option<Instant>,
    raw: f32,
    smooth: f32,
    peak: f32,
}
impl SpeedFeed {
    fn push(&mut self, vel: Option<[f32; 3]>, at: Instant) {
        let Some([x, y, z]) = vel else {
            self.at = None;
            return;
        };
        let mps = x.hypot(y).hypot(z);
        if !mps.is_finite() || mps > 275.0 {
            return;
        }
        let kph = if mps < 0.3 { 0.0 } else { mps * 3.6 };
        let dt = self
            .at
            .map_or(1., |last| at.saturating_duration_since(last).as_secs_f32());
        if dt <= 0.5 {
            self.metres += dt * (self.raw + kph) / 7.2;
        }
        self.smooth = if dt > 0.5 || kph == 0. {
            kph
        } else {
            self.smooth + (kph - self.smooth) * (1. - (-dt / 0.115).exp())
        };
        self.raw = kph;
        self.peak = self.peak.max(kph);
        self.at = Some(at);
    }
    fn hud(&self, d: &Settings, preview: bool, now: Instant) -> Option<SpeedHud> {
        if !d.speed
            || (!preview
                && (d.hide_movies && crate::coop::in_cutscene()
                    || self.at.is_none_or(|t| {
                        now.saturating_duration_since(t) > Duration::from_millis(550)
                    })))
        {
            return None;
        }
        let km = if preview {
            128.0
        } else if d.smooth {
            self.smooth
        } else {
            self.raw
        };
        let to_display = |k: f32| ((if d.mph { k / 1.609344 } else { k }).round() as u16).min(999);
        let limit = [0, 50, 80, 100, 120, 150, 200][d.limit.min(6) as usize];
        Some(SpeedHud {
            left: d.left,
            stats: d.stats,
            info: if preview {
                vicelink_mp_ui::model::CarInfo {
                    fuel: Some(73),
                    engine: Some(96),
                    body: Some(92),
                    nitro: Some(1),
                }
            } else {
                crate::road::current(now)
            },
            odometer: d.trip.then_some(
                (if preview { 12500. } else { self.metres } / if d.mph { 160.9344 } else { 100. })
                    .round() as u32,
            ),
            value: to_display(km),
            peak: d
                .record
                .then_some(to_display(if preview { 176.0 } else { self.peak })),
            warning: limit != 0 && km >= limit as f32,
            units_mph: d.mph,
            theme: d.theme,
            size: d.size,
            lift: d.lift,
            inset: d.inset,
            opacity: d.opacity,
            preview,
            segments: d.bar.then_some(((km / 240. * 24.).round() as u8).min(24)),
        })
    }
}
static SPEED: Mutex<SpeedFeed> = Mutex::new(SpeedFeed {
    metres: 0.,
    at: None,
    raw: 0.,
    smooth: 0.,
    peak: 0.,
});
pub fn sample(v: Option<[f32; 3]>, t: Instant) {
    if let Ok(mut f) = SPEED.lock() {
        f.push(v, t);
    }
}
pub fn reset_trip() {
    if let Ok(mut f) = SPEED.lock() {
        f.metres = 0.;
    }
}
pub fn clear_peak() {
    if let Ok(mut f) = SPEED.lock() {
        f.peak = f.raw;
    }
}
pub fn meter(d: &Settings, preview: bool) -> Option<SpeedHud> {
    SPEED.lock().ok()?.hud(d, preview, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn job_comparison_never_guesses_when_a_save_has_no_mission_id() {
        my_mission(0x2026);
        other_mission(0);
        assert_eq!(same_mission(), None);
        other_mission(0x2026);
        assert_eq!(same_mission(), Some(true));
        other_mission(0x2027);
        assert_eq!(same_mission(), Some(false));
        my_mission(0);
        other_mission(0);
    }
    #[test]
    fn duo_settings_and_network_rules_roundtrip() {
        for n in 0..=Rules::MAX {
            assert_eq!(Rules::decode(n).encode(), n);
        }
        let mut d = Settings::default();
        d.rules.traffic = 3;
        d.rules.skip = false;
        d.limit = 4;
        assert_eq!(Settings::from_ini(&serde_json::to_string(&d).unwrap()), d);
        assert_eq!(Settings::from_ini(r#"{"theme":255,"limit":255}"#).limit, 6);
        assert_eq!(Settings::from_ini("bad"), Settings::default());
    }
    #[test]
    fn trip_uses_drive_samples_only_and_preview_never_increments_it() {
        let mut f = SpeedFeed::default();
        let d = Settings {
            trip: true,
            ..Settings::default()
        };
        let t = Instant::now();
        for n in 0..=20 {
            f.push(Some([20., 0., 0.]), t + Duration::from_millis(n * 250));
        }
        let end = t + Duration::from_secs(5);
        assert_eq!(f.hud(&d, false, end).unwrap().odometer, Some(1));
        assert_eq!(f.hud(&d, true, end).unwrap().odometer, Some(125));
        f.push(None, end);
        f.push(Some([20., 0., 0.]), end + Duration::from_secs(10));
        assert_eq!(f.metres, 100.);
    }
    #[test]
    fn duo_meter_units_stationary_and_exit() {
        let mut f = SpeedFeed::default();
        let mut d = Settings::default();
        let now = Instant::now();
        assert_eq!(f.hud(&d, false, now), None);
        f.push(Some([-30., 40., 0.]), now);
        d.limit = 4;
        let h = f.hud(&d, false, now).unwrap();
        assert_eq!(h.value, 180);
        assert!(h.warning);
        d.mph = true;
        assert_eq!(f.hud(&d, false, now).unwrap().value, 112);
        f.push(Some([0.; 3]), now);
        let h = f.hud(&d, false, now).unwrap();
        assert_eq!(h.value, 0);
        assert_eq!(h.peak, Some(112));
        f.push(None, now);
        assert_eq!(f.hud(&d, false, now), None);
        f.push(Some([f32::NAN; 3]), now);
        assert!(f.hud(&d, false, now).is_none());
        f.push(Some([20.; 3]), now);
        assert!(f.hud(&d, false, now + Duration::from_secs(1)).is_none());
    }
}
