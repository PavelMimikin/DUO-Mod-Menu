// SPDX-License-Identifier: GPL-3.0-or-later
//! DUO 2.3 • local story/coop vehicle and map adapter.
//! Runs on the existing Vice Link simulation tick, never in the UI thread.
//! Native catalogue: letilav0/VISE, 1.0.2.1 (MIT, see LICENSES/MIT-VISE.txt).
//! Fuel and ground callback layouts cross-checked against ACDevkit/Kerosene.
#[path = "showcase.rs"]
mod showcase;
use crate::{
    road::{self, Action},
    toasts::{self, ToastKind},
};
use Arg::{Bool, F32, Handle, U64, Vec3};
use std::time::{Duration, Instant};
use vicelink_game::{
    entity::{self, EntityTransform, GameThread, ScriptHandle},
    mem::{USER_MIN_ADDR, veh_read},
    natives::{self as n, Arg, rva},
    rva::RvaTable,
    vehicle::{
        read_vehicle_seats,
        spawn::{request_garage_car,take_garage_entity,preview_key,destroy_vehicle_checked,DestroyVerdict,warp_ped_into_vehicle_seat_raw},
    },
};
use vicelink_mp_ui::model::CarInfo;
type Result22<T> = Result<T, &'static str>;
const WAIT: &str = "Дождитесь загрузки игры";
const CAR: &str = "Сядьте за руль машины";
const FREE: &str = "Доступно в свободной игре";
const AWAKE: &str = "Остановитесь перед действием";
const INTERRUPT: &str = "Перемещение прервано";
const MINIMAP_READY: u64 = 0x044C02B0;
const DISTANCE_ZOOM: u64 = 0x044C27D0;
const RESET_MAP_ZOOM: u64 = 0x044C2540;
const WAYPOINT: u64 = 0x044BE440;
const PIN_ACTIVE: u64 = 0x044C0DE0;
const GROUND: u64 = 0x03E85910;
const COLLISION: u64 = 0x04469E80;
const WATER: u64 = 0x04A87930;
const IS_FROZEN: u64 = 0x03C0DE10;
const PETROL: u64 = 0x04A86FC0;
const MOTOR: u64 = 0x04A865D0;
const BODY: u64 = 0x04A86150;
const HAS_BOTTLE: u64 = 0x04A88170;
const USING_BOTTLE: u64 = 0x04A89130;
const TOP_UP: u64 = 0x04A90D90;
const NITRO_FILL: u64 = 0x04A907B0;
const REPAIR: u64 = 0x04A93300;
const CUTSCENE: u64 = 0x04BF56C0;

#[repr(C, align(16))]
struct Out([f32; 4]);
impl Out {
    fn new() -> Self {
        Self([f32::NAN; 4])
    }
    fn arg(&mut self) -> Arg {
        U64(self.0.as_mut_ptr() as usize as u64)
    }
}
struct World<'a> {
    g: &'a GameThread,
    base: u64,
    r: &'a RvaTable,
}
#[derive(Clone, Copy)]
struct Target {
    raw: u64,
    handle: ScriptHandle,
    mat: EntityTransform,
    car: bool,
}
impl World<'_> {
    fn call(&self, id: u64, a: &[Arg]) -> Option<[u64; 2]> {
        n::call(self.g, self.base, id, a)
    }
    fn yes(&self, id: u64, a: &[Arg]) -> bool {
        self.call(id, a).is_some_and(n::ret_bool)
    }
    fn exists(&self, h: ScriptHandle) -> bool {
        self.yes(rva::DOES_ENTITY_EXIST, &[Handle(h)])
    }
    fn get(&self, which: u64) -> Option<u64> {
        if which == 0 {
            return None;
        }
        veh_read::<u64>(self.base.checked_add(which)? as usize)
            .filter(|v| *v >= USER_MIN_ADDR as u64)
    }
    fn target(&self, raw: u64, car: bool) -> Option<Target> {
        let mat = entity::read_matrix_veh(raw as usize, self.r)?;
        if !road::valid(mat.pos) {
            return None;
        }
        let handle = entity::get_script_handle(self.g, self.base, self.r, raw)?;
        self.exists(handle).then_some(Target {
            raw,
            handle,
            mat,
            car,
        })
    }
    fn player(&self) -> Option<Target> {
        self.target(self.get(self.r.local_player_ped)?, false)
    }
    fn driver(&self, p: Target) -> Option<Target> {
        let v = self.get(self.r.current_vehicle)?;
        let seats = read_vehicle_seats(self.g, self.base, self.r, None, None, v);
        if seats.driver != Some(p.raw) && seats.seat_of_ped(p.raw) != Some(0) {
            return None;
        }
        self.target(v, true)
    }
    fn aboard(&self, p: Target) -> bool {
        self.yes(rva::IS_PED_IN_ANY_VEHICLE, &[Handle(p.handle), Bool(false)])
    }
    fn busy(&self) -> bool {
        crate::duo_state::underway()
            || self.yes(CUTSCENE, &[])
            || self.yes(rva::IS_PLAYER_SWITCH_IN_PROGRESS, &[])
            || self.yes(rva::IS_SCREEN_FADED_OUT, &[])
            || self
                .base
                .checked_add(vicelink_game::missions::RVA_ON_MISSION_FLAG)
                .and_then(|a| veh_read::<u8>(a as usize))
                != Some(0)
    }
    fn alive(&self, p: Target) -> bool {
        !self.yes(rva::IS_ENTITY_DEAD, &[Handle(p.handle), Bool(false)])
    }
    fn frozen(&self, h: ScriptHandle) -> bool {
        self.yes(IS_FROZEN, &[Handle(h)])
    }
    fn hold(&self, h: ScriptHandle, enabled: bool) -> bool {
        self.call(rva::FREEZE_ENTITY_POSITION, &[Handle(h), Bool(enabled)])
            .is_some()
    }
    fn place(&self, h: ScriptHandle, p: [f32; 3]) -> bool {
        if !road::valid(p) {
            return false;
        }
        let _ = entity::set_velocity_with_handle(self.g, self.base, self.r, h, [0.; 3]);
        self.call(
            rva::SET_ENTITY_COORDS_NO_OFFSET,
            &[
                Handle(h),
                Vec3(p),
                Bool(true),
                Bool(true),
                Bool(false),
                F32(-1.),
            ],
        )
        .is_some()
    }
    fn coords(&self, h: ScriptHandle) -> Option<[f32; 3]> {
        let p = n::ret_vec3(self.call(rva::GET_ENTITY_COORDS, &[Handle(h), Bool(false)])?);
        road::valid(p).then_some(p)
    }
    fn meter(&self, h: ScriptHandle) -> CarInfo {
        // Petrol tank health is *not* the remaining fuel amount.
        let mut cap = Out::new();
        let mut level = Out::new();
        let fuel = self
            .call(PETROL, &[Handle(h), cap.arg(), level.arg()])
            .and_then(|_| road::percent(level.0[0], cap.0[0]));
        let gauge = |id| {
            self.call(id, &[Handle(h)])
                .and_then(|v| road::percent(f32::from_bits(v[0] as u32), 1.))
        };
        let nitro = self.call(HAS_BOTTLE, &[Handle(h)]).map(|v| {
            if !n::ret_bool(v) {
                0
            } else if self.yes(USING_BOTTLE, &[Handle(h)]) {
                2
            } else {
                1
            }
        });
        CarInfo {
            engine: gauge(MOTOR),
            body: gauge(BODY),
            fuel,
            nitro,
        }
    }
    fn waypoint(&self) -> Result22<[f32; 3]> {
        if !self.yes(PIN_ACTIVE, &[]) {
            return Err("Поставьте метку на карте");
        }
        let mut p = n::ret_vec3(self.call(WAYPOINT, &[]).ok_or("Метка недоступна")?);
        if !p[2].is_finite() || p[2] < -50. || p[2] > 950. {
            p[2] = 0.
        }
        road::valid(p)
            .then_some(p)
            .ok_or("Проверьте метку на карте")
    }
    fn request(&self, p: [f32; 3]) {
        let _ = self.call(COLLISION, &[Vec3(p)]);
    }
    // The map's stored Z may be zero. Probe the loaded surface, rejecting steep ground and water.
    fn floor(&self, [x, y, _]: [f32; 3]) -> Option<f32> {
        let mut z = Out::new();
        let mut normal = Out::new();
        if !self.yes(GROUND, &[Vec3([x, y, 1000.]), z.arg(), normal.arg()]) {
            return None;
        }
        let h = z.0[0];
        if !h.is_finite() || h.abs() > 1000. {
            return None;
        }
        let mut w = Out::new();
        let water = self
            .yes(WATER, &[Vec3([x, y, h.max(0.) + 4.]), w.arg()])
            .then_some(w.0[0]);
        road::ground_ok(h, normal.0[2], water).then_some(h)
    }
    fn restore(&self, h: ScriptHandle, which: u8) -> Result22<&'static str> {
        let mut healed = false;
        if which & 1 != 0 {
            let max = self
                .call(rva::GET_ENTITY_MAX_HEALTH, &[Handle(h), Bool(false)])
                .map(n::ret_i32)
                .filter(|m| (1..=100000).contains(m))
                .ok_or(WAIT)?;
            let hp = self
                .call(rva::GET_ENTITY_HEALTH, &[Handle(h)])
                .map(n::ret_i32)
                .ok_or(WAIT)?;
            if hp <= 0 {
                return Err(WAIT);
            }
            if hp < max {
                self.call(
                    rva::SET_ENTITY_HEALTH,
                    &[
                        Handle(h),
                        Arg::I32(max),
                        Arg::NoEntity,
                        Bool(false),
                        Bool(false),
                    ],
                )
                .ok_or(WAIT)?;
            }
            healed = true;
        }
        let mut armor = false;
        if which & 2 != 0 {
            for zone in 0..6 {
                let read = |id| {
                    self.call(id, &[Handle(h), Arg::I32(zone)])
                        .map(|r| f32::from_bits(r[0] as u32))
                };
                if let (Some(max), Some(cur)) = (read(0x04BCD1B0), read(0x04BCB960))
                    && max.is_finite()
                    && max > 0.
                    && max <= 10000.
                    && cur.is_finite()
                {
                    if cur < max {
                        self.call(
                            0x04BCA200,
                            &[Handle(h), F32(max), Arg::I32(zone), Bool(false)],
                        )
                        .ok_or(WAIT)?;
                    }
                    armor = true;
                }
            }
        }
        match (healed, armor) {
            (true, true) => Ok("Здоровье и броня восстановлены"),
            (true, _) => Ok("Здоровье восстановлено"),
            (_, true) => Ok("Броня восстановлена"),
            _ => Err("Нет надетой брони"),
        }
    }
    fn service(&self, a: Action, v: Target) -> Result22<&'static str> {
        if !v.car {
            return Err(CAR);
        }
        let h = v.handle;
        let done = match a {
            Action::Repair => {
                self.call(REPAIR, &[Handle(h)]).ok_or(CAR)?;
                "Отправлен запрос на ремонт"
            }
            Action::Refuel => {
                if self.meter(h).fuel.is_none() {
                    return Err("Нет данных о баке");
                }
                self.call(TOP_UP, &[Handle(h), F32(1.)]).ok_or(CAR)?;
                if self.meter(h).fuel.is_some_and(|p| p >= 99) {
                    "Бак заполнен"
                } else {
                    "Запрос на заправку отправлен"
                }
            }
            Action::Nitro => {
                if !self.yes(HAS_BOTTLE, &[Handle(h)]) {
                    return Err("В этой машине нет нитро");
                }
                self.call(NITRO_FILL, &[Handle(h), F32(1.)]).ok_or(CAR)?;
                "Запрошено пополнение нитро"
            }
            Action::Stop => {
                if !entity::set_velocity(self.g, None, self.base, self.r, v.raw, Some(h), [0.; 3]) {
                    return Err("Не удалось затормозить");
                }
                "Торможение"
            }
            Action::Upright => {
                let speed = entity::read_velocity(self.g, self.base, self.r, v.raw).ok_or(AWAKE)?;
                if speed[0].hypot(speed[1]).hypot(speed[2]) > 2.0 {
                    return Err(AWAKE);
                }
                let mut p = v.mat.pos;
                p[2] += 1.05;
                let (s, c) = v.mat.heading_rad().sin_cos();
                if !s.is_finite()
                    || !road::valid(p)
                    || !entity::teleport_entity(
                        self.g,
                        None,
                        self.base,
                        self.r,
                        v.raw,
                        p,
                        Some(([c, s, 0.], [-s, c, 0.])),
                        true,
                    )
                {
                    return Err("Не удалось развернуть машину");
                }
                "Машина выровнена"
            }
            _ => return Err(CAR),
        };
        Ok(done)
    }
}

struct Jump {
    mover: ScriptHandle,
    from: [f32; 3],
    to: [f32; 3],
    car: bool,
    exact: bool,
    start: Instant,
    last: Option<Instant>,
    landing: Option<(Instant, [f32; 3])>,
}
impl Jump {
    fn new(w: &World<'_>, v: Target, to: [f32; 3], exact: bool, now: Instant) -> Result22<Self> {
        if !road::valid(to) || w.frozen(v.handle) {
            return Err(INTERRUPT);
        }
        let from = w.coords(v.handle).ok_or(WAIT)?;
        w.request(to);
        // Only release a freeze we acquired ourselves. No blocking sleeps on a game tick.
        if !w.hold(v.handle, true) {
            return Err(INTERRUPT);
        }
        Ok(Self {
            mover: v.handle,
            from,
            to,
            car: v.car,
            exact,
            start: now,
            last: None,
            landing: None,
        })
    }
    fn step(&mut self, w: &World<'_>, now: Instant, allowed: bool) -> Option<bool> {
        if self
            .last
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(65))
        {
            return None;
        }
        self.last = Some(now);
        if !w.exists(self.mover) {
            return Some(false);
        }
        let elapsed = now.saturating_duration_since(self.start);
        let same = w
            .player()
            .filter(|p| w.alive(*p))
            .and_then(|p| if w.aboard(p) { w.driver(p) } else { Some(p) })
            .is_some_and(|v| v.handle == self.mover);
        if !allowed || !same || w.busy() || elapsed >= Duration::from_secs(8) {
            return Some(false);
        }
        let [x, y, z] = self.to;
        if let Some((at, p)) = self.landing {
            w.request(p);
            if now.saturating_duration_since(at) < Duration::from_millis(550) {
                return None;
            }
            if w.coords(self.mover)
                .is_some_and(|q| (q[0] - x).hypot(q[1] - y) < 4. && (q[2] - p[2]).abs() < 4.)
                && w.yes(0x03C0CE60, &[Handle(self.mover)])
            {
                return Some(true);
            }
            return None;
        }
        let base = if self.exact {
            Some(z)
        } else {
            w.floor(self.to)
        };
        if let Some(height) = base {
            let z = height
                + if self.exact {
                    0.25
                } else if self.car {
                    1.15
                } else {
                    1.0
                };
            let p = [x, y, z];
            w.request(p);
            if !w.place(self.mover, p) {
                return Some(false);
            }
            self.landing = Some((now, p));
            return None;
        }
        let mut q = self.to;
        q[2] = match elapsed.as_millis() {
            0..=650 => {
                if z > 0. {
                    z + 4.
                } else {
                    65.
                }
            }
            651..=2000 => 25.,
            2001..=3700 => 110.,
            3701..=5200 => 220.,
            _ => 48.,
        };
        w.request(q);
        if elapsed >= Duration::from_millis(350) && !w.place(self.mover, q) {
            return Some(false);
        }
        None
    }
    fn end(&self, w: &World<'_>, success: bool) {
        if !w.exists(self.mover) {
            return;
        }
        if !success {
            w.request(self.from);
            w.place(self.mover, self.from);
        }
        w.hold(self.mover, false);
    }
}

#[derive(Default)]
pub(crate) struct Driver {
    showcase: showcase::Showcase,
    last: Option<Instant>,
    undo: Option<[f32; 3]>,
    jump: Option<Jump>,
    pending: Option<(u32, u64, Instant,road::SpawnOptions,u64)>,
    spawned:Vec<(u64,(u32,u64))>,
    last_spawn: Option<Instant>,
    radar_active: bool,
    solo: bool,
    protected: [Option<ScriptHandle>; 2],
    last_boost: Option<Instant>,
    was_allowed: bool,
}
impl Driver {
    fn finish(&self, line: &'static str, ok: bool, now: Instant) {
        road::finish(line, self.undo.is_some());
        toasts::push(
            if ok { ToastKind::Info } else { ToastKind::Warn },
            line,
            now,
        )
    }
    fn prune_spawned(&mut self,w:&World){
        self.spawned.retain(|(raw,key)|preview_key(*raw,w.r)==Some(*key));
    }
    fn can_remove_spawned(&self,w:&World,index:usize)->bool{
        let Some(&(raw,key))=self.spawned.get(index)else{return false;};
        if preview_key(raw,w.r)!=Some(key)||w.get(w.r.current_vehicle)==Some(raw){return false;}
        let seats=read_vehicle_seats(w.g,w.base,w.r,None,None,raw);
        seats.max_seats>0&&seats.driver.is_none()&&!seats.occupants.iter().any(Option::is_some)
    }
    fn remove_spawned(&mut self,w:&World,index:usize)->bool{
        let Some(&(raw,key))=self.spawned.get(index)else{return false;};
        if preview_key(raw,w.r)!=Some(key){self.spawned.remove(index);return true;}
        if w.get(w.r.current_vehicle)==Some(raw){return false;}
        let seats=read_vehicle_seats(w.g,w.base,w.r,None,None,raw);
        if seats.max_seats==0||seats.driver.is_some()||seats.occupants.iter().any(Option::is_some){return false;}
        if preview_key(raw,w.r)!=Some(key){return false;}
        match destroy_vehicle_checked(w.g,w.base,w.r,None,raw,w.get(w.r.current_vehicle)){
            DestroyVerdict::Removed|DestroyVerdict::Gone|DestroyVerdict::AlreadyRemoving=>{self.spawned.remove(index);true},
            _=>false,
        }
    }
    fn act(&mut self, w: &World<'_>, a: Action, now: Instant) -> Result22<Option<&'static str>> {
        let p = w.player().ok_or(WAIT)?;
        if let Action::Signal(map) = a {
            if !crate::coop::active() {
                return Err("Метки доступны в сети");
            }
            let pos = if map {
                let mut q = w.waypoint()?;
                if let Some(z) = w.floor(q) {
                    q[2] = z;
                }
                q
            } else {
                // A team ping is a world-space target, not the sender's pelvis.
                let cam = vicelink_game::camera::read_camera_frame(w.base, w.r)
                    .ok_or("Камера ещё не готова")?;
                let f = cam.forward;
                let norm = (f[0]*f[0] + f[1]*f[1] + f[2]*f[2]).sqrt();
                if !norm.is_finite() || norm < 0.1 {
                    return Err("Направление прицела недоступно");
                }
                let f = f.map(|n| n/norm);
                let ignore = if w.aboard(p) {
                    w.get(w.r.current_vehicle).unwrap_or(p.raw)
                } else { p.raw };
                // Only invoke the trace if the active profile explicitly contains both natives.
                let hit = if w.r.get("native.start_expensive_synchronous_shape_test_los_probe").is_some()
                    && w.r.get("native.get_shape_test_result").is_some() {
                    crate::sync::markers::camera_ray_hit(w.g,w.base,w.r,cam.pos,f,p.mat.pos,ignore,120.0)
                        .map(|(pos,_)| pos)
                } else { None };
                hit.unwrap_or_else(|| core::array::from_fn(|i| cam.pos[i]+f[i]*50.0))
            };
            let [x, y, z] = road::encode(pos).ok_or("Недоступная точка")?;
            if !crate::coop::duo_command(format!("/duoping {x},{y},{z}")) {
                return Err("Нет соединения");
            }
            return Ok(Some("Точка отправлена"));
        }
        if let Action::Restore(which) = a {
            if !self.solo || !w.alive(p) || w.yes(CUTSCENE, &[]) {
                return Err("Только в одиночной игре");
            }
            return Ok(Some(w.restore(p.handle, which)?));
        }
        if !w.alive(p) || w.busy() {
            return Err(FREE);
        }
        let v = if w.aboard(p) {
            w.driver(p).ok_or("Доступно только водителю")?
        } else {
            p
        };
        if w.frozen(v.handle) {
            return Err(WAIT);
        }
        match a {
            Action::Pin | Action::Undo | Action::Spot(_) => {
                let (pos, exact) = match a {
                    Action::Pin => (w.waypoint()?, false),
                    Action::Spot(x) => (road::decode(x).ok_or("Ячейка пуста")?, true),
                    _ => (self.undo.ok_or("Нет предыдущего места")?, true),
                };
                self.jump = Some(Jump::new(w, v, pos, exact, now)?);
                road::say("Загрузка места…");
            }
            Action::DeleteSpawned(all)=>{
                if !self.solo{return Err("Удаление доступно только в сюжете");}
                self.prune_spawned(w);
                let mut removed=false;
                if all{for i in (0..self.spawned.len()).rev(){removed|=self.remove_spawned(w,i);}}
                else if let Some(i)=self.spawned.len().checked_sub(1){removed=self.remove_spawned(w,i);}
                return if removed{Ok(Some("Удаление транспорта запрошено"))}else{Err("Нет свободного созданного транспорта")};
            }
            Action::Spawn(k,d)|Action::SpawnConfigured(k,d,_) => {
                let mut opts=match a{Action::SpawnConfigured(_,_,o)=>o,_=>road::SpawnOptions::default()};
                if !self.solo{opts.inside=false;opts.replace=false;}
                self.prune_spawned(w);
                if self.solo && self.spawned.len()>=opts.limit.clamp(2,20) as usize && !(0..self.spawned.len()).any(|i|self.can_remove_spawned(w,i)){
                    return Err("Лимит: освободите ранее созданную машину");
                }
                if !road::known(k) {
                    return Err("Выберите модель");
                }
                if self
                    .last_spawn
                    .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(3))
                {
                    return Err("Подождите три секунды");
                }
                let loc=road::spawn_candidates(v.mat.pos,v.mat.forward,d,opts.place).into_iter().find_map(|mut loc|{
                    let ground=w.floor(loc).filter(|z|(*z-loc[2]).abs()<=4.)?;
                    if self.spawned.iter().any(|(raw,_)|w.target(*raw,true).is_some_and(|t|(t.mat.pos[0]-loc[0]).hypot(t.mat.pos[1]-loc[1])<6.0)){return None;}
                    loc[2]=ground+0.65;Some(loc)
                }).ok_or("Выберите ровное открытое место")?;
                let id = request_garage_car(w.g, w.base, w.r, k, loc, v.mat.heading_rad())
                    .ok_or("Игра отклонила модель")?;
                self.pending = Some((id,k,now,opts,p.raw));
                self.last_spawn = Some(now);
                road::say("Загрузка транспорта…");
            }
            _ => return w.service(a, v).map(Some),
        }
        Ok(None)
    }
    pub fn set_solo(&mut self, solo: bool) {
        self.solo = solo;
    }
    fn boosts(&mut self, w: &World, now: Instant) {
        let flags = if self.solo {
            crate::duo_state::options() & 31
        } else {
            0
        };
        if flags == 0 && self.protected == [None, None] {
            return;
        }
        let p = w.player().filter(|v| {
            w.alive(*v) && !w.yes(CUTSCENE, &[]) && !w.yes(rva::IS_PLAYER_SWITCH_IN_PROGRESS, &[])
        });
        let car = p.filter(|v| w.aboard(*v)).and_then(|v| w.driver(v));
        for (i, t) in [p.filter(|_| flags & 1 != 0), car.filter(|_| flags & 8 != 0)]
            .into_iter()
            .enumerate()
        {
            let h = t.map(|v| v.handle);
            if h != self.protected[i] {
                if let Some(old) = self.protected[i].take()
                    && w.exists(old)
                {
                    let _ = w.call(rva::SET_ENTITY_INVINCIBLE, &[Handle(old), Bool(false)]);
                }
                if let Some(new) = h
                    && w.yes(0x03C09B60, &[Handle(new)])
                    && w.call(rva::SET_ENTITY_INVINCIBLE, &[Handle(new), Bool(true)])
                        .is_some()
                {
                    self.protected[i] = Some(new);
                }
            }
        }
        if self
            .last_boost
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(650))
        {
            return;
        }
        self.last_boost = Some(now);
        if let Some(p) = p
            && flags & 6 != 0
        {
            let _ = w.restore(p.handle, ((flags >> 1) & 3) as u8);
        }
        if let Some(c) = car
            && flags & 16 != 0
            && w.meter(c.handle).fuel.is_some_and(|v| v <= 15)
        {
            let _ = w.service(Action::Refuel, c);
        }
    }
    pub fn tick(
        &mut self,
        g: &GameThread,
        base: u64,
        r: &RvaTable,
        now: Instant,
        allowed: bool,
        budget: bool,
    ) {
        let w = World { g, base, r };
        self.showcase.tick(
            &w,
            now,
            allowed && self.jump.is_none() && self.pending.is_none(),
        );
        if !self.solo && self.protected != [None, None] {
            self.boosts(&w, now)
        }
        if let Some(job) = self.jump.as_mut() {
            if let Some(success) = job.step(&w, now, allowed) {
                job.end(&w, success);
                if success {
                    self.undo = Some(job.from);
                }
                self.jump = None;
                self.finish(
                    if success {
                        "Перемещение завершено"
                    } else {
                        "Место недоступно. Переход отменён"
                    },
                    success,
                    now,
                );
            }
            return;
        }
        let result=take_garage_entity(g,base,r,self.pending.map(|(i,k,_,_,_)|(i,k)));
        if let Some((_,_,at,opts,original_ped))=self.pending{
            if let Some(entity)=result{
                self.pending=None;
                let mut message="Модель не загрузилась";
                if let Some(raw)=entity{
                    message="Транспорт создан";
                    if allowed && self.solo && !w.busy(){
                        if let Some(key)=preview_key(raw,r){
                            if opts.inside{
                                let p=w.player().filter(|p|p.raw==original_ped&&w.alive(*p));
                                let seats=read_vehicle_seats(g,base,r,None,None,raw);
                                if let Some(p)=p && seats.max_seats>0 && seats.driver.is_none(){
                                    if warp_ped_into_vehicle_seat_raw(g,base,r,None,p.raw,raw,seats.driver_seat_raw as i32){
                                        message="Транспорт создан; посадка запрошена";
                                    }
                                }
                            }
                            if opts.replace{for i in (0..self.spawned.len()).rev(){let _=self.remove_spawned(&w,i);}}
                            else {
                                while self.spawned.len()>=opts.limit.clamp(2,20) as usize {
                                    let Some(i)=(0..self.spawned.len()).find(|&i|self.can_remove_spawned(&w,i)) else{break;};
                                    if !self.remove_spawned(&w,i){break;}
                                }
                            }
                            self.spawned.push((raw,key));
                        }
                    }
                }
                self.finish(message,entity.is_some(),now);
            } else if now.saturating_duration_since(at) > Duration::from_secs(12) {
                self.pending = None;
                self.finish("Нет ответа от игры", false, now);
            }
        }
        if self.was_allowed && !allowed && self.pending.is_none() {
            self.undo = None;
            self.spawned.clear();
            road::reset();
        }
        self.was_allowed = allowed;
        if let Some(a) = road::take(now) {
            if !allowed {
                self.finish("Только сюжет и кооператив", false, now);
                return;
            }
            match self.act(&w, a, now) {
                Ok(None) => {}
                Ok(Some(s)) => self.finish(s, true, now),
                Err(e) => self.finish(e, false, now),
            }
            return;
        }
        if !budget
            || self
                .last
                .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(155))
        {
            return;
        }
        self.last = Some(now);
        self.boosts(&w, now);
        let p = w.player();
        // Keep the default untouched until the user actually chooses a custom zoom.
        let range = road::radar_distance(crate::duo_state::radar());
        if (range.is_some() || self.radar_active) && p.is_some() && w.yes(MINIMAP_READY, &[]) {
            if let Some(distance) = range.filter(|_| allowed && !w.busy()) {
                if w.call(DISTANCE_ZOOM, &[F32(distance)]).is_some() {
                    self.radar_active = true
                }
            } else if self.radar_active && w.call(RESET_MAP_ZOOM, &[]).is_some() {
                self.radar_active = false;
            }
        }
        road::location(p.filter(|_| allowed).map(|v| v.mat.pos), now);
        let car = p.filter(|v| w.aboard(*v)).and_then(|v| w.driver(v));
        road::publish(car.map(|v| w.meter(v.handle)), now);
    }
}

/// Re-sample height as the receiver approaches a map pin whose sender
/// did not have that terrain streamed in yet.
pub(crate) fn pin_height(g: &GameThread, base: u64, r: &RvaTable, p: [f32; 3]) -> Option<f32> {
    World { g, base, r }.floor(p)
}
