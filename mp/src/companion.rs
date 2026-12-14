// SPDX-License-Identifier: GPL-3.0-or-later
//! Predictable motion of a local practice peer. No access to game memory.
use vicelink_mp_proto::{PlayerDiscreteState as Move, PlayerState, pflag};
#[derive(Default)]
pub struct Follow {
    pub state: Option<PlayerState>,
    pub pin: Option<[f32; 3]>,
    pub regroup: bool,
}
impl Follow {
    pub fn tick(
        &mut self,
        host: PlayerState,
        model: u64,
        dt: f32,
        mode: u8,
        spacing: u8,
        passenger: bool,
    ) -> Option<PlayerState> {
        if !host.is_valid() || !crate::road::valid(host.pos) || model == 0 || !dt.is_finite() {
            return None;
        }
        let (s, c) = host.heading_deg.to_radians().sin_cos();
        // Keep to the side and a little behind, even at zero velocity.
        let gap = [2., 4., 7.][usize::from(spacing.min(2))];
        let anchor = [
            host.pos[0] + s * gap + c * 1.25,
            host.pos[1] - c * gap + s * 1.25,
            host.pos[2],
        ];
        let mut v = PlayerState {
            model_hash: model,
            flags: pflag::ON_FOOT,
            heading_deg: host.heading_deg,
            pos: anchor,
            ..Default::default()
        };
        if !self.regroup
            && let Some(prev) = self.state
        {
            v.pos = prev.pos;
            if prev.in_vehicle() && !host.in_vehicle() {
                v.pos = anchor
            }
        }
        let regroup = std::mem::take(&mut self.regroup);
        let target = match mode {
            _ if regroup => anchor,
            1 => v.pos,
            2 => self.pin.unwrap_or(v.pos),
            _ => anchor,
        };
        let [a, b, z] = std::array::from_fn(|i| target[i] - v.pos[i]);
        let len = a.hypot(b).hypot(z);
        if passenger && mode == 0 && host.in_vehicle() && host.seat == 0 && host.vehicle_net_id != 0
        {
            v.flags = pflag::IN_VEHICLE;
            v.vehicle_net_id = host.vehicle_net_id;
            v.seat = 1;
            v.state_id = Move::InVehicle;
            v.pos = host.pos;
            v.vel = host.vel;
        } else if host.has_flag(pflag::PAUSED) {
            v.flags |= pflag::PAUSED
        } else if len > 42. && mode == 0 {
            v.pos = anchor
        } else if len > 0.15 && dt > 0. {
            let dt = dt.clamp(0.005, 0.12);
            let speed = (len * 2.0).clamp(0.6, 6.8).min(len / dt);
            let k = speed / len;
            v.vel = [a * k, b * k, z * k];
            for i in 0..3 {
                v.pos[i] += v.vel[i] * dt;
            }
            v.heading_deg = (-a).atan2(b).to_degrees().rem_euclid(360.);
            (v.state_id, v.move_blend_ratio) = if speed > 5.5 {
                (Move::Sprint, 3.)
            } else if speed > 2. {
                (Move::Run, 2.)
            } else {
                (Move::Walk, 1.)
            };
        }
        if !v.is_valid() || !crate::road::valid(v.pos) {
            return None;
        }
        self.state = Some(v);
        Some(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_stops_joins_and_exits() {
        let mut b = Follow::default();
        let mut h = PlayerState {
            pos: [15., 12., 3.],
            ..Default::default()
        };
        let v = b.tick(h, 22, 0.05, 0, 0, true).unwrap();
        assert_eq!(v.pos, [16.25, 10., 3.]);
        assert_eq!(v.model_hash, 22);
        h.pos[1] += 6.;
        assert_eq!(b.tick(h, 22, 0.05, 1, 0, true).unwrap().pos, v.pos);
        assert!(b.tick(h, 22, 0.05, 0, 0, true).unwrap().pos[1] > v.pos[1]);
        h.flags = pflag::IN_VEHICLE;
        h.vehicle_net_id = 54;
        let ride = b.tick(h, 22, 0.05, 0, 0, true).unwrap();
        assert!(ride.in_vehicle());
        assert_eq!(ride.seat, 1);
        h.flags = 0;
        h.vehicle_net_id = 0;
        assert!(!b.tick(h, 22, 0.05, 0, 0, true).unwrap().in_vehicle());
    }
    #[test]
    fn follows_a_pin_and_validates_the_host() {
        let mut b = Follow {
            pin: Some([10., 14., 2.]),
            ..Default::default()
        };
        let mut h = PlayerState {
            pos: [10., 10., 2.],
            ..Default::default()
        };
        for _ in 0..90 {
            b.tick(h, 8, 0.04, 2, 0, false).unwrap();
        }
        assert!((b.state.unwrap().pos[1] - 14.).abs() < 0.2);
        h.pos[0] = f32::NAN;
        assert!(b.tick(h, 8, 0.04, 0, 0, false).is_none());
    }
}
