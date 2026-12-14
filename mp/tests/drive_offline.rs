// SPDX-License-Identifier: GPL-3.0-or-later
//! Offline simulation for the production map and vehicle adapter.
//! Use --test-threads=1 because the game-facing action mailbox is a singleton.
//! No native function or game memory is used. Only the handle and argument
//! types and the return value decoding helpers come from vicelink-game.
#![allow(dead_code)]
extern crate self as vicelink_game;
extern crate vicelink_game as original_game;
use road::Action;
use std::cell::RefCell;
use std::time::{Duration, Instant};
#[path = "../src/drive.rs"]
mod drive;
#[path = "../src/road.rs"]
mod road;

const HOME: [f32; 3] = [16., 20., 5.];
#[derive(Default)]
struct Sim {
    pos: [f32; 3],
    held: bool,
    flags: u32,
    protected: bool,
    preview: Option<u64>,
    job: Option<(u32, u64)>,
    removals: u8,
    marked: bool,
    no_floor: bool,
    mission: bool,
    passenger: bool,
    aboard: bool,
    nitro: bool,
    filled: bool,
    repair: bool,
    fuel: f32,
    car: Option<(u64, [f32; 3])>,
    radar: u8,
    zoom: f32,
}
thread_local! {static SCENE:RefCell<Sim>=RefCell::new(Sim::default());}
fn scene<T>(f: impl FnOnce(&mut Sim) -> T) -> T {
    SCENE.with(|v| f(&mut v.borrow_mut()))
}
mod coop {
    pub fn active() -> bool {
        false
    }
    pub fn duo_command(_: String) -> bool {
        false
    }
}
mod duo_state {
    pub fn options() -> u32 {
        super::scene(|w| w.flags)
    }
    pub fn underway() -> bool {
        super::scene(|v| v.mission)
    }
    pub fn radar() -> u8 {
        super::scene(|v| v.radar)
    }
}
mod toasts {
    pub enum ToastKind {
        Warn,
        Info,
    }
    pub fn push(_: ToastKind, _: &str, _: std::time::Instant) {}
}
pub mod rva {
    pub struct RvaTable {
        pub local_player_ped: u64,
        pub current_vehicle: u64,
    }
}
impl rva::RvaTable {
    pub fn get(&self, _: &str) -> Option<u64> { None }
}
pub mod camera {
    pub use original_game::camera::CameraFrame;
    pub fn read_camera_frame(_:u64, _: &super::rva::RvaTable) -> Option<CameraFrame> { None }
}
mod sync {
    pub mod markers {
        pub fn camera_ray_hit(_: &crate::entity::GameThread, _:u64, _: &crate::rva::RvaTable, _:[f32;3], _:[f32;3], _:[f32;3], _:u64, _:f32) -> Option<([f32;3], Option<crate::entity::ScriptHandle>)> { None }
    }
}
pub mod missions {
    pub const RVA_ON_MISSION_FLAG: u64 = 3;
}
pub mod mem {
    pub const USER_MIN_ADDR: usize = 1;
    pub fn veh_read<T: TryFrom<u64>>(n: usize) -> Option<T> {
        T::try_from(match n {
            101 => 10,
            102 => 20,
            103 => 0,
            _ => return None,
        })
        .ok()
    }
}
pub mod entity {
    use super::{rva::RvaTable, scene};
    pub use original_game::entity::{EntityTransform, ScriptHandle};
    pub struct GameThread;
    pub fn get_script_handle(_: &GameThread, _: u64, _: &RvaTable, v: u64) -> Option<ScriptHandle> {
        Some(ScriptHandle([v, 1]))
    }
    pub fn read_matrix_veh(_: usize, _: &RvaTable) -> Option<EntityTransform> {
        Some(EntityTransform {
            pos: scene(|w| w.pos),
            forward: [0., 1., 0.],
            ..Default::default()
        })
    }
    pub fn set_velocity_with_handle(
        _: &GameThread,
        _: u64,
        _: &RvaTable,
        _: ScriptHandle,
        _: [f32; 3],
    ) -> bool {
        true
    }
    pub fn read_velocity(_: &GameThread, _: u64, _: &RvaTable, _: u64) -> Option<[f32; 3]> {
        Some([0.; 3])
    }
    pub fn set_velocity(
        _: &GameThread,
        _: Option<()>,
        _: u64,
        _: &RvaTable,
        _: u64,
        _: Option<ScriptHandle>,
        _: [f32; 3],
    ) -> bool {
        true
    }
    pub fn teleport_entity(
        _: &GameThread,
        _: Option<()>,
        _: u64,
        _: &RvaTable,
        _: u64,
        p: [f32; 3],
        _: Option<([f32; 3], [f32; 3])>,
        _: bool,
    ) -> bool {
        scene(|w| w.pos = p);
        true
    }
}
pub mod vehicle {
    use super::{entity::GameThread, rva::RvaTable, scene};
    pub struct Seats {
        pub driver: Option<u64>,
        pub occupants: [Option<u64>; 16],
    }
    impl Seats {
        pub fn seat_of_ped(&self, _: u64) -> Option<u8> {
            None
        }
    }
    pub fn read_vehicle_seats(
        _: &GameThread,
        _: u64,
        _: &RvaTable,
        _: Option<()>,
        _: Option<()>,
        raw: u64,
    ) -> Seats {
        Seats {
            occupants: [None; 16],
            driver: scene(|w| (raw == 20 && !w.passenger).then_some(10)),
        }
    }
    pub mod spawn {
        use super::*;
        pub fn request_preview(
            _: &GameThread,
            _: u64,
            _: &RvaTable,
            k: u64,
            _: [f32; 3],
            _: f32,
        ) -> Option<u32> {
            scene(|w| {
                w.preview = Some(k);
                w.job = Some((21, 35))
            });
            Some(21)
        }
        pub fn preview_key(raw: u64, _: &RvaTable) -> Option<(u32, u64)> {
            scene(|w| w.preview.filter(|_| raw == 35).map(|k| (2, k)))
        }
        pub fn take_previews() -> Vec<(u32, u64)> {
            scene(|w| w.job.take().into_iter().collect())
        }
        pub fn destroy_vehicle_checked(
            _: &GameThread,
            _: u64,
            _: &RvaTable,
            _: Option<()>,
            raw: u64,
            _: Option<u64>,
        ) -> bool {
            assert_eq!(raw, 35);
            scene(|w| {
                w.preview = None;
                w.removals += 1;
            });
            true
        }
        pub fn request_garage_car(
            _: &GameThread,
            _: u64,
            _: &RvaTable,
            k: u64,
            p: [f32; 3],
            _: f32,
        ) -> Option<u32> {
            scene(|w| w.car = Some((k, p)));
            Some(3)
        }
        pub fn take_garage_result(
            _: &GameThread,
            _: u64,
            _: &RvaTable,
            j: Option<(u32, u64)>,
        ) -> Option<bool> {
            j.map(|(i, k)| i == 3 && scene(|w| w.car.unwrap().0 == k))
        }
    }
}
pub mod natives {
    use super::{entity::GameThread, scene};
    pub use original_game::natives::ret_i32;
    pub use original_game::natives::{Arg, ret_bool, ret_vec3, rva};
    fn vec3([x, y, z]: [f32; 3]) -> [u64; 2] {
        [
            x.to_bits() as u64 | (y.to_bits() as u64) << 32,
            z.to_bits() as u64,
        ]
    }
    fn output(a: Arg, v: [f32; 4]) {
        let Arg::U64(addr) = a else {
            panic!("missing output argument")
        };
        assert_ne!(addr, 0);
        assert_eq!(addr % 16, 0);
        // SAFETY: the test calls this only synchronously from World::meter and
        // World::floor with a live local Out containing four aligned floats.
        unsafe { *(addr as *mut [f32; 4]) = v }
    }
    pub fn call(_: &GameThread, _: u64, id: u64, a: &[Arg]) -> Option<[u64; 2]> {
        use Arg::*;
        use rva::*;
        scene(|w| {
            let x = match id {
                DOES_ENTITY_EXIST | 0x03C0CE60 | 0x044C02B0 => 1u64,
                SET_ENTITY_COLLISION | 0x03C12E30 | 0x03C11D20 => 0,
                0x03C09B60 => 1,
                SET_ENTITY_INVINCIBLE => {
                    w.protected = a[1] == Bool(true);
                    0
                }
                IS_PED_IN_ANY_VEHICLE => w.aboard as u64,
                IS_ENTITY_DEAD
                | IS_PLAYER_SWITCH_IN_PROGRESS
                | IS_SCREEN_FADED_OUT
                | 0x04BF56C0
                | 0x04469E80
                | 0x04A87930 => 0,
                0x03C0DE10 => w.held as u64,
                FREEZE_ENTITY_POSITION => {
                    let Bool(v) = a[1] else { panic!() };
                    w.held = v;
                    0
                }
                SET_ENTITY_COORDS_NO_OFFSET => {
                    let Vec3(p) = a[1] else { panic!() };
                    w.pos = p;
                    0
                }
                GET_ENTITY_COORDS => return Some(vec3(w.pos)),
                0x044C0DE0 => w.marked as u64,
                0x044BE440 => return Some(vec3([72., 55., 0.])),
                0x03E85910 => {
                    if w.no_floor {
                        return Some([0, 0]);
                    }
                    output(a[1], [4., 0., 0., 0.]);
                    output(a[2], [0., 0., 1., 0.]);
                    1
                }
                0x04A86FC0 => {
                    output(a[1], [40., 0., 0., 0.]);
                    output(a[2], [w.fuel, 0., 0., 0.]);
                    0
                }
                0x04A865D0 => 0.82f32.to_bits() as u64,
                0x04A86150 => 0.45f32.to_bits() as u64,
                0x04A88170 => w.nitro as u64,
                0x04A89130 => 0,
                0x04A907B0 => {
                    assert_eq!(a[1], F32(1.));
                    w.filled = true;
                    0
                }
                0x04A93300 => {
                    w.repair = true;
                    0
                }
                0x04A90D90 => {
                    assert_eq!(a[1], F32(1.));
                    w.fuel = 40.;
                    0
                }
                0x044C27D0 => {
                    let F32(d) = a[0] else { panic!() };
                    w.zoom = d;
                    0
                }
                0x044C2540 => {
                    w.zoom = 0.;
                    0
                }
                _ => panic!("unsupported simulated operation {id:x}"),
            };
            Some([x, 0])
        })
    }
}
mod drive_adapter {
    use super::*;
    use Action::*;
    fn setup() -> (drive::Driver, Instant) {
        road::reset();
        road::show(None);
        scene(|w| {
            *w = Sim {
                pos: HOME,
                marked: true,
                fuel: 8.,
                ..Default::default()
            }
        });
        (drive::Driver::default(), Instant::now())
    }
    fn tick(d: &mut drive::Driver, t: Instant, ms: u64) {
        d.tick(
            &entity::GameThread,
            100,
            &rva::RvaTable {
                local_player_ped: 1,
                current_vehicle: 2,
            },
            t + Duration::from_millis(ms),
            true,
            true,
        )
    }
    #[test]
    fn protection_is_removed_when_leaving_solo() {
        let (mut d, t) = setup();
        d.set_solo(true);
        scene(|w| w.flags = 1);
        tick(&mut d, t, 0);
        assert!(scene(|w| w.protected));
        d.set_solo(false);
        tick(&mut d, t, 16);
        assert!(!scene(|w| w.protected));
        tick(&mut d, t, 1200);
        assert!(!scene(|w| w.protected));
    }
    #[test]
    fn preview_clears_on_close_and_ignores_late_results() {
        let (mut d, t) = setup();
        let model = road::key(0, 0).unwrap();
        road::show(Some(model));
        tick(&mut d, t, 0);
        tick(&mut d, t, 100);
        assert!(scene(|w| w.preview.is_none()));
        tick(&mut d, t, 600);
        tick(&mut d, t, 630);
        assert!(scene(|w| w.held && w.preview == Some(model)));
        road::show(None);
        tick(&mut d, t, 650);
        assert!(scene(|w| !w.held && w.preview.is_none() && w.car.is_none()));
        road::show(Some(model));
        tick(&mut d, t, 700);
        tick(&mut d, t, 1400);
        road::show(None);
        tick(&mut d, t, 1450);
        assert!(scene(|w| !w.held && w.removals == 2 && w.car.is_none()));
    }
    #[test]
    fn preview_cleanup_never_removes_confirmed_spawn() {
        let (mut d, t) = setup();
        let model = road::key(0, 0).unwrap();
        road::show(Some(model));
        tick(&mut d, t, 0);
        tick(&mut d, t, 600);
        tick(&mut d, t, 630);
        assert!(road::queue(Spawn(model, 0)));
        tick(&mut d, t, 680);
        tick(&mut d, t, 730);
        tick(&mut d, t, 2000);
        assert!(scene(|w| !w.held
            && w.preview.is_none()
            && w.car.unwrap().0 == model
            && w.removals == 1));
        road::show(None);
    }
    #[test]
    fn waypoint_and_return_release_the_player() {
        let (mut d, t) = setup();
        assert!(road::queue(Pin));
        tick(&mut d, t, 0);
        assert!(scene(|w| w.held));
        tick(&mut d, t, 100);
        tick(&mut d, t, 700);
        assert!(road::status().1);
        assert_eq!(scene(|w| (w.pos, w.held)), ([72., 55., 5.], false));
        assert!(road::queue(Undo));
        for n in [800, 900, 1500] {
            tick(&mut d, t, n)
        }
        assert_eq!(scene(|w| (w.pos, w.held)), ([16., 20., 5.25], false));
    }
    #[test]
    fn missing_floor_times_out_and_rolls_back() {
        let (mut d, t) = setup();
        scene(|w| w.no_floor = true);
        assert!(road::queue(Pin));
        tick(&mut d, t, 0);
        tick(&mut d, t, 500);
        assert_ne!(scene(|w| w.pos), HOME);
        tick(&mut d, t, 8200);
        assert_eq!(scene(|w| (w.pos, w.held)), (HOME, false));
        assert!(!road::status().1);
    }
    #[test]
    fn missing_pin_and_mission_cannot_move_player() {
        let (mut d, t) = setup();
        scene(|w| w.marked = false);
        assert!(road::queue(Pin));
        tick(&mut d, t, 0);
        assert!(road::status().0.contains("метку"));
        scene(|w| {
            w.marked = true;
            w.mission = true
        });
        assert!(road::queue(Pin));
        tick(&mut d, t, 100);
        assert_eq!(scene(|w| (w.pos, w.held)), (HOME, false));
        assert!(road::status().0.contains("свободной"));
    }
    #[test]
    fn passenger_cannot_move_repair_or_spawn() {
        let (mut d, t) = setup();
        scene(|w| {
            w.aboard = true;
            w.passenger = true
        });
        for a in [Repair, Pin, Spawn(road::key(0, 0).unwrap(), 1)] {
            assert!(road::queue(a));
            tick(&mut d, t, 0);
            assert!(road::status().0.contains("водителю"));
        }
        assert!(scene(|w| !w.held && !w.repair && w.car.is_none()));
    }
    #[test]
    fn driver_meter_and_installed_nitro() {
        let (mut d, t) = setup();
        scene(|w| w.aboard = true);
        tick(&mut d, t, 0);
        let c = road::current(t);
        assert_eq!(
            (c.engine, c.body, c.fuel, c.nitro),
            (Some(82), Some(45), Some(20), Some(0))
        );
        assert!(road::queue(Nitro));
        tick(&mut d, t, 10);
        assert!(!scene(|w| w.filled));
        scene(|w| w.nitro = true);
        for a in [Nitro, Refuel, Repair] {
            assert!(road::queue(a));
            tick(&mut d, t, 50)
        }
        assert!(scene(|w| w.repair && w.filled));
        tick(&mut d, t, 250);
        let c = road::current(t + Duration::from_millis(250));
        assert_eq!((c.fuel, c.nitro), (Some(100), Some(1)));
    }
    #[test]
    fn garage_uses_selected_car_and_distance_and_throttles() {
        let (mut d, t) = setup();
        let k = road::key(2, 0).unwrap();
        assert!(road::queue(Spawn(k, 2)));
        tick(&mut d, t, 0);
        assert_eq!(scene(|w| w.car), Some((k, [16., 34., 4.65])));
        tick(&mut d, t, 100);
        assert!(road::status().0.contains("создан"));
        assert!(road::queue(Spawn(k, 1)));
        tick(&mut d, t, 200);
        assert!(road::status().0.contains("секунды"));
    }
    #[test]
    fn radar_changes_and_releases_during_missions() {
        let (mut d, t) = setup();
        scene(|w| w.radar = 3);
        tick(&mut d, t, 0);
        assert_eq!(scene(|w| w.zoom), 300.);
        scene(|w| w.mission = true);
        tick(&mut d, t, 200);
        assert_eq!(scene(|w| w.zoom), 0.);
        scene(|w| w.mission = false);
        tick(&mut d, t, 400);
        assert_eq!(scene(|w| w.zoom), 300.);
        scene(|w| w.radar = 0);
        tick(&mut d, t, 600);
        assert_eq!(scene(|w| w.zoom), 0.);
    }
}
