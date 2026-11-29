//! The monitor consoles: placement 0x30 (`Monitor_Create` 0x1b08b0, `Monitor_Activate` 0x1b0058,
//! `Monitor_Update` 0x1afcc8).
//!
//! Semantics [M]:
//! - `Monitor_Create` 0x1b08b0: instance 0x14, class 0x38; `obj+0xF6` = param 0 (the monitor
//!   group id, matched against the sensors' param-6 byte); param 1 == 0 → health 1.0
//!   (shootable), else health 0 (immune).
//! - `Monitor_Activate` 0x1b0058 (the E path, `Player_Activate` case 0x38): requires state 0 and
//!   a class-3 activator; picks a sensor from `CameraList` (param 5 == 0, not destroyed) whose
//!   `+0x5E` (param 6) equals the monitor's group; state 2; `Camera_SetUpdator` (the view renders
//!   the sensor's pose — draw side), `Input_SetAction(0xE)`; `Player_Disable`; HUD panes.
//! - `Monitor_Update` 0x1afcc8 while viewing: writes
//!   `switch_channels[watched_sensor+0x5C] = 1` (the sensor's param-8 monitor-view channel) every
//!   tick, mirrors the sensor pose into the viewer (draw side) and sets the sensor's +0x60
//!   unhide; action 0xE cycles forward to the next same-group camera, and with none left (or the
//!   watched camera disabled with no other) restores and cools down (state 9 → … → 4 → 0).
//! - Shot (`Monitor_ApplyDamage`): health − damage < 0 → `Control_NextLOD`, state 3 and
//!   `Explode_Create(r·6, r, 0.5, …, script 0x6000027, 200, 200)`.
//!
//! The view itself (the camera's picture, the frozen player, the pane-16 HUD) is the Sim's: it
//! reads [`Monitors::viewing`] (nf-view `Sim::sec_cam`).

use crate::triggers::Channels;
use crate::world::V3;
use nf_formats::level::Level;

#[derive(Clone, Debug)]
pub struct Monitor {
    pub placement: usize,
    /// The object position (obj+0x80 stand-in: the placement translation).
    pub pos: V3,
    /// `obj+0xF6` = param 0 — the group id matched against the sensors' param-6 byte.
    pub group: u8,
    /// param 1 == 0 → 1.0 (shootable), else 0.0 (immune) [M 0x1b08b0:16-21].
    pub health: f32,
    /// obj+0xF4: 0 idle, 2 viewing, 3 destroyed, 9..4 the exit cooldown [M 0x1b0058/0x1afcc8].
    pub state: u8,
    /// The watched sensor's index into `Sensors::list` while state 2.
    pub watched: Option<usize>,
    /// obj+0x80, the world sphere centre (the glist's local centre through the object matrix
    /// [M Control_BuildWorldSph 0x133070:19-29]): where the destroyed console's blast sits
    /// [M 0x1afcc8:44-46 `Explode_Create(…, obj+0x80, …)`].
    pub sph_c: V3,
    /// obj+0x8C, the glist sphere radius (scale 1.0 at create [M 0x133070:31]). The destroyed
    /// console's blast takes it as its radius and r·6 as its script scale [M 0x1afcc8:44-46].
    pub radius: f32,
}

/// The destroyed console's `Explode_Create(r·6, r, 0.5, obj, obj+0x80, …, 0x6000027, 200, 200, 0,
/// 0)` [M 0x1afcc8:44-46; disasm 0x1afdb8-0x1afdf8: FPR 12 = obj+0x8C × 6.0, FPR 13 = obj+0x8C, FPR 14 =
/// 0.5], with `Explode_Create`'s own `radius < 0.5 → damage = 0` and no `Camera_Shake` there
/// [M 0x17cbd0:60-65].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorBlast {
    pub pos: V3,
    pub radius: f32,
    pub damage: f32,
    pub scale: f32,
}

/// The blast script the console's death plays [M 0x1afcc8:46].
pub const BLAST_SCRIPT: u32 = 0x0600_0027;

impl Monitor {
    /// The death blast of this console (see `MonitorBlast`).
    pub fn blast(&self) -> MonitorBlast {
        let r = self.radius;
        MonitorBlast { pos: self.sph_c, radius: r, damage: if r < 0.5 { 0.0 } else { 0.5 }, scale: r * 6.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Monitors {
    pub list: Vec<Monitor>,
}

impl Monitors {
    /// `Monitor_Create` over the main map's 0x30 placements (placement order, case 0x30
    /// [M 0x1d04f0]). The position is the placed object's glist-bounds centre — 07000001's
    /// monitor (#105 `room_communication_tv`) sits at the identity transform with world-space
    /// object verts [D placements], like the rooms; the game keys the placed object's own
    /// obj+0x80 (rebuilt from the matrix + glist centre by the 0x1336f8 pass 6).
    pub fn create(level: &Level) -> Monitors {
        let Some(m) = level.main_map() else { return Monitors::default() };
        let mut list = Vec::new();
        for (i, p) in level.maps[m].placements.iter().enumerate() {
            if p.flags & 0xff != 0x30 { continue; }
            let param = |k: u32| p.params.iter().find(|(j, _)| *j == k).map_or(0, |&(_, v)| v);
            let (lo, hi) = crate::props::bounds(level, m, p);
            let pos = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
            list.push(Monitor {
                placement: i,
                pos,
                group: (param(0) & 0xff) as u8,
                health: if param(1) == 0 { 1.0 } else { 0.0 },
                state: 0,
                watched: None,
                sph_c: crate::props::object_centre(level, m, p),
                radius: crate::props::object_radius(level, m, p),
            });
        }
        Monitors { list }
    }

    /// `Monitor_Activate` 0x1b0058: state 0 → pick the group's first `CameraList` sensor
    /// (`Sensor.listed`, not disabled) → state 2. Called with the use key; while state 2 the
    /// same edge is action 0xE (cycle or exit) [M 0x1afcc8's update arm].
    pub fn activate(&mut self, i: usize, sensors: &crate::sensor::Sensors) -> bool {
        let Some(m) = self.list.get_mut(i) else { return false };
        if m.state == 3 { return false; }
        if m.state == 2 { return self.cycle(i, sensors); }
        if m.state != 0 { return false; }
        let group = m.group;
        // `CameraList` is `LList_Add`'s append order = `Sensor_Create` order (placement order)
        // [M 0x1cca28; 0x1af010:135-137]; the walk skips state-3 cameras [M 0x1b0058:19-31].
        let first = Self::next_in_group(sensors, group, 0);
        match first {
            Some(si) => { m.state = 2; m.watched = Some(si); true }
            None => false,
        }
    }

    /// The first listed, not-disabled camera of `group` at list position `from` or later.
    fn next_in_group(sensors: &crate::sensor::Sensors, group: u8, from: usize) -> Option<usize> {
        sensors.list.iter().enumerate().skip(from)
            .find(|(_, s)| s.listed && s.monitor_id == group && s.state != 3)
            .map(|(si, _)| si)
    }

    /// `Monitor_Update` 0x1afcc8's action-0xE arm (`Input_Action(viewer, 0xe, 4)`, the fresh
    /// press [M :105-137]): the walk starts at the watched camera's NEXT list node and runs
    /// forward to the list's end — no wrap — for the next same-group camera not in state 3;
    /// none left → `piVar3[1] = 0` → the restore (`Camera_SetUpdator(…, 0x18f5d8)`,
    /// `Player_Enable`, panes 16 off / 0 and 1 on) and state 9 [M :138-147]. Returns true
    /// (the press is consumed either way).
    pub fn cycle(&mut self, i: usize, sensors: &crate::sensor::Sensors) -> bool {
        let Some(m) = self.list.get_mut(i) else { return false };
        if m.state != 2 { return false; }
        let from = m.watched.map_or(sensors.list.len(), |w| w + 1);
        match Self::next_in_group(sensors, m.group, from) {
            Some(si) => m.watched = Some(si),
            None => { m.state = 9; m.watched = None; }
        }
        true
    }

    /// The monitor being viewed and its camera — state 2 with a watched sensor: the player is
    /// disabled (`Player_Disable(player, 0)` [M 0x1b0058:45]), the viewer shows the camera's
    /// matrix (`Mat_Copy(camera+0x90, viewer+0x120)` every tick [M 0x1afcc8:155]) and the HUD
    /// runs pane 16 with panes 0/1 off [M 0x1b0058:47-49].
    pub fn viewing(&self) -> Option<(usize, usize)> {
        self.list.iter().enumerate().find_map(|(i, m)| (m.state == 2).then_some(m.watched.map(|w| (i, w))).flatten())
    }

    /// `Monitor_Update` 0x1afcc8's per-tick body: while viewing, a watched camera gone to state 3
    /// hands over to the next same-group camera after it, then from the list's head, else the
    /// view ends [M :63-104]; the viewed camera's monitor-view channel latches 1 every tick and
    /// its +0x60 hide latch sets [M :150-156]. The exit cooldown counts 9 → 4 one per tick, then 4 → 0
    /// (states 5..9 decrement, 4 resets [M :68-83]) — six ticks before E can re-enter.
    pub fn tick(&mut self, sensors: &mut crate::sensor::Sensors, channels: &mut Channels, frame: u32) {
        for m in &mut self.list {
            match m.state {
                2 => {
                    if let Some(w) = m.watched {
                        if sensors.list.get(w).is_none_or(|s| s.state == 3) {
                            m.watched = Self::next_in_group(sensors, m.group, w + 1)
                                .or_else(|| Self::next_in_group(sensors, m.group, 0));
                            if m.watched.is_none() { m.state = 9; }
                        }
                    }
                    if let Some(si) = m.watched {
                        if let Some(s) = sensors.list.get_mut(si) {
                            // `uVar2 = *(u16 *)(sensor_ext+0x5C); if (uVar2 != 0)
                            // switch_channels[uVar2] = 1;` [M 0x1afcc8:150-153]: a zero word (every
                            // disc camera's param 8 [D census]) writes nothing, and a non-zero one is
                            // a bare store with no switch_channels_time stamp.
                            let c = s.monitor_ch as usize;
                            if c != 0 && c < channels.v.len() {
                                channels.v[c] = 1;
                                if let Some(w) = &mut channels.writes { w.push((c as u8, 1, frame, 0)); }
                            }
                            s.unhidden = true;
                        }
                    }
                }
                4 => m.state = 0,
                1 | 5..=9 => m.state -= 1,
                _ => {}
            }
        }
    }

    /// The bullet arm (`Monitor_ApplyDamage`): health − damage < 0 → state 3 + the explode event.
    /// Returns the destroyed monitor's position when this shot destroyed one — the blast sits at
    /// THAT monitor's obj+0x80 [M Monitor_Update 0x1afcc8:44-46], not at whichever monitor died
    /// first. Immune monitors (param 1 != 0, health 0) never die [M 0x1b08b0:16-21].
    pub fn bullet_hit(&mut self, a: V3, b: V3, damage: f32) -> Option<MonitorBlast> {
        for m in &mut self.list {
            if m.state == 3 || m.health <= 0.0 { continue; }
            // The use-sphere stand-in (crate::props::seg_box's rule): the segment's AABB against
            // the monitor's small box.
            let (lo, hi) = ([m.pos[0] - 0.6, m.pos[1] - 0.6, m.pos[2] - 0.6], [m.pos[0] + 0.6, m.pos[1] + 0.6, m.pos[2] + 0.6]);
            let hit = (0..3).all(|k| a[k].max(b[k]) >= lo[k] && a[k].min(b[k]) <= hi[k]);
            if hit {
                m.health -= damage;
                if m.health < 0.0 {
                    m.state = 3;
                    m.watched = None;
                    return Some(m.blast());
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> Monitor {
        Monitor { placement: 0, pos: [0.0, 6.0, 0.0], group: 1, health: 1.0, state: 0, watched: None, sph_c: [0.0, 6.0, 0.0], radius: 0.583 }
    }

    #[test]
    fn activating_picks_the_group_sensor_and_the_view_writes_its_monitor_channel() {
        // 07000001: the monitor's p0 = 1 and the camera sensor's p6 = 1 [D placements dump];
        // the sensor's p8 (monitor_ch) is 0 here, so the game writes switch_channels[0] = 1
        // every viewed tick [M 0x1afcc8 — `switch_channels[sensor_inst+0x5C] = 1`].
        let mut mons = Monitors { list: vec![monitor()] };
        let mut sensors = crate::sensor::Sensors { list: vec![crate::sensor::Sensor {
            placement: 1, pos: [1.0; 3], matrix: Default::default(), quat: Default::default(),
            keys: Vec::new(), limit: 0, step: 0.0, t: 0.0, cos_half: 0.0, sin_half: 0.0,
            range: 6.0, out: 0, disable: 0, monitor_id: 1, listed: true, lens: 0, mount: 0,
            monitor_ch: 0, state: 0, detect: 0.0, beep: 0.0, seen: 0, last_hit: false, unhidden: false, beam_len: 0.0, blind: false, hum: 0,
        }], heard: Vec::new() };
        assert!(mons.activate(0, &sensors), "state 0 + a group-1 listed sensor → state 2 [M 0x1b0058]");
        assert_eq!(mons.list[0].state, 2);
        let mut ch = Channels::default();
        mons.tick(&mut sensors, &mut ch, 10);
        assert!(!ch.on(0), "a zero monitor-view word writes nothing [M 0x1afcc8:150-153 `if (uVar2 != 0)`]");
        // A non-zero word latches every viewed tick, a bare store with no time stamp.
        sensors.list[0].monitor_ch = 0x21;
        ch.time[0x21] = 0;
        mons.tick(&mut sensors, &mut ch, 11);
        assert!(ch.on(0x21) && ch.time[0x21] == 0, "the sensor's +0x5C channel latches, unstamped [M 0x1afcc8:150-153]");
        assert!(sensors.list[0].unhidden, "the sensor's +0x60 unhide sets while viewed [M 0x1afcc8]");
    }

    #[test]
    fn the_sister_idle_monitor_never_writes_and_a_shot_destroys_the_console() {
        // Sister: no activation → no channel, ever.
        let mut mons = Monitors { list: vec![monitor()] };
        let mut sensors = crate::sensor::Sensors { list: Vec::new(), heard: Vec::new() };
        let mut ch = Channels::default();
        mons.tick(&mut sensors, &mut ch, 10);
        assert!(!ch.on(0), "an idle monitor writes nothing");
        assert!(mons.activate(0, &sensors) == false, "no same-group sensor → the activate refuses");
        // A 1.0-health console dies to one 25-damage bullet [M Monitor_ApplyDamage].
        let mut mons = Monitors { list: vec![monitor()] };
        assert_eq!(mons.bullet_hit([-1.0, 6.0, 0.0], [1.0, 6.0, 0.0], 25.0).map(|b| b.pos), Some([0.0, 6.0, 0.0]));
        assert_eq!(mons.list[0].state, 3, "state 3 [M Monitor_ApplyDamage]");
        // The sister miss.
        let mut mons = Monitors { list: vec![monitor()] };
        assert_eq!(mons.bullet_hit([-1.0, 60.0, 0.0], [1.0, 60.0, 0.0], 25.0), None);
        assert_eq!(mons.list[0].state, 0);
    }
}
