// SPDX-License-Identifier: GPL-3.0-or-later
//! DUO local driving and navigation state. No commands from network peers.
use std::sync::Mutex;
use std::time::{Duration, Instant};
use vicelink_mp_ui::model::CarInfo;
include!("road_catalog.rs");

pub const GROUPS: [&str; 9] = [
    "Суперкары",
    "Спорткары",
    "Классика",
    "Маслкары",
    "Купе и седаны",
    "Кроссоверы и пикапы",
    "Внедорожники",
    "Мото и велосипеды",
    "Фургоны и автобусы",
];
pub const RADAR_NAMES: [&str; 5] = ["Авто", "Близко", "Средне", "Далеко", "Обзор"];
/// A zero selection restores the game's own zoom. Never override mission cameras.
pub fn radar_distance(index: u8) -> Option<f32> {
    match index {
        1 => Some(75.),
        2 => Some(150.),
        3 => Some(300.),
        4 => Some(550.),
        _ => None,
    }
}
pub const ZOOMS: [u8; 7] = [80, 90, 100, 110, 120, 130, 140];
pub const GAPS: [u16; 13] = [14, 24, 36, 48, 64, 80, 100, 125, 155, 190, 230, 280, 340];
pub fn cars(cat: u8) -> Vec<String> {
    VEHICLES
        .iter()
        .filter(|v| v.0 == cat)
        .map(|v| v.1.to_string())
        .collect()
}
pub fn key(cat: u8, n: u8) -> Option<u64> {
    VEHICLES
        .iter()
        .filter(|v| v.0 == cat)
        .nth(n as usize)
        .map(|v| v.2)
}
pub fn name(k: u64) -> Option<&'static str> {
    VEHICLES.iter().find(|v| v.2 == k).map(|v| v.1)
}
/// Search the validated catalogue by display name, category or exact hexadecimal key.
pub fn search_cars(query:&str, category:Option<u8>)->Vec<(u8,u8,&'static str,u64)>{
    let q=query.trim().to_lowercase();
    let mut result=Vec::new();
    for cat in 0..GROUPS.len() as u8 {
        if category.is_some_and(|c|c!=cat){continue;}
        for (idx,v) in VEHICLES.iter().filter(|v|v.0==cat).enumerate(){
            if q.is_empty() || v.1.to_lowercase().contains(&q) || GROUPS[cat as usize].to_lowercase().contains(&q)
                || format!("0x{:016x}",v.2)==q {
                result.push((cat,idx as u8,v.1,v.2));
            }
        }
    }
    result.sort_by_key(|v|(!v.2.to_lowercase().starts_with(&q),v.2.to_lowercase()));
    result
}
pub fn spawn_candidates(p:[f32;3],f:[f32;3],distance:u8,placement:u8)->Vec<[f32;3]> {
    let l=f[0].hypot(f[1]);
    if !valid(p)||!l.is_finite()||l<0.7{return Vec::new();}
    let (x,y)=(f[0]/l,f[1]/l);
    let d=[7.,10.,14.][distance.min(2) as usize];
    let dirs=if placement==1 {[(0.,1.),(0.,-1.),(1.,0.),(1.,1.),(1.,-1.),(-1.,0.)]}
      else {[(1.,0.),(1.,1.),(1.,-1.),(0.,1.),(0.,-1.),(-1.,0.)]};
    dirs.into_iter().map(|(a,b)|[p[0]+d*(a*x-b*y),p[1]+d*(a*y+b*x),p[2]])
        .filter(|q|valid(*q)).collect()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SpawnOptions {pub place:u8,pub inside:bool,pub replace:bool,pub limit:u8}
impl Default for SpawnOptions {
    fn default()->Self {Self{place:0,inside:false,replace:false,limit:10}}
}
pub fn known(key: u64) -> bool {
    VEHICLES.iter().any(|v| v.2 == key)
}
pub fn valid(p: [f32; 3]) -> bool {
    p.iter().all(|v| v.is_finite())
        && p[0].abs() < 32700.
        && p[1].abs() < 32700.
        && p[2] > -99.
        && p[2] < 2050.
        && p[0].abs() + p[1].abs() > 0.05
}
pub fn encode(p: [f32; 3]) -> Option<[i32; 3]> {
    valid(p).then(|| p.map(|v| (v * 100.).round() as i32))
}
pub fn decode(p: [i32; 3]) -> Option<[f32; 3]> {
    let xyz = p.map(|v| v as f32 / 100.);
    valid(xyz).then_some(xyz)
}
pub fn point_text(p: Option<[i32; 3]>) -> String {
    p.and_then(decode).map_or_else(
        || "Свободно".to_string(),
        |[x, y, z]| format!("{x:.0}   {y:.0}   {z:.1}"),
    )
}
pub fn percent(value: f32, full: f32) -> Option<u8> {
    if full.is_finite() && full > 0.001 && value.is_finite() && value >= 0.0 && value <= full * 1.03
    {
        Some(((value / full) * 100.).round().clamp(0., 100.) as u8)
    } else {
        None
    }
}
pub fn ground_ok(ground: f32, normal: f32, water: Option<f32>) -> bool {
    ground.is_finite()
        && ground > -90.
        && ground < 985.
        && normal.is_finite()
        && (0.65..=1.1).contains(&normal)
        && !water.is_some_and(|h| h.is_finite() && h > ground + 0.25)
}
pub fn spawn_at(p: [f32; 3], f: [f32; 3], distance: u8) -> Option<[f32; 3]> {
    let l = f[0].hypot(f[1]);
    if !valid(p) || !l.is_finite() || l < 0.7 {
        return None;
    }
    let d = [7., 10., 14.][distance.min(2) as usize] / l;
    let q = [p[0] + f[0] * d, p[1] + f[1] * d, p[2]];
    valid(q).then_some(q)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Signal(bool),
    Restore(u8),
    Pin,
    Undo,
    Spot([i32; 3]),
    Spawn(u64, u8),
    SpawnConfigured(u64,u8,SpawnOptions),
    DeleteSpawned(bool),
    Repair,
    Refuel,
    Nitro,
    Stop,
    Upright,
}
#[derive(Default, Debug)]
struct Mail {
    action: Option<(Action, Instant)>,
    pos: Option<([i32; 3], Instant)>,
    stats: Option<(CarInfo, Instant)>,
    message: Option<&'static str>,
    undo: bool,
    busy: bool,
}
static MAIL: Mutex<Mail> = Mutex::new(Mail {
    action: None,
    pos: None,
    stats: None,
    message: None,
    undo: false,
    busy: false,
});
fn state() -> std::sync::MutexGuard<'static, Mail> {
    MAIL.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn queue(a: Action) -> bool {
    let mut m = state();
    if m.busy || m.action.is_some() {
        return false;
    }
    m.action = Some((a, Instant::now()));
    m.message = Some("Выполняется…");
    true
}
pub fn take(now: Instant) -> Option<Action> {
    let mut m = state();
    let (a, t) = m.action.take()?;
    if now.saturating_duration_since(t) > Duration::from_secs(2) {
        m.message = Some("Повторите действие в игре");
        return None;
    }
    m.busy = true;
    Some(a)
}
pub fn status() -> (&'static str, bool) {
    let m = state();
    (m.message.unwrap_or("Ожидание"), m.undo)
}
pub fn say(line: &'static str) {
    state().message = Some(line)
}
pub fn finish(line: &'static str, undo: bool) {
    let mut m = state();
    m.message = Some(line);
    m.busy = false;
    m.undo = undo
}
pub fn location(p: Option<[f32; 3]>, at: Instant) {
    state().pos = p.and_then(encode).map(|v| (v, at))
}
pub fn here() -> Option<[i32; 3]> {
    let (p, t) = state().pos?;
    (t.elapsed() < Duration::from_millis(650)).then_some(p)
}
pub fn publish(data: Option<CarInfo>, now: Instant) {
    state().stats = data.map(|v| (v, now))
}
pub fn current(now: Instant) -> CarInfo {
    state()
        .stats
        .filter(|(_, t)| now.saturating_duration_since(*t) < Duration::from_millis(550))
        .map(|(v, _)| v)
        .unwrap_or_default()
}
pub fn reset() {
    *state() = Mail::default()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn garage_search_and_candidates(){
        let results=search_cars("banshee",None);
        assert!(results.iter().any(|r|r.2=="Banshee"));
        assert!(search_cars("not a model",None).is_empty());
        assert_eq!(search_cars("",Some(0)).len(),cars(0).len());
        assert_eq!(spawn_candidates([10.,20.,5.],[0.,1.,0.],1,0)[0],[10.,30.,5.]);
        assert_eq!(spawn_candidates([10.,20.,5.],[0.,1.,0.],1,1)[0],[0.,20.,5.]);
        assert!(spawn_candidates([10.,20.,5.],[0.;3],1,0).is_empty());
    }
    #[test]
    fn catalog_and_choices() {
        let mut keys = std::collections::BTreeSet::new();
        for i in 0..9 {
            let vs = cars(i);
            assert!(!vs.is_empty());
            for (n, name) in vs.iter().enumerate() {
                assert!(!name.is_empty());
                let k = key(i, n as u8).unwrap();
                assert_ne!(k, 0);
                assert!(keys.insert(k));
                assert!(known(k));
            }
            assert!(key(i, vs.len() as u8).is_none());
        }
        assert_eq!(keys.len(), 194);
        assert!(!known(0));
    }
    #[test]
    fn valid_locations() {
        assert_eq!(
            decode(encode([10.25, -2., 55.]).unwrap()),
            Some([10.25, -2., 55.])
        );
        assert!(decode([0; 3]).is_none());
        assert!(!valid([1., 2., f32::NAN]));
        assert!(!valid([0., 40000., 10.]));
        assert!(ground_ok(14., 1., Some(5.)));
        assert!(!ground_ok(14., 0.4, None));
        assert!(!ground_ok(-4., 1., Some(0.)));
        assert!(!ground_ok(f32::NAN, 1., None));
    }
    #[test]
    fn spawn_distance() {
        assert_eq!(spawn_at([3., 1., 0.], [0., 1., 0.], 1), Some([3., 11., 0.]));
        assert_eq!(spawn_at([3., 1., 0.], [0.; 3], 2), None);
    }
    #[test]
    fn telemetry_handles_empty_and_invalid_values() {
        assert_eq!(percent(20., 50.), Some(40));
        assert_eq!(percent(0., 50.), Some(0));
        assert_eq!(percent(0.515, 1.), Some(52));
        for n in [2., f32::NAN, -1., f32::INFINITY] {
            assert_eq!(percent(n, 1.), None)
        }
        assert_eq!(percent(1., 0.), None);
    }
    #[test]
    fn keeps_local_actions_single_and_fresh() {
        reset();
        assert!(queue(Action::Pin));
        assert!(!queue(Action::Undo));
        assert_eq!(take(Instant::now() + Duration::from_secs(5)), None);
        assert!(queue(Action::Repair));
        assert_eq!(take(Instant::now()), Some(Action::Repair));
        assert!(!queue(Action::Stop));
        finish("Готово", true);
        assert!(status().1);
        reset();
    }
}

static DISPLAY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn show(k: Option<u64>) {
    DISPLAY.store(k.unwrap_or(0), std::sync::atomic::Ordering::Release)
}
pub fn display() -> Option<u64> {
    let k = DISPLAY.load(std::sync::atomic::Ordering::Acquire);
    (k != 0 && known(k)).then_some(k)
}

static PREVIEW_MSG: Mutex<&'static str> = Mutex::new("Выберите модель");
pub fn preview_text() -> &'static str {
    *PREVIEW_MSG.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn preview_status(msg: &'static str) {
    *PREVIEW_MSG.lock().unwrap_or_else(|e| e.into_inner()) = msg
}

pub fn queued() -> bool {
    state().action.is_some()
}
