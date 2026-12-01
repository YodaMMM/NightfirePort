//! The walkreal walker: drives Bond with the REAL input path only (`Sim::step_bond` + `Input`) —
//! no `bond.pos` writes after the spawn. The route is a list of waypoints; each waypoint carries an
//! optional action (E-press, wait, ladder climb, wire ride, crouch). Stuck detection reports the
//! neighbourhood (doors, triggers, floor) so a walk failure reads like a bug report.
//!
//! Task walkreal-a: the castle (07000001–04) and Mayhew (07000005–08) routes.

use nf_game::player::Input;
use nf_game::triggers::kind;
use nf_game::world::V3;
use nf_view::scene::Scene;

include!("damage_log.rs");

pub const TICKS_PER_SEC: u32 = 60;

/// faster-live-tests: the LENIENT leg's give-up cap (ticks). A lenient leg that burns this long is
/// a deterministic wedge (the give-up dumps show real geometry — wall/door frames), and the design
/// already treats the give-up as expected: the caller skips the node and the next one re-aims
/// [walk_nav_to]. On walkreal_07000001 every leg that genuinely arrives lands within 1800 ticks
/// while 25 wedged legs each burned the full 6000; 3000 keeps ~1.6× headroom over the longest real
/// arrival while halving the burn (~35 s on that binary alone). A shorter cap never changes an
/// ARRIVING leg's outcome — it only shortens how long a wedge burns before the documented skip —
/// and the non-lenient panic cap below stays 6000. The full-suite run validates the cap across
/// every walker user (23 binaries include common/walker.rs).
const LENIENT_GIVE_UP_TICKS: u32 = 3_000;

/// Wrap an angle into −π..π.
pub fn wrap_pi(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
    while a < -std::f32::consts::PI { a += std::f32::consts::TAU; }
    a
}

/// XZ distance.
/// The zero-g aim: in the spacewalk substates the view is the body matrix's forward row and
/// the scalar pitch is dead [M Player_ZeroG 0x192ab0:74], so the turn/look errors come from the
/// target direction in the body frame — the yaw error about the body up (turn rotates forward
/// toward the right row), the pitch error about the body right, the latter in look units (one
/// unit = π/2 rad, the port's rot_matrix argument). `None` outside zero-g.
pub fn zero_g_errs(sim: &nf_view::scene::Sim, at: V3) -> Option<(f32, f32)> {
    if !sim.bond.zero_g_active { return None; }
    let e = sim.bond.head();
    let d = [at[0] - e[0], at[1] - e[1], at[2] - e[2]];
    let m = sim.bond.zero_g_rot;
    let dot = |a: [f32; 3]| a[0] * d[0] + a[1] * d[1] + a[2] * d[2];
    let (r, u, f) = (dot(m[0]), dot(m[1]), dot(m[2]));
    let yaw = r.atan2(f);
    let pitch = u.atan2(r.hypot(f));
    Some((yaw, pitch / std::f32::consts::FRAC_PI_2))
}

pub fn dxz(a: V3, b: V3) -> f32 { ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

/// `Walker::shield_boxes`: would a tap from `eye` at `at` put a round into drone `s`'s posed hit
/// boxes? The centre ray and 8 rays on 1.5x the held gun's one-tap cone, each run to twice the
/// target's range, against every box (`damage::ray_box`, the test Bond's own rounds use).
pub fn shield_cone_hits(sim: &nf_view::scene::Sim, s: usize, eye: V3, at: V3) -> bool {
    let Some(sd) = sim.drones.list.get(s) else { return false };
    let data = nf_game::drone::Data {
        tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
        world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins,
        skeletons: &sim.skeletons, nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning,
        hitboxes: &sim.hitboxes, volumes: &sim.volumes, sfx: sim.sfx.as_ref(), models: &sim.models,
        surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: sim.drones.difficulty,
        ai_points: &sim.ai_points,
    };
    let boxes = sd.hit_boxes(&data);
    let spread = sim.weapons.records.get(sim.gun.weapon as usize).map_or(176.0, |w| {
        let f = |o: usize| f32::from_le_bytes(w[o..o + 4].try_into().unwrap());
        let flags68 = u32::from_le_bytes(w[0x68..0x6c].try_into().unwrap());
        nf_game::bullet::player_spread(f(0x24), f(0x98), 1, 1000, flags68, sim.aiming)
    });
    let ang = spread * 0.0014 * 1.5;
    let d = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
    let f = [d[0] / l, d[1] / l, d[2] / l];
    // two axes across the ray
    let up = if f[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let cr = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let nz = |v: V3| { let m = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9); [v[0] / m, v[1] / m, v[2] / m] };
    let u = nz(cr(f, up));
    let v = cr(u, f);
    let reach = 2.0 * l;
    let mut rays = vec![f];
    for k in 0..8 {
        let th = k as f32 * std::f32::consts::FRAC_PI_4;
        let (sn, cs) = th.sin_cos();
        let off = ang.tan();
        rays.push(nz([f[0] + (u[0] * cs + v[0] * sn) * off, f[1] + (u[1] * cs + v[1] * sn) * off, f[2] + (u[2] * cs + v[2] * sn) * off]));
    }
    rays.iter().any(|r| {
        let ray = [r[0] * reach, r[1] * reach, r[2] * reach];
        boxes.iter().any(|b| nf_game::damage::ray_box(eye, ray, b).is_some())
    })
}

fn walker_dx(a: V3, b: [f32; 3]) -> f32 { dxz(a, [b[0], b[1], b[2]]) }

/// What to do once the waypoint is reached (or while approaching it).
#[derive(Clone, Copy, Debug)]
pub enum Act {
    /// Just arrival.
    None,
    /// Face the point and hold the use key until it reacts (door opens / trigger fires), ≤ `use_ticks`.
    Use { use_ticks: u32 },
    /// Stand still N ticks on arrival (cut-scenes, door swings).
    Wait(u32),
    /// Approach the ladder's base and hold forward until Bond's feet pass `top_y` (the top lunge
    /// dismounts him [M Player_Climb]).
    Ladder { top_y: f32 },
    /// Ride the grabbed wire toward its B end with `input.strafe = 1` until dropped (mode 7
    /// [M Player_Wire 0x1977c0]).
    WireRide,
    /// Jump once on arrival.
    Jump,
    /// Toggle crouch on (hold) for the next leg.
    CrouchOn,
    /// Release crouch.
    CrouchOff,
}

#[derive(Clone, Copy, Debug)]
pub struct Wp {
    pub at: V3,
    pub act: Act,
    /// Arrival radius (xz), default 0.9.
    pub arrive: f32,
}

impl Wp {
    pub fn new(x: f32, y: f32, z: f32) -> Wp { Wp { at: [x, y, z], act: Act::None, arrive: 0.9 } }
    pub fn at(x: f32, y: f32, z: f32, act: Act) -> Wp { Wp { at: [x, y, z], act, arrive: 0.9 } }
    pub fn r(mut self, r: f32) -> Wp { self.arrive = r; self }
}

pub struct Report {
    /// Per-leg notes (label → ticks, end pos).
    pub legs: Vec<(String, u32, V3)>,
    pub stuck_events: Vec<String>,
    pub falls: Vec<String>,
}

/// The per-tick snapshot the replay-parity test compares (walker-side; the replay side captures
/// the same fields right after each replayed `step_bond`). Captured by `step_recorded` when
/// recording is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkTickState {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub health: f32,
    pub frame: u32,
    pub mission_end: Option<u32>,
}

/// NF_WALK_PAUSE="tick,n[;tick,n...]": the sweep knob for `pause_at` (unset in normal runs);
/// otherwise the test's own `with_pause` / `with_pauses` lever.
#[allow(dead_code)]
fn pause_env() -> Vec<(u32, u32)> {
    if let Ok(v) = std::env::var("NF_WALK_PAUSE") {
        return v.split(';').filter_map(|p| {
            let mut it = p.split(',').map(|x| x.trim().parse::<u32>().ok());
            Some((it.next()??, it.next()??))
        }).collect();
    }
    if let Some(v) = stream_lever() { return v; }
    PAUSE.with(|c| c.borrow().clone())
}

#[path = "stream_levers.rs"]
mod stream_levers;

/// The current stream batch's lever for the running test, by its name (`stream_levers.rs`): it
/// replaces the test's own stops exactly as NF_WALK_PAUSE does in a sweep.
#[allow(dead_code)]
pub fn stream_lever() -> Option<Vec<(u32, u32)>> {
    let t = std::thread::current();
    let name = t.name()?;
    stream_levers::LEVERS.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_vec())
}

thread_local! {
    /// The test's own pause lever (`with_pause`), read by `Walker::new`.
    static PAUSE: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs `f` with every Walker it creates idling `n` default ticks once at tick `t` (the walk
/// lever re-roll: a stream-shifting merge moves a lucky walk; this re-rolls it the way a player
/// who stopped for a moment would). Restored after `f`, also on a panic.
#[allow(dead_code)]
pub fn with_pause<R>(t: u32, n: u32, f: impl FnOnce() -> R) -> R { with_pauses(&[(t, n)], f) }

/// `with_pause` with several stops, in tick order.
#[allow(dead_code)]
pub fn with_pauses<R>(stops: &[(u32, u32)], f: impl FnOnce() -> R) -> R {
    struct Restore(Vec<(u32, u32)>);
    impl Drop for Restore { fn drop(&mut self) { let v = std::mem::take(&mut self.0); PAUSE.with(|c| *c.borrow_mut() = v); } }
    let _r = Restore(PAUSE.with(|c| c.replace(stops.to_vec())));
    f()
}

/// The walker over one loaded scene.
pub struct Walker {
    pub scene: Scene,
    /// Top Bond's health up every tick (the "enemies disabled for the walk" allowance; the pain
    /// pipeline still runs — flash, dir bits — so the walk is not a no-op).
    pub top_up_health: bool,
    /// Real-damage bookkeeping (damage_log.rs): live whenever the top-up is off.
    pub dmg: DamageLog,
    /// Drones kept standing every tick (an escort-leg allowance, opt-in; empty by default): health
    /// floored at 1000 while alive (god mode, like Bond's top-up). For walks that pin an escort's route rules, not the firefight.
    pub keep_alive: Vec<usize>,
    /// A one-shot idle at a tick (the walk_lever re-roll: `Some((tick, n))` idles n default ticks
    /// once `total_ticks` reaches tick). NF_WALK_PAUSE="tick,n" sets it for a sweep run.
    pub pause_at: Option<(u32, u32)>,
    /// The stops after `pause_at`, in order.
    pub pause_rest: Vec<(u32, u32)>,
    /// ai-sight-drawn-gate-4 (NF_ALARM_TRACE, additive): each drone's last logged state, so the
    /// trace prints only transitions + a 50-tick digest — the fail reads as the presser's walk.
    pub alarm_last: Vec<u8>,
    /// Stop the walk the moment `level_exit` is requested.
    pub stop_on_exit: bool,
    /// The cut-scene skip (the game's own skip action) while `disabled`. On by default (the walk
    /// cannot watch cut-scenes); a route that must NOT skip (a script whose channel writes the
    /// route depends on — walkreal-c's 07000016 launch chain and 0700001b defeat NIS) turns it
    /// off and drives `step_bond` itself for that segment.
    pub skip_cutscenes: bool,
    pub report: Report,
    pub total_ticks: u32,
    /// Called after every stepped tick with the scene and the tick count (an observer: a probe or a
    /// per-tick invariant check over a walk). `None` by default.
    pub on_step: Option<Box<dyn FnMut(&Scene, u32)>>,
    /// The first live team-1 guard seen below y −20: (tick, drone index, position).
    pub guard_fell: Option<(u32, usize, V3)>,
    guard_hist: Vec<Vec<String>>,
    guard_live: Vec<bool>,
    pos: V3,
    last_sample: V3,
    sample_tick: u32,
    stuck: u32,
    stuck_cycles: u32,
    sidestep: i32,
    /// The left nudge (`sidestep < 0`) counts back up to 0, OPT-IN. The ladder's `sidestep -= 1`
    /// only ends a right nudge: a left one (-60 / -40) grows forever, so Bond strafes left through
    /// every later leg until the next right nudge — on the 01 courtyard it carried him off the
    /// meet-plate lane into the east door's jamb. Default OFF: the walks tuned with the old
    /// behaviour keep it.
    pub sidestep_decays: bool,
    max_y: f32,
    pub lenient: bool,
    /// Opt-in tick cap for `walk_to`'s leg loop (real-health-00agent-01-hall-3, d3 only):
    /// `None` everywhere else — the door-phase advance dance needs a nav leg into the hall
    /// that STOPS after the exchange instead of wedging to the 3000-tick cap in the lane (the
    /// 16518→16593 measured linger is lethal). `Some(cap)` makes a leg return early after
    /// `cap` ticks (u32::MAX−1, not the wedge marker, so `walk_nav_to` does not re-bridge).
    /// Pure tick accounting: no RNG draw, no sim call — the other walks are byte-identical.
    pub nav_tick_cap: Option<u32>,
    /// Opt-in wound abort for `walk_to` (same round, d3 only): `Some(threshold)` makes a leg
    /// return early (u32::MAX−1, not the wedge marker) the first tick Bond's health drops more
    /// than `threshold` below the leg's start — the advance dance's leg must END on the first
    /// volley (the 36.0 captain burst is one-frame; the linger is the measured killer). `None`
    /// everywhere else; pure health reads, no RNG, no sim call.
    pub leg_abort_on_wound: Option<f32>,
    /// Opt-in kill abort for `walk_to` (real-health-00agent-01-hall-4, d3 only): `Some(named)`
    /// makes a leg return early (u32::MAX−1, not the wedge marker) the first loop head after ANY
    /// listed guard dies — the advance dance's leg must END the moment the walker's own return
    /// fire kills the advancer (the measured window: the free kill at 7217 and the captain's
    /// 40.6 frame 84 ticks later at 7301 while the leg kept walking [L the dance5 run]).
    /// `None` everywhere else; pure corpse/health reads, no RNG, no sim call.
    pub leg_abort_on_kill: Option<Vec<usize>>,
    /// Opt-in sight abort for `walk_to` (walks-1121-08-cabin, the 07000008 d3 pit excursion):
    /// `Some(di)` makes a leg return early (u32::MAX−1, not the wedge marker) the first loop head
    /// where guard `di` is visible (`DamageLog::visible`, the eye rays the stands use) — the
    /// excursion's stand must open the tick the line opens, not at the leg's end. `None`
    /// everywhere else; pure ray reads, no RNG, no sim call.
    pub leg_abort_on_sight: Option<usize>,
    /// Opt-in spotted abort for `walk_to` (the 02 geisha-1 plate leg): `Some(di)` makes a leg return
    /// early (u32::MAX−1) the first loop head where drone `di` has seen Bond (`ever_seen_3c`, the
    /// +0x228 & 8 bit a hostage killer's execution clock starts on [M 0x175ef0:82-90]). `None`
    /// everywhere else; a pure flag read.
    pub leg_abort_on_spotted: Option<usize>,
    /// `leg_abort_on_sight`'s range: the abort fires only with the guard within this many units
    /// (`f32::INFINITY` by default — every existing caller unchanged).
    pub leg_abort_sight_within: f32,
    /// Opt-in crouched legs for `walk_to` (real-health-00agent-01-hall-4, d3 only): the dance's
    /// RETREAT legs run crouched — the peek runs measured crouched Bond in the lane taking 0
    /// fire across 24 windows (the guards held z 13.5-19.4 [L]) — so the exit from the lane is
    /// unhittable even while the captain's volleys are in flight. Default false everywhere
    /// else; a pure input bit, no RNG, no sim call.
    pub leg_crouch: bool,
    /// Opt-in crouched door presses for `use_door` (real-health-00agent-01-hall-5, d3 only):
    /// the close-in walk and the E edges run CROUCHED — the merged stream parks the shotgun
    /// (#6, 0x1c) at the door mouth (5.7,6.3,14.7) and his bursts swept the standing press
    /// (two windows, 55.0 total [L the run0/run1 NF_DMG_TRACE traces]); the peek law says a
    /// crouched Bond in the lane takes 0 fire (the guards held z 13.5-19.4 [L the hall-4 peek
    /// runs]). Default false everywhere else; a pure input bit, no RNG, no sim call.
    pub use_door_crouch: bool,
    /// Inside the stuck ladder's hostile-body-block response (the arm's shoot/resupply run their
    /// own nested walks): the nested stuck ladders must fall through to the plain sidestep ladder
    /// instead of re-triggering the arm (the run-2 recursion: nav 5 flank 1 nav 1 flank 1 …).
    fighting_blocker: bool,
    /// `answer_spotted_killer`'s retry gate: a failed fight waits 300 ticks before the next.
    killer_cool_until: u32,
    /// The stuck ladder's hostile-body-block response, OPT-IN (the 02 real-health walk is the
    /// only setter). Default OFF: the shared walker must behave as master's everywhere else —
    /// "team 1" is every non-civilian dtype [M drone.rs:2147], so the ungated arm shot a
    /// cover guard at the 07 party (shooting fails the mission → level_exit mid-walk), and in
    /// the 16 launch centre it engaged an unkillable blocker for 10800 ticks, which the
    /// enclosing leg's 6000-tick give-up cap then charged as a wedge (walker.rs:853 panic) —
    /// 6 suite tests red across 4 binaries (level-02-every-objective-5 2026-10-31).
    pub body_block_response: bool,
    /// Opt-in (the 03 walks): a hostage killer who has spotted Bond is answered at once. The
    /// game's first sighting of a mode-4 drone starts an 8 s clock that ends in the hostage's
    /// execution (`DroneVision_HaveOpponentSight` 0x175ef0:88-90 → Global 0x15b830:50-57 →
    /// HostageKillerAttack 0x15c940), so a player who is seen by one turns and shoots him before
    /// walking on. Default false everywhere else.
    pub answer_hostage_killers: bool,
    /// Opt-in (the 03 00 Agent walk only): `answer_spotted_killer`'s walk back retraces the
    /// close-in's own fine trail (0.5-u samples, from the one nearest Bond after the fight back
    /// to the leg's start) instead of the 2-u breadcrumb, whose samples cut the 03 servant
    /// room's doorway corner and wedged the lane-2 leg at (12.8, -26.6). Default false: the d1
    /// and d2 walks keep the breadcrumb retrace they are tuned on.
    pub killer_back_fine: bool,
    /// `answer_spotted_killer`'s close-in range: a killer farther than this is run at first.
    /// 6.0 everywhere (the default); the 03 00 Agent walk opts in to its own value.
    pub killer_close_in_over: f32,
    /// `answer_spotted_killer`'s run-in stop: the run-in ends the tick a clean line to the
    /// killer opens within this many units. 5.0 everywhere (the default); the 03 00 Agent walk
    /// opts in to its own value.
    pub killer_stop_within: f32,
    /// `killer_back_fine`'s recorder: Some while a close-in runs.
    fine_trail: Option<Vec<V3>>,
    /// The nav-leg corner escape, OPT-IN (the 01 walk sets it). A lenient nav leg that wedges
    /// (its target sits behind a wall corner the direct steer presses into: the 01 hall's
    /// south wall + the east-door jamb at (5.45, 11.60), where the route's first node lay
    /// through the jamb) walks to a bridging nav node first — one with a clear line from Bond
    /// AND to the wedged target — then retries the target once. Legs that never wedge are
    /// untouched, so the default keeps master's walk everywhere else.
    pub bridge_wedged_nav: bool,
    /// The player's head shot, OPT-IN: `exposed_aim` takes the head box (part 5) whenever its
    /// round is clear. `NDrone2_HitDamage` 0x145558 multiplies a part-5 hit by
    /// `DroneDamage_Head` (the P2K's 3.5 lands 35 on the head, 5.25 on the torso at Easy [M;
    /// damage.rs's own pin]), so one
    /// hit drops the 12-health type-2 guards and the 24-health captains that the placement
    /// stats give 01-04 [L ee_02b.bin]; the torso-first aim spends 3-5 rounds a guard and ran
    /// the scripted walks dry. Within 6 u only (see `exposed_aim`). Default off so the other
    /// walks keep their fight timelines.
    pub prefer_head: bool,
    /// OPT-IN: in `shoot`, Bond backs away (aim held, trigger live) while the target or any
    /// other live guard stands inside this range — a player keeps a shotgun guard off arm's
    /// length. `DroneWeap_DoBulletAccuracy` 0x179740 forces every round to hit under 3.0 u
    /// (`if (dist < 3.0) bVar2 = true` [M :113-115]), so a fight at 1-2 u takes the whole volley.
    pub keep_off: Option<f32>,
    /// OPT-IN: the shortest gap in ticks between two trigger taps in `shoot_bounded` (default
    /// 15). A player against a tough target taps as fast as the gun re-arms.
    pub tap_gap: u32,
    /// OPT-IN (guard-radii-16-chasers): a fire tap with a grenade-family weapon in hand is a
    /// THROW, not a shot — the frag's 210-tick fuse then detonates beside Bond's own follow-up
    /// path (the measured 10959 self-blast death at (−5.83, −21.99, −163.14): the kill loop's
    /// dry re-arm cycled onto the frag 0x34, the next taps threw it, and the loot walks strolled
    /// into the blast — the ledger's two −10.00/−2.60 "world" hits, the frag record's own
    /// radius 8 / damage 100 [L USATxt.dat]). When set, `tick_fire` downgrades the throw to an
    /// idle tick and `switch_to_armed` cycles past the grenade hands, so every tap is a bullet.
    /// Default OFF — every other walk keeps master's behaviour.
    pub no_grenade_throws: bool,
    /// The first `no_grenade_throws` downgrade was logged (one line per walk, not per tap).
    grenade_downgrade_logged: bool,
    /// OPT-IN (batch-e-repin-1129): the fight-throw ability. `throw_at` throws the carried
    /// grenade or mine in hand at a point, along the view (the thrown round leaves along the
    /// crosshair, as the game's does), and `detonate` fires the Remote Mine's detonator.
    /// Both refuse while this is off. Default OFF: no walk throws unless it sets it.
    pub fight_throws: bool,
    /// OPT-IN: in `shoot_bounded`, a walled target west of this x is never flanked: the flank's
    /// perpendicular point lands inside a pocket beside the guard's pack, where a player would
    /// not walk to reach a guard he cannot see. Bond holds instead and returns after three holds,
    /// so the caller's round loop gets the window.
    pub flank_hold_x: Option<f32>,
    /// OPT-IN (real-health-00agent-01-hall-2, the 07000001 d3 walk): the z twin — a target whose
    /// pos[2] is NORTH of this z never takes a flank nav. The hall's aperture: the across guards
    /// never expose from the hold line, and the ladder's perpendicular flank point landed INSIDE
    /// the hall (run 5: the flank to (3.9,18.0) walked Bond across the aperture to his death at
    /// (6.6,13.3), #6's shotgun at 2.1 u [L the run-5 trace]) — the named loop already refuses
    /// the flank for across guards; this holds the same line inside `shoot`/`shoot_bounded` for
    /// every caller (the return-fire stands included). Bond holds instead.
    pub flank_hold_z: Option<f32>,
    /// OPT-IN (the 0700001b 00 Agent walk): steer the zero-g float away from a charging space
    /// laser's locked target when no hostile is within 10 u (see tick_inner). False by default.
    pub laser_dodge: bool,
    /// OPT-IN (the 07000015 / 07000016 real-damage walks): a live guard grenade (thrown by a
    /// team-1 drone, dead or alive) within its blast radius of Bond, horizontally and within 3 u
    /// of his height, makes him step straight away from it until it is spent; movement axes
    /// only, view and fire untouched. A player backs off a grenade at his feet. False by default.
    pub grenade_flee: bool,
    /// The walked path: a coarse breadcrumb of ground Bond actually covered (pushed in
    /// tick_inner, ~2 u resolution, 512 points). The resupply rule draws its corridor from it —
    /// see `resupply` for why the harness must not take off-path ammo detours.
    trail: Vec<V3>,
    /// real-health-00agent-01-hall-6 (opt-in, set only by the 07000001 d3 00 Agent walk):
    /// pickups `resupply` must not walk to. The press legs mark the hall's interior on the
    /// trail, so the nearest-on-trail rule admitted the interior boxes — the run10 ledger:
    /// the on-trail stock walked Bond to (7.1,14.3) then (6.3,16.8) DEEP and the walk died
    /// at 10270 at (6.76,14.88) to a west 0x1c volley there (the west lanes own the hall
    /// interior — hall-4's lever wording). Empty by default: every other walk unchanged.
    pub no_fetch: Vec<[f32; 3]>,
    /// real-health-00agent-01-hall-6 (opt-in): the ZONE form of the ban — `resupply` refuses
    /// every pickup whose z sits above this line. The static `no_fetch` spots miss boxes that
    /// spawn after the walk's entry (the run12 ledger: the (7.1,5.3,14.3) interior box was
    /// fetched even with the entry-time list set — it was not in the pickups list at entry).
    /// None by default: every other walk unchanged.
    pub no_fetch_z_above: Option<f32>,
    /// Per-tick drone watch (level-06-rook-door debugging, env-gated `NF_DRONE_WATCH="3,4"`):
    /// each listed drone's last logged state; tick_inner prints a line on every state change or
    /// >0.03 move, so a leg that runs inside walk_nav_to stays observable. Additive; no test sets
    /// it by default.
    pub drone_watch: Vec<usize>,
    watch_last: Vec<(u8, [f32; 3])>,
    /// level-06-rook-door-3 kill attribution (env-gated `NF_HEALTH_TRACE`, additive): every
    /// drone's health diffed each tick, so a death prints the last_damage/hit/blast evidence
    /// with the live bullet owners — the harness records no killer, this is the read.
    health_last: Vec<f32>,
    /// The friendly-fire shield (opt-in; the 01 escort sets the contact): while `Some(i)`,
    /// `shoot` refuses a tap whose aim line, extended past the target, would cross drone `i`'s
    /// torso — the game's bullets hit ANY drone [M Drone_CollisionHandler 0x140968:85-95 walks
    /// the +0xD0 contacts into NDrone2_DealWithObjHit with no team gate], and the real player
    /// steps off the line (the strafe) instead of shooting the escort. `None` = the old
    /// behaviour, every other caller unchanged.
    pub shield: Option<usize>,
    /// audit-voice-triggers-2 (opt-in; the 01 escort sets it): the shield's tap cone includes the
    /// game's spread cap (0.2464 rad — bullet::player_spread's 176-unit cap) so a moving volley
    /// whose pellets would cross the shielded contact is refused before it fires.
    pub shield_bloom: bool,
    /// master-reds-1121 (opt-in; the 16 kiko walk sets it): `shoot`'s yaw aims at the picked
    /// part's own x/z instead of the drone origin's. The pitch already aims at the part's height;
    /// with the yaw on the origin line a guard whose head box stands off his origin (AimStandFire
    /// 0x68's lean, 0.21 u at 2.3 u) is aimed BESIDE the head at head height, above the torso
    /// boxes: the 07000016 pit squad's #15 took 400 rounds without a hit (the part's own ray hits
    /// box 5 at t 0.94 [measured]). Off = master-exact.
    pub aim_part_yaw: bool,
    /// walk-01-agent (opt-in; the 01 Agent walk sets it): the shield test is the held gun's own
    /// cone against the contact's posed hit boxes instead of the 0.9 u + bloom-cap cylinder.
    /// Bond's round hits a drone iff its ray enters one of the drone's boxes [M Collide_Jointy
    /// 0x1ec180 via Bullet_update 0x12e7b0's pick], and a player round leaves the muzzle inside
    /// the record's cone: deviation <= (+0x24 + one tap's +0x98 bloom) x 0.0014 rad [M Bullet_init
    /// 0x12c5a0:139-180, bullet::player_spread / bullet::cone]. The tap is refused when the centre
    /// ray or any of 8 rays on 1.5x that cone's edge enters a contact box within twice the
    /// target's range. The cylinder over-refused: on 01 the settled contact stands ~0.74 u off
    /// the line to the pocket guards and the cylinder cone (1.1-1.7 u there) held the trigger
    /// for the whole fight while the guards' rounds passed him.
    pub shield_boxes: bool,
    /// courtyard-lamps: the channel-rise watch (opt-in; empty by default). Each tick a listed
    /// channel turns on, `rises` records (channel, walker tick, Bond's feet, the placement indices
    /// of the not-yet-deleted triggers writing that channel whose volume Bond's capsule touches) —
    /// which plate a walked route actually crossed first.
    pub rise_watch: Vec<u8>,
    pub rises: Vec<(u8, u32, V3, Vec<usize>)>,
    /// replay-parity (opt-in, `start_recording`): every stepped tick's exact input, appended by
    /// `step_recorded` in the replay file's own form. While recording, the sim is stepped with
    /// `to_parts()` of the just-pushed record — the sim sees exactly what is recorded — so a
    /// fresh load replaying this Vec is tick-for-tick identical. `None` (default): no recording,
    /// and the step is exactly the old direct `step_bond`.
    pub record_inputs: Option<Vec<nf_view::replay::TickInput>>,
    /// replay-parity (opt-in): the per-tick state the parity test compares — Bond pos/yaw,
    /// health, the drone frame and the mission_end latch, captured right after each recorded
    /// step. One entry per recorded tick, same order as `record_inputs`.
    pub record_states: Option<Vec<WalkTickState>>,
}

/// The stuck dump, public for the walkreal tests' own aim loops (walkreal-b2).
#[allow(dead_code)]
pub fn fail_dump_pub(scene: &Scene, target: V3, label: &str) -> String { fail_dump(scene, target, label) }

fn fail_dump(scene: &Scene, target: V3, label: &str) -> String {
    let sim = scene.sim.as_ref().unwrap();
    let p = sim.bond.pos;
    let seg = sim.world.segment(p, target);
    let mut s = format!(
        "STUCK at {label}: bond=({:.2},{:.2},{:.2}) target=({:.2},{:.2},{:.2}) d={:.2} grounded={} substate={} crouched={} head_bump={} floor_ny={:.2} disabled={} health={:.1} segment_to_target={:?}\n",
        p[0], p[1], p[2], target[0], target[1], target[2], dxz(p, target),
        sim.bond.grounded, sim.bond.substate, sim.bond.crouched, sim.bond.head_bump, sim.bond.floor_ny,
        sim.disabled, sim.drones.health.health, seg
    );
    let doors: Vec<String> = sim.drones.doors.list.iter()
        .filter(|d| dxz(d.pos, p) < 4.0)
        .map(|d| format!("door@({:.1},{:.1},{:.1}) kind={} state={:#x} pos01={:.2} ch_open={} ch_lock={} lock_flag={} approach={} lock_on={}",
            d.pos[0], d.pos[1], d.pos[2], d.kind, d.state, d.pos01, d.ch_open, d.ch_lock, d.locked_flag, d.approach,
            d.ch_lock != 0 && sim.drones.channels.on(d.ch_lock as u32)))
        .collect();
    s.push_str(&format!("doors nearby: {}\n", if doors.is_empty() { "none".into() } else { doors.join("; ") }));
    let trigs: Vec<String> = sim.drones.triggers.iter()
        .filter(|t| !t.tris.is_empty() && dxz(t.centre(), p) < 4.0 && !t.gone)
        .map(|t| format!("trig kind={} out={:#x} mask={:#x} at({:.1},{:.1},{:.1})", t.kind, t.out, t.mask, t.centre()[0], t.centre()[1], t.centre()[2]))
        .collect();
    s.push_str(&format!("triggers nearby: {}\n", if trigs.is_empty() { "none".into() } else { trigs.join("; ") }));
    let drones: Vec<String> = sim.drones.list.iter().enumerate()
        .filter(|(_, d)| d.present && !d.corpse && dxz(d.pos, p) < 3.0)
        .map(|(i, d)| format!("drone #{i} team {} state {:#x} at ({:.1},{:.1},{:.1}) hp {:.0}", d.team, d.state, d.pos[0], d.pos[1], d.pos[2], d.health))
        .collect();
    s.push_str(&format!("drones within 3 u: {}\n", if drones.is_empty() { "none".into() } else { drones.join("; ") }));
    // capsule-join-5: a corpse carries a body too (radius min(hip, 0.4) [M 0x140e90:124,142]);
    // a wedge dump that hides the corpses hides the blocker.
    let corpses: Vec<String> = sim.drones.list.iter().enumerate()
        .filter(|(_, d)| d.present && d.corpse && dxz(d.pos, p) < 3.0)
        .map(|(i, d)| format!("corpse #{i} state {:#x} at ({:.1},{:.1},{:.1})", d.state, d.pos[0], d.pos[1], d.pos[2]))
        .collect();
    s.push_str(&format!("corpses within 3 u: {}\n", if corpses.is_empty() { "none".into() } else { corpses.join("; ") }));
    let ring: Vec<String> = sim.drones.list.iter().enumerate()
        .filter(|(_, d)| d.present && !d.corpse && dxz(d.pos, p) >= 3.0 && dxz(d.pos, p) < 6.0)
        .map(|(i, d)| format!("drone #{i} team {} state {:#x} at ({:.1},{:.1},{:.1}) hp {:.0}", d.team, d.state, d.pos[0], d.pos[1], d.pos[2], d.health))
        .collect();
    s.push_str(&format!("drones 3-6 u: {}\n", if ring.is_empty() { "none".into() } else { ring.join("; ") }));
    let ground = sim.world.floor_below(p, 6.0);
    s.push_str(&format!("floor_below: {:?}\n", ground));
    s
}

impl Walker {
    /// The walked breadcrumb (public for the escort's plate-box probe — break-debris-shatter-2).
    pub fn trail_points(&self) -> &[V3] { &self.trail }

    pub fn new(mut scene: Scene) -> Walker {
        // The walk's sound runs as in play: voices end by their length, so the 256-node pool frees.
        nf_view::attach_headless_sound(&mut scene);
        let pos = scene.sim.as_ref().unwrap().bond.pos;
        let drone_watch: Vec<usize> = std::env::var("NF_DRONE_WATCH").ok()
            .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
        let watch_last = vec![(0u8, [0.0f32; 3]); drone_watch.len()];
        Walker {
            scene, top_up_health: true, dmg: DamageLog::new(), keep_alive: Vec::new(), pause_at: None, pause_rest: pause_env(), stop_on_exit: true, skip_cutscenes: true,
            report: Report { legs: Vec::new(), stuck_events: Vec::new(), falls: Vec::new() },
            total_ticks: 0, on_step: None, guard_fell: None, guard_hist: Vec::new(), guard_live: Vec::new(), pos, last_sample: pos, sample_tick: 0, stuck: 0, stuck_cycles: 0,
            sidestep: 0, sidestep_decays: false, max_y: pos[1], lenient: false,
            nav_tick_cap: None,
            leg_abort_on_wound: None,
            leg_abort_on_kill: None,
            leg_abort_on_sight: None,
            leg_abort_on_spotted: None,
            leg_abort_sight_within: f32::INFINITY,
            leg_crouch: false,
            use_door_crouch: false,
            trail: Vec::new(),
            no_fetch: Vec::new(),
            no_fetch_z_above: None,
            alarm_last: Vec::new(),
            drone_watch, watch_last,
            health_last: Vec::new(),
            shield: None, shield_bloom: false, aim_part_yaw: false, shield_boxes: false,
            fighting_blocker: false,
            killer_cool_until: 0,
            body_block_response: false,
            answer_hostage_killers: false,
            killer_back_fine: false,
            fine_trail: None,
            killer_close_in_over: 6.0,
            killer_stop_within: 5.0,
            bridge_wedged_nav: false,
            rise_watch: Vec::new(),
            rises: Vec::new(),
            prefer_head: false,
            keep_off: None,
            tap_gap: 15,
            no_grenade_throws: false,
            grenade_downgrade_logged: false,
            fight_throws: false,
            flank_hold_x: None,
            flank_hold_z: None,
            laser_dodge: false,
            grenade_flee: false,
            record_inputs: None,
            record_states: None,
        }
    }

    /// replay-parity: start recording every stepped tick's input and per-tick state. The
    /// recording rides the ONE step site (`step_recorded`, reached only through `tick_inner`),
    /// so every walker-stepped tick — nav legs, fights (the shared damage_log's reload branch
    /// included), waits, the recovery hops — lands in the record.
    pub fn start_recording(&mut self) {
        self.record_inputs = Some(Vec::new());
        self.record_states = Some(Vec::new());
    }

    /// The walker's ONE step site. `tick_inner` steps every walker tick through here, so every
    /// walker-stepped tick — and nothing else — goes through this function. Recording on: the
    /// tick's input is appended in the replay file's own form and the sim is stepped with
    /// `to_parts()` of it (the sim sees exactly what is recorded); the per-tick state is
    /// captured right after the step. Recording off: byte-identical to the old direct
    /// `step_bond` (replay-parity-walker-side-effects).
    fn step_recorded(&mut self, input: Input, fire: bool, reload: bool, use_key: bool) {
        let (input, fire, reload, use_key) = if let Some(rec) = self.record_inputs.as_mut() {
            let ti = nf_view::replay::TickInput::from_parts(&input, fire, reload, use_key);
            rec.push(ti);
            ti.to_parts()
        } else {
            (input, fire, reload, use_key)
        };
        self.scene.sim.as_mut().unwrap().step_bond(input, fire, reload, use_key);
        if let Some(st) = self.record_states.as_mut() {
            let sim = self.scene.sim.as_ref().unwrap();
            st.push(WalkTickState {
                pos: sim.bond.pos,
                yaw: sim.bond.yaw,
                health: sim.drones.health.health,
                frame: sim.drones.frame,
                mission_end: sim.drones.mission_end,
            });
        }
    }

    /// The top-up is on: the walker's flag, unless `NF_WALK_NO_TOPUP` turns it off binary-wide.
    pub fn tops_up(&self) -> bool { self.top_up_health && !no_topup_env() }

    /// After every stepped tick: read the damage (damage_log.rs), then top health up when on. A
    /// death on a real-damage walk panics with the death line (the walk cannot go on).
    pub fn after_step(&mut self) {
        self.dmg.active = !self.tops_up();
        let tick = self.total_ticks;
        self.dmg.note(self.scene.sim.as_ref().unwrap(), tick);
        if self.dmg.active && (tick % 60 == 0 || self.dmg.died.is_some()) {
            note_summary(self.total_ticks, self.dmg.summary(self.scene.sim.as_ref().unwrap()));
        }
        if self.dmg.active && self.dmg.die_panics {
            if let Some(d) = &self.dmg.died { panic!("[real-damage] {d}"); }
        }
        if self.tops_up() { self.scene.sim.as_mut().unwrap().drones.health.health = 100.0; }
        if let Some(f) = self.on_step.as_mut() { f(&self.scene, tick); }
        self.guard_fall_check(tick);
    }

    /// Observation only (no sim write, no RNG): a live team-1 guard below y −20 has left the
    /// level's floors (no SP floor sits that low). The first such tick is kept in
    /// `guard_fell`; `NF_GUARD_FALL_TRACE` prints it with the guard's last 40 ticks.
    fn guard_fall_check(&mut self, tick: u32) {
        let sim = self.scene.sim.as_ref().unwrap();
        let trace = std::env::var_os("NF_GUARD_FALL_TRACE").is_some();
        if self.guard_hist.len() < sim.drones.list.len() { self.guard_hist.resize(sim.drones.list.len(), Vec::new()); }
        if self.guard_live.len() < sim.drones.list.len() { self.guard_live.resize(sim.drones.list.len(), false); }
        for (i, d) in sim.drones.list.iter().enumerate() {
            // A live guard removed by the cel relink miss (`Drone_FellOutMap`: present and enabled
            // cleared, delete_me set) left the map the same way.
            let was_live = self.guard_live[i];
            self.guard_live[i] = d.present && d.team == 1 && !d.corpse;
            if was_live && !d.present && d.delete_me && self.guard_fell.is_none() {
                self.guard_fell = Some((tick, i, d.pos));
                if trace {
                    eprintln!("[guard-fall] t{tick} d#{i} REMOVED (fell out of the map) at ({:.2},{:.2},{:.2})", d.pos[0], d.pos[1], d.pos[2]);
                    for l in &self.guard_hist[i] { eprintln!("[guard-fall]   {l}"); }
                }
                if std::env::var_os("NF_GUARD_FALL_PANIC").is_some() { panic!("[guard-fall] d#{i} removed at {:?} t{tick}", d.pos); }
            }
            if !d.present || d.team != 1 || d.corpse { continue; }
            if trace {
                let h = &mut self.guard_hist[i];
                h.push(format!("t{tick} st {:#x} mode {} p ({:.3},{:.3},{:.3}) surf {} air {} cel {:?} bnd {} en {} hp {:.1}",
                    d.state, d.mode, d.pos[0], d.pos[1], d.pos[2], d.on_surface, d.in_air, d.obj_cel, d.bounded, d.enabled, d.health));
                if h.len() > 40 { h.remove(0); }
            }
            if d.pos[1] < -20.0 && self.guard_fell.is_none() {
                self.guard_fell = Some((tick, i, d.pos));
                if trace {
                    eprintln!("[guard-fall] t{tick} d#{i} skin {:#x} at ({:.2},{:.2},{:.2}) bond ({:.2},{:.2},{:.2})",
                        d.skin, d.pos[0], d.pos[1], d.pos[2], sim.bond.pos[0], sim.bond.pos[1], sim.bond.pos[2]);
                    for l in &self.guard_hist[i] { eprintln!("[guard-fall]   {l}"); }
                }
                if std::env::var_os("NF_GUARD_FALL_PANIC").is_some() { panic!("[guard-fall] d#{i} at {:?} t{tick}", d.pos); }
            }
        }
    }

    fn sim(&mut self) -> &mut nf_view::scene::Sim { self.scene.sim.as_mut().unwrap() }

    fn note_stuck(&mut self, msg: String) {
        self.report.stuck_events.push(msg);
        self.stuck_cycles += 1;
    }

    /// One tick with the given input; keeps Bond alive when `top_up_health` (damage suppressed —
    /// the "enemies may be disabled for the walk" allowance; falls are tracked in the report).
    /// A script cut-scene holding Bond (`disabled`) is SKIPPED through the game's own skip action
    /// (`Scripts::skip_request` = `Input_Action(−1, 0x19, 1)` [M nis.rs; fix-dev T1] — the walk
    /// cannot watch cut-scenes, and the skip is the real player's button).
    /// Walk a nav route by stepping EVERY node as its own waypoint (the direct final legs of
    /// `walk_nav_to` wedge on furniture the AI's node chain threads between). Returns false when
    /// no route exists. The per-node walks are lenient: a wedged node is skipped and the next
    /// node re-aims, so one bad node doesn't strand the walk.
    pub fn follow_nav_route(&mut self, target: V3, label: &str) -> bool {
        let pts = {
            let sim = self.scene.sim.as_ref().unwrap();
            nav_route(sim, self.pos, target)
        };
        let pts = match pts {
            Some(p) => p,
            None => {
                eprintln!("[walk] {label}: no nav route — the direct chain");
                let sim = self.scene.sim.as_ref().unwrap();
                let mut v = leg(sim, self.pos, target);
                v.pop();
                v
            }
        };
        for (k, p) in pts.iter().enumerate() {
            let _ = self.walk_to(Wp::new(p[0], p[1], p[2]).r(1.3), &format!("{label} node {k}"));
        }
        let _ = self.walk_to(Wp::new(target[0], target[1], target[2]).r(1.3), &format!("{label} end"));
        true
    }

    /// Walk to a tall-step target with a jump every 30 ticks (the player's own stair move when
    /// the step exceeds the walk's step-up): turn, run forward, hop. Returns on arrival or the
    /// y/xy cap.
    pub fn climb_stairs(&mut self, target: V3, label: &str, arrive: f32, max_ticks: u32) -> bool {
        eprintln!("[walk] {label}: climb begin (bond {:?})", self.scene.sim.as_ref().unwrap().bond.pos);
        let start = self.total_ticks;
        loop {
            if self.total_ticks - start >= max_ticks {
                eprintln!("[walk] {label}: climb cap (bond {:?} target {target:?})", self.scene.sim.as_ref().unwrap().bond.pos);
                return false;
            }
            if self.stop_on_exit && self.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { return true; }
            let p = self.scene.sim.as_ref().unwrap().bond.pos;
            let d = dxz(p, target);
            if d < arrive { return true; }
            let sim = self.scene.sim.as_ref().unwrap();
            let desired = (target[0] - p[0]).atan2(target[2] - p[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            let jump = self.total_ticks % 30 == 0 && sim.bond.grounded;
            let input = Input {
                turn: err.clamp(-0.08, 0.08),
                forward: if err.abs() > 1.0 { 0.0 } else { 1.0 },
                jump,
                ..Default::default()
            };
            self.tick(input, false);
        }
    }

    /// `climb_stairs` without the jump pulses: for slopes and slab seams where an airborne
    /// crossing re-links Bond onto a stacked cel's phantom floor (the 06 tunnel's landing: the
    /// ramp cel's ~48.07 plane runs under the 49.0 landing slab [D floor-map probe], the slab's
    /// own cel never pushes him while he rides it, and a mid-air re-link at the seam instead
    /// drops him into the south shaft void). Same steering as climb_stairs, no jump input ever.
    pub fn walk_slope(&mut self, target: V3, label: &str, arrive: f32, max_ticks: u32) -> bool {
        eprintln!("[walk] {label}: slope begin (bond {:?})", self.scene.sim.as_ref().unwrap().bond.pos);
        let start = self.total_ticks;
        loop {
            if self.total_ticks - start >= max_ticks {
                eprintln!("[walk] {label}: slope cap (bond {:?} target {target:?})", self.scene.sim.as_ref().unwrap().bond.pos);
                return false;
            }
            if self.stop_on_exit && self.scene.sim.as_ref().unwrap().drones.level_exit.is_some() { return true; }
            let p = self.scene.sim.as_ref().unwrap().bond.pos;
            if dxz(p, target) < arrive { return true; }
            let sim = self.scene.sim.as_ref().unwrap();
            let desired = (target[0] - p[0]).atan2(target[2] - p[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            let input = Input {
                turn: err.clamp(-0.08, 0.08),
                forward: if err.abs() > 1.0 { 0.0 } else { 1.0 },
                ..Default::default()
            };
            self.tick(input, false);
        }
    }

    pub fn tick(&mut self, input: Input, use_key: bool) {
        self.tick_inner(input, use_key, false, false);
    }

    /// Reload to a full clip (the game's R held ~100 ticks — the R branch refills while the clip
    /// is under its size and the spare pool holds [M Player_WeaponFiring's reload branch]; the
    /// presses past the fill are no-ops). ADDITIVE API, no existing walk calls it: the 05 00
    /// Agent body reloads after its scripted sniper stands so the return-fire fights never start
    /// on a drained clip (the 2026-11-03 repro a05g.out: fight#3 opened at 0.9 u with clip 1 and
    /// reloaded mid-fight, standing in the guard's TooClose field).
    pub fn reload_full(&mut self) {
        for _ in 0..100 { self.tick_inner(Input::default(), false, false, true); }
    }

    /// One tick with the trigger HELD (walkreal-b2): the gadget burns come from the held fire's refire
    /// [M Player_WeaponInitBullet 0x1a4bf0 → Player_MuzzleFlash 0x1a4298 → Draw_LaserBeam 0x1a4560; the
    /// held-fire loop 0x1a5460:601-694]; `Lock_Update` 0x1ae3d8:194 burns the lock the beam touches.
    /// An empty clip with spare ammo reloads on this tick instead (the game's R; shoot_point's long
    /// windows outlive one clip — the walkreal corridor shot emptied on the captors before the box).
    pub fn tick_fire(&mut self, input: Input) {
        if self.no_grenade_throws && self.gun_throws() {
            // OPT-IN downgrade (the field's doc): the tap would THROW, and the frag's fuse
            // detonates beside Bond's own follow-up path. A plain tick instead — the trigger
            // stays cold; the walker's own re-arms cycle to a real gun.
            if !self.grenade_downgrade_logged {
                self.grenade_downgrade_logged = true;
                let (w, c, s) = { let sim = self.scene.sim.as_ref().unwrap(); (sim.gun.weapon, sim.gun.clip, sim.gun.spare) };
                eprintln!("[walk] no_grenade_throws: the tap with {w:#04x} (clip {c} spare {s}) in hand would THROW it — downgraded to an idle tick");
            }
            self.tick(input, false);
            return;
        }
        let (clip, spare) = { let sim = self.scene.sim.as_ref().unwrap(); (sim.gun.clip, sim.gun.spare) };
        // Guns only: the gadgets' meters recharge on their own, and a held beam stays held.
        let gun = self.scene.sim.as_ref().unwrap().gun.weapon < 0x48;
        let reload = gun && clip == 0 && spare > 0;
        // The reload key needs the trigger up, and a press under a draw is spent on the view-state
        // gate [M Player_WeaponFiring 0x1a5460]: the held fire waits for both.
        let drawing = self.scene.sim.as_ref().unwrap().gun.switch_state != 0;
        self.tick_inner(input, false, !reload && !drawing, reload);
    }

    /// The in-hand weapon's fired round is a grenade-family projectile: the port's own spawn gate
    /// for the Grenade object — the record's gravity bit AND a contact-explode/bounce/stick
    /// collision flag [M 0x12c5a0 + Bullet_CollisionHandler 0x12ce80's arms; the delta-repeater
    /// comment in scene.rs's throw path pins the same predicate and moves the 0x11 bolt OFF it].
    /// The chain into 16 owns exactly the frag 0x34 and the mine 0x37 of this family [M 0x1a7ef8].
    fn gun_throws(&self) -> bool {
        let sim = self.scene.sim.as_ref().unwrap();
        let w = sim.gun.weapon as usize;
        if !(2..=0x47).contains(&sim.gun.weapon) { return false; }
        let r = &sim.data().weapons.records[w];
        let f6c = u32::from_le_bytes(r[0x6c..0x70].try_into().unwrap());
        let f70 = u32::from_le_bytes(r[0x70..0x74].try_into().unwrap());
        f6c & 0x8 != 0 && f70 & (0x4 | 0x80 | 0x100) != 0
    }

    fn tick_inner(&mut self, input: Input, use_key: bool, fire: bool, reload: bool) {
        if self.pause_at.is_none() && !self.pause_rest.is_empty() { self.pause_at = Some(self.pause_rest.remove(0)); }
        if let Some((t, n)) = self.pause_at { if self.total_ticks >= t { self.pause_at = None; for _ in 0..n { self.tick_inner(Input::default(), false, false, false); } } }
        let input = if self.laser_dodge {
            let sim = self.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            let d3 = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            let close = sim.drones.list.iter().any(|d| d.team == 1 && d.enabled && !d.corpse && d.health > 0.0 && d3(d.pos, bp) < 10.0);
            let tgt = if close { None } else { sim.drones.space_lasers.iter().filter(|l| l.state == 1 && !l.deleted).map(|l| l.target).find(|t| d3(*t, bp) < 15.0) };
            if let Some(t) = tgt {
                let away = [bp[0] - t[0], bp[1] - t[1], bp[2] - t[2]];
                let n = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt().max(1e-3);
                let (fy, cy) = (sim.bond.yaw.sin(), sim.bond.yaw.cos());
                Input { forward: ((away[0] * fy + away[2] * cy) / n).clamp(-1.0, 1.0), strafe: ((away[0] * cy - away[2] * fy) / n).clamp(-1.0, 1.0), lift: (away[1] / n).clamp(-1.0, 1.0), ..input }
            } else { input }
        } else { input };
        let input = if self.grenade_flee {
            let sim = self.scene.sim.as_ref().unwrap();
            let bp = sim.bond.pos;
            let dz = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            let gren = sim.drones.grenades.iter()
                .filter(|g| sim.drones.list.get(g.owner).is_some_and(|o| o.team == 1))
                .filter(|g| dz(g.pos, bp) < g.radius && (g.pos[1] - bp[1]).abs() < 3.0)
                .min_by(|a, b| dz(a.pos, bp).total_cmp(&dz(b.pos, bp)))
                .map(|g| g.pos);
            if let Some(gp) = gren {
                let (ax, az) = (bp[0] - gp[0], bp[2] - gp[2]);
                let n = (ax * ax + az * az).sqrt().max(0.01);
                let (fy, cy) = (sim.bond.yaw.sin(), sim.bond.yaw.cos());
                let away = [ax / n, az / n];
                Input { forward: (away[0] * fy + away[1] * cy).clamp(-1.0, 1.0), strafe: (away[0] * cy - away[1] * fy).clamp(-1.0, 1.0), ..input }
            } else { input }
        } else { input };
        for k in 0..self.keep_alive.len() {
            let i = self.keep_alive[k];
            if let Some(dr) = self.scene.sim.as_mut().unwrap().drones.list.get_mut(i) {
                if !dr.corpse && dr.health > 0.0 { dr.health = dr.health.max(1000.0); }
            }
        }
        // `NF_WALK_WATCH_CUTSCENES` (the voice-cut sweep): every cut-scene plays out, its lines to their end.
        if self.skip_cutscenes && self.scene.sim.as_ref().unwrap().disabled && std::env::var_os("NF_WALK_WATCH_CUTSCENES").is_none() {
            self.scene.sim.as_mut().unwrap().drones.scripts.skip_request = true;
        }
        let y_before = self.scene.sim.as_ref().unwrap().bond.pos[1];
        let watch_before: Vec<bool> = {
            let sim = self.scene.sim.as_ref().unwrap();
            self.rise_watch.iter().map(|&c| sim.drones.channels.on(c as u32)).collect()
        };
        let feet_before = self.scene.sim.as_ref().unwrap().bond.pos;
        self.step_recorded(input, fire, reload, use_key);
        let sim = self.scene.sim.as_ref().unwrap();
        self.total_ticks += 1;
        for (k, &c) in self.rise_watch.iter().enumerate() {
            if watch_before[k] || !sim.drones.channels.on(c as u32) { continue; }
            // The writer ran inside this step: test the capsule at both ends of the tick's move (the
            // sim's own player toucher sits at pos − 0.6, drone.rs `Toucher::player`), and Bond's
            // collide segment for the raw plates (`Toucher::raw`).
            let (sa, sb) = sim.bond.capsule_seg();
            let (da, db) = (sa[1] - sim.bond.pos[1], sb[1] - sim.bond.pos[1]);
            let touching: Vec<usize> = sim.drones.triggers.iter()
                .filter(|t| t.out == c && !t.tris.is_empty())
                .filter(|t| [feet_before, sim.bond.pos].iter().any(|&f| t.touched_by(&nf_game::triggers::Toucher::player([f[0], f[1] - 0.6, f[2]]))
                    || t.touched_by(&nf_game::triggers::Toucher::raw([f[0], f[1] + da, f[2]], [f[0], f[1] + db, f[2]], 0.55))))
                .map(|t| t.placement).collect();
            self.rises.push((c, self.total_ticks, sim.bond.pos, touching));
        }
        if !self.drone_watch.is_empty() {
            for (k, &i) in self.drone_watch.iter().enumerate() {
                if let Some(dr) = sim.drones.list.get(i) {
                    let (ls, lp) = self.watch_last[k];
                    if dr.present && !dr.corpse && (dr.state != ls || walker_dx(dr.pos, lp) > 0.03) {
                        eprintln!("[watch +{}] d#{i} mode {} st {:#x} p ({:.2},{:.2},{:.2}) r {} hd {:?}",
                            self.total_ticks, dr.mode, dr.state, dr.pos[0], dr.pos[1], dr.pos[2],
                            dr.route.as_ref().map(|r| format!("p{} {}/{}", r.path, r.index, r.nodes.len())).unwrap_or("-".into()),
                            dr.hit_door);
                        self.watch_last[k] = (dr.state, dr.pos);
                    }
                }
            }
        }
        // The walked-path breadcrumb (guard-first-shot-walkreal-2): every 2 u of ground cover.
        // Fights and nav legs both flow through here, so the trail is the route Bond really
        // walked — the resupply corridor is cut from it.
        if self.trail.last().map_or(true, |t| dxz(*t, sim.bond.pos) > 2.0) {
            self.trail.push(sim.bond.pos);
            if self.trail.len() > 512 { self.trail.remove(0); }
        }
        if let Some(ft) = self.fine_trail.as_mut() {
            if ft.last().map_or(true, |t| dxz(*t, sim.bond.pos) > 0.5) { ft.push(sim.bond.pos); }
        }
        // fix-08-collision2's divergence trace (env-gated, additive): Bond's position every 60
        // ticks so two trees' walks can be diffed line by line.
        if std::env::var_os("NF_WALK_TRACE").is_some() && self.total_ticks % 60 == 0 {
            eprintln!("[trace] t{} bond=({:.2},{:.2},{:.2}) grounded={} substate={:#x} crouched={}",
                self.total_ticks, sim.bond.pos[0], sim.bond.pos[1], sim.bond.pos[2],
                sim.bond.grounded, sim.bond.substate, sim.bond.crouched);
        }
        // ai-sight-drawn-gate-4 (NF_ALARM_TRACE, additive — the NF_WALK_TRACE pattern): the
        // alarm-chain trace. Every live team-1 guard's state is diffed against `alarm_last`; a
        // transition prints (idx, from -> to, dist to Bond), a 50-tick digest prints the live
        // states compactly, and the mission fail_label's value rides the digest so the fail
        // reads as the presser's state walk (826c: the {0x89,0x8a,0x8b} family never fired).
        if std::env::var_os("NF_ALARM_TRACE").is_some() {
            if self.alarm_last.len() < sim.drones.list.len() {
                self.alarm_last.resize(sim.drones.list.len(), 0xff);
            }
            let bp = sim.bond.pos;
            for (i, d) in sim.drones.list.iter().enumerate() {
                if !d.present || d.team != 1 || d.corpse { continue; }
                let prev = self.alarm_last[i];
                self.alarm_last[i] = d.state;
                if prev != d.state {
                    eprintln!("[alarm] t{} g{} {prev:#x} -> {:#x} d {:.1} at ({:.1},{:.2},{:.1})",
                        self.total_ticks, i, d.state, dxz(d.pos, bp), d.pos[0], d.pos[1], d.pos[2]);
                }
            }
            if self.total_ticks % 50 == 0 {
                let states: Vec<String> = sim.drones.list.iter().enumerate()
                    .filter(|(_, d)| d.present && d.team == 1 && !d.corpse)
                    .map(|(i, d)| format!("g{i}:{:#x}@{:.0}", d.state, dxz(d.pos, bp)))
                    .collect();
                eprintln!("[alarm] t{} fail {:#x} live [{}]",
                    self.total_ticks, sim.drones.mission.fail_label, states.join(" "));
            }
        }
        if std::env::var_os("NF_HEALTH_TRACE").is_some() {
            if self.health_last.len() < sim.drones.list.len() {
                self.health_last.resize(sim.drones.list.len(), f32::MAX);
            }
            for (i, d) in sim.drones.list.iter().enumerate() {
                let prev = self.health_last[i];
                self.health_last[i] = d.health;
                if prev == d.health || prev == f32::MAX || !d.present { continue; }
                let live: Vec<String> = sim.drones.bullets.iter()
                    .filter(|b| b.state < 2)
                    .map(|b| format!("d{}:w{}", b.owner, b.weapon))
                    .collect();
                eprintln!("[hp] t{} d#{i} skin {:#x} team {} {prev:.1}->{:.1} st {:#x} mode {} alt {:#x} dtype {} at ({:.2},{:.2},{:.2}) last_dmg {:.1} hit {:?} by_player {} by_drone {:?} blast {:?} opp {:?} bullets [{}]",
                    self.total_ticks, d.skin, d.team, d.health, d.state, d.mode, d.alt_state, d.dtype,
                    d.pos[0], d.pos[1], d.pos[2], d.last_damage, d.hit, d.hit_by_player, d.hit_by_drone, d.blast, d.opp_drone, live.join(" "));
            }
        }
        if sim.bond.pos[1] < y_before - 0.4 && !sim.bond.grounded {
            // falling: record the drop
            let drop = self.max_y - sim.bond.pos[1];
            if drop > 4.0 && !self.report.falls.iter().any(|f| f.ends_with("(open)")) {
                self.report.falls.push(format!("fall from y {:.2} at tick {} (open)", self.max_y, self.total_ticks));
            }
        }
        if sim.bond.grounded {
            self.max_y = sim.bond.pos[1];
            // close any open fall entry
            for f in self.report.falls.iter_mut() { if f.ends_with("(open)") { f.push_str(" landed"); } }
        }
        self.after_step();
    }

    /// Step with no input until Bond is not `disabled` (cut-scene wait), capped.
    pub fn wait_enabled(&mut self, max_ticks: u32, what: &str) -> bool {
        for _ in 0..max_ticks {
            self.tick(Input::default(), false);
            if !self.scene.sim.as_ref().unwrap().disabled {
                let n = take_post_intro_wait();
                for _ in 0..n { self.tick(Input::default(), false); }
                return true;
            }
        }
        panic!("Bond still disabled after {max_ticks} ticks ({what})");
    }

    /// Stand still N ticks.
    pub fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks { self.tick(Input::default(), false); }
    }

    /// Walk to the nearest live pickups (ammo/guns on the floor — placed or guard drops) until the
    /// ammo pool grows. Returns whether any ammo arrived.
    pub fn resupply(&mut self, label: &str) -> bool {
        let ammo = |w: &Walker| {
            let sim = w.scene.sim.as_ref().unwrap();
            sim.gun.clip as i32 + sim.gun.spare as i32
        };
        let before = ammo(self);
        let mut tried: Vec<[f32; 3]> = Vec::new();
        for attempt in 0..4 {
            // The walked-path corridor (guard-first-shot-walkreal-2): a resupply target must lie
            // within 9 u of ground Bond actually covered. The disc punishes the off-path ammo
            // detour: the east wing's placed box (17.4, 6.2, −3.2) sits 37.8 u off the route and
            // the walk to it crosses the east-wing script trigger whose write pl#294 (main map,
            // OUT kind, at (15.4, 6.4, 0.2)) mirrors into ch 0x05 every tick [D placement;
            // M Trigger_Update 0x1b1a78 case 5: switch_channels[list[k]] = switch_channels[out]]
            // — and the ch-0x05 WAIT_SWITCH guards 10/16 then wake to ATTACK (0x56) [M the
            // DSTATE_WaitForSwitch channel arm], stalling the contact west of the plate. Both
            // observed on this branch (NF_CHWATCH=5: ch 0x05 = 1 at frame 10000, master never
            // writes it) and the detour walk itself wedged at 3000-tick caps both ways. A player
            // mid-escort does not backtrack a level for ammo; the corridor keeps the on-path
            // boxes (the west-hall pair at (−14.4, 6.5, 16.1) and (−13.2, 5.6, 10.4) — 5-6 u off
            // the route) and the guards' own drops, which land at the fight floor [L drops].
            // Harness policy only: every :317-class assert is untouched.
            let bond_y = self.scene.sim.as_ref().unwrap().bond.pos[1];
            let Some(target) = self.scene.sim.as_ref().unwrap().drones.pickups.iter()
                .filter(|p| !p.gone)
                // Ground-level pickups only: the upstairs placed boxes are a detour the walker
                // cannot always climb; the drops land at the guards' feet [L drop positions].
                // Live bond y (the stale self.pos sat floors away after a nav leg — the old
                // filter admitted boxes on the wrong floor).
                .filter(|p| (p.m[3][1] - bond_y).abs() < 1.5)
                // The walked-path corridor (see the block comment above).
                .filter(|p| self.trail.iter().any(|t| dxz(*t, [p.m[3][0], p.m[3][1], p.m[3][2]]) < 9.0))
                // hall-6's opt-in ban (see the field doc): the 07000001 d3 walk lists the
                // hall-interior boxes and the dead guards' drop spots; every other caller
                // leaves it empty and this filter is a no-op.
                .filter(|p| self.no_fetch.iter().all(|t| dxz(*t, [p.m[3][0], p.m[3][1], p.m[3][2]]) > 1.0))
                // hall-6's zone form (see the field doc): the hall's door plane is z 11.2 —
                // every interior box is behind it and the west lanes own the interior ground.
                .filter(|p| self.no_fetch_z_above.map_or(true, |z| p.m[3][2] <= z))
                .map(|p| [p.m[3][0], p.m[3][1], p.m[3][2]])
                // A box the walker just wedged on is not the box a player keeps trying: exclude
                // the already-tried spots so the next attempt takes the next-nearest.
                .filter(|p| !tried.iter().any(|t| dxz(*t, *p) < 0.5))
                .min_by(|a, b| dxz(*a, self.pos).total_cmp(&dxz(*b, self.pos)))
            else { eprintln!("[walk] {label}: no pickup within the walked-path corridor ({} trail points) — not taking the off-path detour", self.trail.len()); break };
            tried.push(target);
            let d = dxz(target, self.pos);
            if d > 45.0 { break; }
            eprintln!("[walk] {label}: resupply attempt {attempt} at ({:.1},{:.1},{:.1}) (d {:.1})", target[0], target[1], target[2], d);
            self.walk_nav_to(target, &format!("{label} resupply {attempt}"), 1.8);
            if ammo(self) > before { break; }
            // The nav's 1.8 arrive radius can stop short of a pickup sitting just behind a cycling
            // doorway (the 01 west-hall ammo box sat 1.33 away through a door that opened and shut
            // while the nav believed it had arrived). Close the last stretch directly — walk_to's
            // stuck handler opens the doors on the way; lenient so a wedged doorway gives up.
            if dxz(target, self.pos) > 0.9 {
                self.lenient = true;
                self.walk_to(Wp { at: target, act: Act::None, arrive: 0.7 }, &format!("{label} resupply {attempt} close"));
                self.lenient = false;
            }
            if ammo(self) > before { break; }
        }
        let got = ammo(self) > before;
        eprintln!("[walk] {label}: resupply done ({got}) clip {} spare {}", self.scene.sim.as_ref().unwrap().gun.clip, self.scene.sim.as_ref().unwrap().gun.spare);
        if !got {
            // The pickups may be DROPPED GUNS (another weapon's ammo): cycle weapons until one is
            // armed [M Player_GetBestWeapon's first-owned-with-ammo scan, through the real switch].
            if self.switch_to_armed(label) { return true; }
        }
        got
    }

    /// Cycle the weapon wheel until the gun in hand is a FIREARM with ammo (or give up after 12
    /// switches). The FISTS count as armed in the port's inventory (`Inventory::level_start`
    /// gives clip[1] = 1 [M pickup.rs]) — accepting `clip + spare > 0` on the fists made the
    /// walker punch: the fists' hit test is a 1.8-unit-range "bullet" (`Player_WeaponInitBullet`
    /// through the fists' record [L weapon_data: range 1.8]) that can never reach a guard 6
    /// units away, which is the guardroom-guard "invulnerability" the 07000006 walkreal fought
    /// (probe_guard438 evidence, level-06-guardroom-guard).
    pub fn switch_to_armed(&mut self, label: &str) -> bool {
        // quiet_rearm (opt-in, the 07000002 00 Agent walk, the hearing fold): the discipline's
        // shared arm — the silenced P99 (0x02) ends the cycle when the wheel carries it with
        // rounds (the game's own weapon cycle; the same law the 02 file's QUIET_DISCIPLINE
        // helpers apply to their own re-arms). The plain cycle's loudest pick would put a
        // guard's dropped 0x1c in hand and its shots re-run the west-end rifles' measured
        // alert chain (los-mask-repins-02-2). GATED ON THE P99'S OWN ROUNDS (the v11 lesson:
        // an unconditional sweep cycled AWAY from the armed 0x1c hunting a dry P99, wedged on
        // the 0x47 gadget slot — the gadget's draw eats the presses — and left the wheel dry:
        // the fight was skipped and Bond died standing at tick 12424): the inventory is read
        // first and NO press happens unless the P99 is owned with rounds somewhere (the clip
        // slot or the carried ammo); then the sweep stops on it, with a same-weapon break so
        // a wedged draw cannot eat the bound. Otherwise the plain cycle below runs untouched
        // (any armed gun still beats the cuffs; the flag is false everywhere else).
        if self.dmg.quiet_rearm {
            let p99_ready = {
                let sim = self.scene.sim.as_ref().unwrap();
                let inv = &sim.drones.inventory;
                let in_hand = sim.gun.weapon == 0x02 && sim.gun.clip + sim.gun.spare > 0;
                let owned = inv.owned.get(0x02).copied().unwrap_or(false) && {
                    let slot = nf_game::pickup::Inventory::clip_slot(&sim.weapons, 0x02);
                    inv.clip.get(slot).copied().unwrap_or(0) > 0
                        || inv.carried.get(sim.weapons.ammo_type(0x02)).copied().unwrap_or(0) > 0
                };
                in_hand || owned
            };
            if p99_ready {
                let mut last = 0u8;
                for k in 0..12 {
                    let (w, c, s) = {
                        let sim = self.scene.sim.as_ref().unwrap();
                        (sim.gun.weapon, sim.gun.clip, sim.gun.spare)
                    };
                    if w == 0x02 && c + s > 0 { return true; }
                    eprintln!("[walk] {label}: cycling to the silenced P99 ({k}) (weapon {w:#x} clip {c} spare {s})");
                    self.tick(Input { weapon_cycle: 1, ..Default::default() }, false);
                    for _ in 0..60 { self.tick(Input::default(), false); } // the holster/draw cycle
                    let now = { let sim = self.scene.sim.as_ref().unwrap(); sim.gun.weapon };
                    if now == last { eprintln!("[walk] {label}: the wheel cycle wedged on {now:#x} — the plain armed cycle"); break; }
                    last = now;
                }
                {
                    let sim = self.scene.sim.as_ref().unwrap();
                    let (w, c, s) = (sim.gun.weapon, sim.gun.clip, sim.gun.spare);
                    if w == 0x02 && c + s > 0 { return true; }
                    eprintln!("[walk] {label}: the silenced P99 never came up ({w:#x} clip {c} spare {s}) — the plain armed cycle");
                }
            }
        }
        for k in 0..12 {
            let (w, c, s) = {
                let sim = self.scene.sim.as_ref().unwrap();
                (sim.gun.weapon, sim.gun.clip, sim.gun.spare)
            };
            // no_grenade_throws (opt-in): a grenade hand is not a fightable gun — the tap would
            // THROW (tick_fire's downgrade) — so the cycle passes it like an empty weapon.
            let armed = w >= 2 && w <= 0x47 && c + s > 0
                && !(self.no_grenade_throws && self.gun_throws());
            if armed { return true; }
            eprintln!("[walk] {label}: cycling weapons ({k}) (weapon {w:#x} clip {c} spare {s})");
            self.tick(Input { weapon_cycle: 1, ..Default::default() }, false);
            for _ in 0..60 { self.tick(Input::default(), false); } // the holster/draw cycle
        }
        let (w, c, s) = {
            let sim = self.scene.sim.as_ref().unwrap();
            (sim.gun.weapon, sim.gun.clip, sim.gun.spare)
        };
        w >= 2 && w <= 0x47 && c + s > 0 && !(self.no_grenade_throws && self.gun_throws())
    }

    /// Puts weapon `id` in hand and drawn: the direct select (a number key, `Input::switch_to`)
    /// first, then the weapon wheel (the game's own cycle press, then the holster/draw), bounded
    /// at 16 presses. False when neither reaches it.
    #[allow(dead_code)]
    pub fn switch_to_weapon(&mut self, id: u8, label: &str) -> bool {
        {
            let g = &self.scene.sim.as_ref().unwrap().gun;
            if g.weapon == id && g.switch_state == 0 { return true; }
        }
        self.tick(Input { switch_to: Some(id), ..Default::default() }, false);
        for _ in 0..120 {
            let g = &self.scene.sim.as_ref().unwrap().gun;
            if g.weapon == id && g.switch_state == 0 { return true; }
            self.tick(Input::default(), false);
        }
        for _ in 0..16 {
            {
                let g = &self.scene.sim.as_ref().unwrap().gun;
                if g.weapon == id && g.switch_state == 0 { return true; }
            }
            self.tick(Input { weapon_cycle: 1, ..Default::default() }, false);
            for _ in 0..60 {
                self.tick(Input::default(), false);
                let g = &self.scene.sim.as_ref().unwrap().gun;
                if g.weapon == id && g.switch_state == 0 { return true; }
            }
        }
        let w = self.scene.sim.as_ref().unwrap().gun.weapon;
        eprintln!("[walk] {label}: the wheel never reached {id:#04x} (in hand {w:#04x})");
        false
    }

    /// The fight throw (`fight_throws`, opt-in): turn the view onto `at`, raised by `loft` (a
    /// pitch offset in the walker's look units, the thrower's arc allowance), then one trigger
    /// tap with the grenade or mine in hand — the round leaves along the crosshair. The aim is
    /// bounded at `cap` ticks; then the throw animation plays out (90 ticks). True when a new
    /// thrown round joined the world.
    #[allow(dead_code)]
    pub fn throw_at(&mut self, at: [f32; 3], loft: f32, cap: u32, label: &str) -> bool {
        if !self.fight_throws { return false; }
        if !self.gun_throws() {
            let w = self.scene.sim.as_ref().unwrap().gun.weapon;
            eprintln!("[walk] {label}: {w:#04x} in hand does not throw");
            return false;
        }
        let n0 = self.scene.sim.as_ref().unwrap().drones.grenades.len();
        let mut thrown = false;
        for _ in 0..cap {
            let (err, perr) = {
                let sim = self.scene.sim.as_ref().unwrap();
                let bp = sim.bond.pos;
                let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                let err = wrap_pi((at[0] - bp[0]).atan2(at[2] - bp[2]) - sim.bond.yaw);
                let want = ((at[1] - eye[1]) / dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2 + loft;
                (err, want - sim.bond.pitch)
            };
            let input = Input { turn: err.clamp(-0.08, 0.08), look: perr.clamp(-0.08, 0.08), ..Default::default() };
            if err.abs() < 0.01 && perr.abs() < 0.01 {
                self.tick_inner(input, false, true, false);
                thrown = true;
                break;
            }
            self.tick(input, false);
        }
        if !thrown {
            eprintln!("[walk] {label}: the aim never settled in {cap} ticks");
            return false;
        }
        for _ in 0..90 { self.tick(Input::default(), false); }
        let sim = self.scene.sim.as_ref().unwrap();
        let n1 = sim.drones.grenades.len();
        eprintln!("[walk] {label}: threw {:#04x} at {at:?} (loft {loft}); rounds in the world {n0} -> {n1}{}",
            sim.gun.weapon, sim.drones.grenades.last().map(|g| format!(", the last at {:?}", g.pos)).unwrap_or_default());
        n1 > n0
    }

    /// The Remote Mine's detonator in hand (`fight_throws`, opt-in): the mine 0x37 first, then
    /// the fire-mode press, which swaps to its twin record, the detonator 0x38 (`Input::
    /// mode_switch`, weapon_data +0x05). False when the detonator never comes up.
    #[allow(dead_code)]
    pub fn arm_detonator(&mut self, label: &str) -> bool {
        if !self.fight_throws { return false; }
        if self.scene.sim.as_ref().unwrap().gun.weapon != 0x38 && !self.switch_to_weapon(0x37, label) { return false; }
        for _ in 0..3 {
            {
                let g = &self.scene.sim.as_ref().unwrap().gun;
                if g.weapon == 0x38 && g.switch_state == 0 { return true; }
            }
            self.tick(Input { mode_switch: true, ..Default::default() }, false);
            for _ in 0..90 {
                let g = &self.scene.sim.as_ref().unwrap().gun;
                if g.weapon == 0x38 && g.switch_state == 0 { return true; }
                self.tick(Input::default(), false);
            }
        }
        let w = self.scene.sim.as_ref().unwrap().gun.weapon;
        eprintln!("[walk] {label}: the detonator never came up (in hand {w:#04x})");
        false
    }

    /// The Remote Mine's detonator press (`fight_throws`, opt-in): one trigger tap with the
    /// detonator 0x38 in hand marks every placed mine to blow the next tick [M
    /// Player_WeaponInitBullet 0x1a4bf0's +0x68 & 0x20000 arm].
    #[allow(dead_code)]
    pub fn detonate(&mut self, label: &str) -> bool {
        if !self.fight_throws { return false; }
        let w = self.scene.sim.as_ref().unwrap().gun.weapon;
        if w != 0x38 {
            eprintln!("[walk] {label}: the detonator is not in hand ({w:#04x})");
            return false;
        }
        self.tick_inner(Input::default(), false, true, false);
        self.tick(Input::default(), false);
        // The press arms the switch back to the mine (BL+0x63 = the base [M 0x1a4cb8]), which
        // waits for the detonator's fire script to end; a player lets that hand-over play out
        // before reaching for another gun (bounded 200 ticks).
        for _ in 0..200 {
            let g = &self.scene.sim.as_ref().unwrap().gun;
            if g.weapon != 0x38 && g.switch_state == 0 { break; }
            self.tick(Input::default(), false);
        }
        eprintln!("[walk] {label}: detonated");
        true
    }

    /// The return-fire switch (damage_log.rs): this walker's `switch_to_armed` already cycles
    /// to a gun only (`2..=0x47`), so it is the same cycle.
    pub fn switch_to_gun(&mut self, label: &str) -> bool { self.switch_to_armed(label) }

    /// The exposed-part aim point: enumerate the drone's hit boxes (the same boxes the port's
    /// bullets test against, `hit_boxes` [L hit-box dump]; the game's per-part damage groups are
    /// `NDrone2_HitDamage` 0x145558 — head 5 ×100, the arms 53–56 ×1.0, legs ×0.75) and return the
    /// clearest one's centre: the eye→centre world segment must miss everything. A player pinned by
    /// a crouched guard in cover re-aims at whatever sticks out instead of shooting the wall. The
    /// preference is the clear box closest to the torso anchor (root + 0.3 — the old aim), so a
    /// clear torso wins and a head/arm pick only happens when the torso is buried.
    pub fn exposed_aim(&self, di: usize) -> Option<V3> {
        let sim = self.scene.sim.as_ref().unwrap();
        let d = &sim.drones.list[di];
        let bp = sim.bond.pos;
        let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
        let data = nf_game::drone::Data {
            tables: &sim.tables, props: &sim.props, scripts: &sim.scripts, weapons: &sim.weapons,
            world: &sim.world, level: sim.level, sequences: &sim.seqs, skins: &sim.skins,
            skeletons: &sim.skeletons, nav: &sim.nav, covers: &sim.covers, tuning: &sim.tuning,
            hitboxes: &sim.hitboxes, volumes: &sim.volumes, sfx: sim.sfx.as_ref(), models: &sim.models,
            surfaces: sim.surfaces.as_ref(), voices: sim.voices.as_deref(), difficulty: sim.drones.difficulty,
            ai_points: &sim.ai_points,
        };
        let torso = aim_anchor(sim, di);
        let mut best: Option<(f32, V3)> = None;
        for b in d.hit_boxes(&data) {
            let c = [b.m[3][0], b.m[3][1], b.m[3][2]];
            // The game's own answer to "can I shoot this part" — the BULLET's round, not a
            // line-to-centre boolean. The game's bullet hits the drone box iff the ray ENTERS
            // the box volume before the world's first solid contact: `Collide_Jointy` 0x1ec180
            // takes the first box hit (list order) and the flight walk applies it iff
            // `t_box < world_t` [M 0x1ea398:216-229] — the exact comparison the port's own
            // bullet pass runs (first_box_hit vs segment_bullet_scoped, drone.rs:14287-14289),
            // with the flight's world trace transparent to the pass-family tris (bullet_pass,
            // world.rs:1113-1131) that Check_AutoAim's 0xa-mask ray also sees through
            // [M 0x1a73f8:164-166 + 0x1edf54 + 0x1ebaa8:301-319]. A clear-line-to-CENTRE test is
            // strictly stricter than the game twice over — it demands the centre visible (the
            // bullet only needs box entry) and it counts pass-family tris as solid — which is
            // what wedged the 02 west-wing lip fight (drone 4, 1.4-2.7 u: every part's centre
            // ray clipped the stair lip) and the 01 escort's stairwell peer before it
            // [world.rs:1626-1628]. level-02-every-objective-4 2026-10-31.
            let ray = [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]];
            let Some(t_box) = nf_game::damage::ray_box(eye, ray, &b) else { continue };
            // GLASS_SIGHT (opt-in, damage_log.rs with_glass_sight, glass-pierce-2): the sight ray
            // takes the flight's own mat-0x10 drop — the game's gun rounds pass intact glass and
            // the walker's fights must answer the shooter behind it.
            let tw = if GLASS_SIGHT.with(|c| c.get()) {
                sim.world.segment_flight_scoped(sim.world.find_cel(eye), eye, c, true)
            } else {
                sim.world.segment_bullet_scoped(sim.world.find_cel(eye), eye, c)
            };
            if tw.is_some_and(|w| w < t_box) { continue; }
            // Close in only: the head box is ~0.2 u, and past ~6 u Bond's own spread covers more
            // than that (the 02 geisha-2 captor at 11.2 u took 23 head-aimed rounds unhurt).
            if self.prefer_head && b.part == 5 && dxz(c, eye) <= 6.0 { return Some(c); }
            let dev = dxz(c, torso);
            if best.map_or(true, |(bd, _)| dev < bd) { best = Some((dev, c)); }
        }
        best.map(|(_, c)| c)
    }

    /// Aim at a drone (its exposed part — see `exposed_aim`) with the view (turn + look through the
    /// input) and tap the trigger until it dies or the cap. The real fire path (the gun, the
    /// bullets, the hit boxes). The port's semi-autos fire once per trigger press [M the fire
    /// script gates Player_WeaponFiring], so the trigger pulses; an empty clip pulses the reload
    /// key (the game's R).
    ///
    /// Cover behaviour (a player's, not a seed dodge): while NO part's segment is clear the trigger
    /// stays DOWN — firing into the wall only burns the clip — and Bond flanks: alternate sidesteps
    /// every 90 ticks, plus a forward push while beyond 8 units; after 9 s of that failing (a
    /// corner pins the sidestep) he walks the NAV GRAPH to a flank point — perpendicular to the
    /// guard bearing, alternating the side and growing the offset 3→5→7 — and re-checks. The
    /// 900-tick no-damage fallback (4 repositions) stays for clear-aim-but-missing cases.
    /// Fire at a fixed world point (a Destroy prop: `Destroy_CollisionHandler` 0x12bd48 reads the
    /// bullet's damage against the tag's health; the port's bullet pass checks the segment against
    /// the prop's bounds [crates/nf-game/src/props.rs]). Aims the view each tick; taps the trigger
    /// when the view is on the point. Returns when `done` (polled by the caller's closure) or the cap.
    pub fn shoot_point(&mut self, at: V3, label: &str, done: impl Fn(&nf_view::scene::Sim) -> bool) -> bool {
        for t in 0..2400u32 {
            {
                let sim = self.scene.sim.as_ref().unwrap();
                if done(sim) { return true; }
                let bp = sim.bond.pos;
                let dx = at[0] - bp[0];
                let dz = at[2] - bp[2];
                let dy = at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop);
                let desired = dx.atan2(dz);
                let err = wrap_pi(desired - sim.bond.yaw);
                let want_pitch = (dy / dxz(bp, at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                let perr = want_pitch - sim.bond.pitch;
                let (err, perr) = zero_g_errs(sim, at).unwrap_or((err, perr));
                let on_target = err.abs() < 0.02 && perr.abs() < 0.028 && t % 16 == 0;
                let input = Input {
                    turn: err.clamp(-0.08, 0.08),
                    look: perr.clamp(-0.08, 0.08),
                    ..Default::default()
                };
                drop(sim);
                // Tap only when the view is ON the point (the same discipline `shoot` uses): the
                // aim wobbles ±0.05 rad while converging, which at the walkreal corridor shot's
                // 6.5 m is a 0.33 m miss band over the 0.41 m-tall computer — the blind hold
                // burned clips into the wall and never touched the box.
                if on_target { self.tick_fire(input); } else { self.tick(input, false); }
            }
        }
        eprintln!("[walk] {label}: shoot_point cap");
        false
    }

    pub fn shoot(&mut self, di: usize, label: &str) -> bool {
        self.shoot_bounded(di, label, 10800)
    }

    /// `shoot` with a caller's tick cap (ADDITIVE — `shoot` delegates at the old 10800; no
    /// existing caller changes): the 05 00 Agent gallery stands bound their flank budget so a
    /// narrow-geometry fight cannot walk Bond off the corridor (the a05n repro: the east stand
    /// burned 10800 ticks on an 8-hp guard and its flanks dropped Bond off the corridor mouth,
    /// wedging the spine leg).
    pub fn shoot_bounded(&mut self, di: usize, label: &str, cap: u32) -> bool {
        let mut hp0 = self.scene.sim.as_ref().unwrap().drones.list[di].health;
        let mut repositions = 0i32;
        let mut last_progress = 0u32;
        let mut last_tap = 0u32;
        let mut aim = self.exposed_aim(di);
        let mut blocked_streak = 0u32;
        let mut flanks = 0i32;
        // kill-trace (NF_KILL_TRACE, additive — the NF_HEALTH_TRACE pattern): the shoot loop's
        // own view of the target's death walk; tick_inner's traces don't run here (this loop
        // calls step_bond directly).
        let kill_trace = std::env::var_os("NF_KILL_TRACE").is_some();
        let kill_trace_pos = std::env::var_os("NF_KILL_TRACE_POS").is_some();
        let mut kt_health = f32::MAX;
        let mut kt_state = 0xffu8;
        for t in 0..cap {
            {
                let sim = self.scene.sim.as_ref().unwrap();
                if kill_trace {
                    let d = &sim.drones.list[di];
                    if d.health != kt_health || d.state != kt_state {
                        eprintln!("[killtrace] {label} +{t} d{di} hp {:.1}->{:.1} st {kt_state:#x}->{:#x} mode {:#x} corpse {} raise {:?} ch0e {} last_dmg {:.1} hit {:?}",
                            kt_health, d.health, d.state, d.mode, d.corpse, d.raise,
                            sim.drones.channels.on(0x0e), d.last_damage, d.hit.map(|h| h.part));
                        kt_health = d.health; kt_state = d.state;
                    }
                    if kill_trace_pos && t % 300 == 0 {
                        let bp = sim.bond.pos;
                        eprintln!("[killtrace] {label} +{t} d{di} bond {:?} d {:?} aim {:?} st {:#x} los {}", bp, d.pos, aim, d.state,
                            aim.map(|a| sim.world.segment([bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]], a)).is_none());
                    }
                }
                if sim.drones.list[di].corpse || sim.drones.list[di].health <= 0.0 { return true; }
                // Re-pick the exposed part periodically: the guard animates, a part clears or buries.
                if t % 30 == 0 { aim = self.exposed_aim(di); }
                let (bp, dp) = (sim.bond.pos, sim.drones.list[di].pos);
                let at = aim.unwrap_or_else(|| aim_anchor(sim, di));
                // The friendly-fire line gate (the 01 escort's shield): the game's bullets hit
                // ANY drone — Drone_CollisionHandler 0x140968:85-95 hands every +0xD0 contact to
                // NDrone2_DealWithObjHit with no team gate (Collide_PickObj 0x1eae80:26-30 drops
                // only the disabled +0xF0 & 0x20). The kill this gate prevents: the escort walked
                // into the corridor line and one of guard #5's volley pellets (weapon 0x1c: 8
                // pellets, spread 32 [L ee_start_05.bin weapon_data 0x2bf150 — max deviation
                // 32·0.0014 = 0.0448 rad]) hit the walking contact's head part 0.16 off the aim
                // line (the NF_HEALTH_TRACE kill, level-06-rook-door-3). A tap whose cone — the
                // aim line extended past the target WIDENED by the spread's reach 0.05·ds — would
                // cross the shield's cylinder is NOT taken; the blocked arm's strafe below (the
                // real player's step off the line) re-aims instead. Only shots THROUGH the
                // target's line count: the shield must stand beyond the target along the ray. The
                // y band (feet − 1.2 .. feet + 2.2) covers the cowering hide boxes, which hang
                // BELOW the feet origin (the kill's head part landed at feet − 0.58).
                let mut shield_block = false;
                if let Some(s) = self.shield {
                    if let Some(sd) = sim.drones.list.get(s) {
                        if !sd.corpse && sd.health > 0.0 && self.shield_boxes {
                            let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                            shield_block = shield_cone_hits(sim, s, eye, at);
                        } else if !sd.corpse && sd.health > 0.0 {
                            let eye = [bp[0], bp[1] + sim.bond.eye - sim.bond.crouch_drop, bp[2]];
                            let ds = dxz(sd.pos, eye);
                            let dtg = dxz(dp, eye).max(1e-3);
                            if ds > 1.0 { // any depth past the muzzle: the contact between Bond and the target is hit too (the game's bullets hit ANY drone [M 0x140968:85-95]) — the 01 walk killed him standing between Bond and guard 5 (the chwatch 0x60 at frame 21225)
                                let t = ds / dtg;
                                let ex = eye[0] + (at[0] - eye[0]) * t;
                                let ez = eye[2] + (at[2] - eye[2]) * t;
                                let ey = eye[1] + (at[1] - eye[1]) * t;
                                let miss2 = (ex - sd.pos[0]).powi(2) + (ez - sd.pos[2]).powi(2);
                                let reach = 0.9 + 0.05 * ds;
                                // audit-voice-triggers-2 (opt-in `shield_bloom`): the tap cone is the
                                // aim line PLUS the game's own spread — and the spread caps at 176
                                // units = 0.2464 rad [M bullet::player_spread's cap, pinned by
                                // nf-game's player_spread_blooms_and_the_aim_gate] — a moving volley's
                                // pellets land ~2 u off the aim line at 9.7 u (the 2026-11-05 kill:
                                // the guard-14 volley's cone crossed the contact 1.96 u off the line
                                // while the modelled reach was 1.39). Flag walks model the cap.
                                let reach = if self.shield_bloom { reach.max(0.2464 * ds) } else { reach };
                                if miss2 < reach * reach
                                    && (sd.pos[1] - 1.2) < ey && ey < (sd.pos[1] + 2.2) {
                                    shield_block = true;
                                }
                            }
                        }
                    }
                }
                let yaw_at = if self.aim_part_yaw { at } else { dp };
                let dx = yaw_at[0] - bp[0];
                let dz = yaw_at[2] - bp[2];
                let dy = at[1] - (bp[1] + sim.bond.eye - sim.bond.crouch_drop);
                let desired = dx.atan2(dz);
                let err = wrap_pi(desired - sim.bond.yaw);
                let want_pitch = (dy / dxz(bp, yaw_at).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
                let perr = want_pitch - sim.bond.pitch;
                let (err, perr) = zero_g_errs(sim, at).unwrap_or((err, perr));
                let clip_empty = sim.gun.clip == 0 && sim.gun.spare > 0;
                let reload = clip_empty && t % 20 == 0;
                let blocked = aim.is_none() || shield_block;
                if kill_trace_pos && t % 30 == 0 {
                    let dist_now = dxz(bp, dp);
                    eprintln!("[killtrace] {label} +{t} d{di} err {err:+.4} perr {perr:+.4} yaw {:.3} pitch {:.3} dist {dist_now:.1} clip {} spare {} zg {} blocked {blocked} w {:#x} rs {} rb {} fs {} pend {} tm {:.1}",
                        sim.bond.yaw, sim.bond.pitch, sim.gun.clip, sim.gun.spare, sim.bond.zero_g_active,
                        sim.gun.weapon, sim.gun.reload_state, sim.gun.refire_blocked, sim.gun.fire_state, sim.gun.pending, sim.gun.timer);
                }
                blocked_streak = if blocked { blocked_streak + 1 } else { 0 };
                // Tap only when the view is ON the part (the boxes are ~0.3 wide; the fixed-period
                // taps sprayed ammo at a drifting aim) and SOMETHING is exposed.
                let on_target = err.abs() < 0.02 && perr.abs() < 0.028 && t.saturating_sub(last_tap) > self.tap_gap;
                let dist_now = dxz(bp, dp);
                let backing = self.keep_off.is_some_and(|r| (!blocked && dist_now < r)
                    || sim.drones.list.iter().any(|o| o.team == 1 && o.enabled && o.present && !o.corpse && o.health > 0.0 && dxz(o.pos, bp) < r));
                let trigger = !clip_empty && !blocked && on_target;
                if trigger { last_tap = t; }
                // The flank: while blocked, sidestep (alternating every 90 ticks) and push forward
                // in the first half of each window when the guard is far.
                let far = dxz(bp, dp) > 8.0;
                let window = (blocked_streak / 90) % 2 == 0;
                let input = Input {
                    turn: err.clamp(-0.08, 0.08),
                    look: perr.clamp(-0.08, 0.08),
                    forward: if backing { -1.0 } else if blocked && far && window { 1.0 } else { 0.0 },
                    strafe: if backing { 0.0 } else if blocked { if window { 1.0 } else { -1.0 } } else if repositions % 2 != 0 && t - last_progress < 60 { -1.0 } else if repositions % 2 != 0 { 0.0 } else if t - last_progress < 60 { 1.0 } else { 0.0 },
                    ..Default::default()
                };
                // replay-parity-walker-side-effects: the fight's step is a real walker-stepped
                // tick — through `tick_inner` like every other (the old direct `step_bond` here
                // skipped the walker's per-tick work, and a recorded walk fell through it).
                self.tick_inner(input, false, trigger, reload);
            }
            // Out of ammo: give up (the caller resupplies and retries).
            if self.scene.sim.as_ref().unwrap().gun.clip == 0
                && self.scene.sim.as_ref().unwrap().gun.spare == 0 && t > 60 {
                eprintln!("[walk] {label}: out of ammo at +{t}");
                return false;
            }
            // Progress check: no damage in 900 ticks → sidestep (alternating sides), max 4.
            let hp = self.scene.sim.as_ref().unwrap().drones.list[di].health;
            if hp < hp0 { hp0 = hp; last_progress = t; }
            if t - last_progress == 900 && repositions < 4 {
                repositions += 1;
                last_progress = t;
                eprintln!("[walk] {label}: no damage for 900 ticks — repositioning ({repositions})");
            }
            // 9 s fully blocked: the local sidestep is pinned (a corner, a column) — walk the nav
            // graph to a flank point: perpendicular to the guard bearing, alternating the side,
            // growing the offset 3→5→7. This is the player's walk-around-the-cover; it ends when a
            // part's segment clears (the loop above picks it up).
            if blocked_streak >= 540 && flanks < 6
                && self.flank_hold_x.is_some_and(|wx| self.scene.sim.as_ref().unwrap().drones.list[di].pos[0] < wx) {
                flanks += 1;
                blocked_streak = 0;
                last_progress = t;
                eprintln!("[walk] {label}: no exposed part for 540 ticks: holding (no flank into the pocket, hold {flanks})");
                if flanks >= 3 { return false; }
                continue;
            }
            // flank_hold_z (OPT-IN, real-health-00agent-01-hall-2): the z twin — an ACROSS
            // target is never flanked (the ladder's perpendicular point lands inside the hall;
            // see the field doc). The hold counts like the pocket hold.
            if blocked_streak >= 540 && flanks < 6
                && self.flank_hold_z.is_some_and(|wz| self.scene.sim.as_ref().unwrap().drones.list[di].pos[2] > wz) {
                flanks += 1;
                blocked_streak = 0;
                last_progress = t;
                eprintln!("[walk] {label}: no exposed part for 540 ticks: holding (no flank across the aperture, hold {flanks})");
                if flanks >= 3 { return false; }
                continue;
            }
            if blocked_streak >= 540 && flanks < 6 {
                flanks += 1;
                let side = if flanks % 2 == 1 { 1.0 } else { -1.0 };
                let dist = 2.0 + flanks as f32 * 1.5;
                let sim = self.scene.sim.as_ref().unwrap();
                let (bp, dp) = (sim.bond.pos, sim.drones.list[di].pos);
                let (vx, vz) = (dp[0] - bp[0], dp[2] - bp[2]);
                let len = (vx * vx + vz * vz).sqrt().max(0.001);
                let (px, pz) = (-vz / len, vx / len);
                // A guard Bond cannot see ANY part of at body range (the 02 west-wing lip: drone
                // 4 stood on the lower floor 1.4 u off the lane's edge — every part's eye segment
                // clipped the lip, run3 2026-10-31 — Bond took his fire standing in the open and
                // died at +1088): the player's own move is to STEP BACK first — distance opens
                // the vertical angle over the lip — before any arc around him.
                // OPT-IN with the body-block response: master's walker FLANKS here, and the
                // step-back reroutes every flag-off fight — on the npc-doors escort route the
                // stepped-back fights diverged into resupply wedges and a walk off the map
                // (fix_npc_doors_live red on this branch only, level-02-every-objective-5
                // 2026-10-31). Master's fights keep the flank; the 02 walk keeps the step-back.
                let close_buried = self.body_block_response && aim.is_none() && len < 3.0;
                let fp = if close_buried {
                    [bp[0] - vx / len * dist, bp[1], bp[2] - vz / len * dist]
                } else {
                    [dp[0] + px * side * dist, dp[1], dp[2] + pz * side * dist]
                };
                drop(sim);
                if close_buried {
                    eprintln!("[walk] {label}: no exposed part for {blocked_streak} ticks at {len:.1} u — stepping back to ({:.1},{:.1},{:.1})", fp[0], fp[1], fp[2]);
                } else {
                    eprintln!("[walk] {label}: no exposed part for {blocked_streak} ticks — flanking to ({:.1},{:.1},{:.1}) (side {side}, offset {dist:.1})", fp[0], fp[1], fp[2]);
                }
                self.lenient = true;
                self.walk_nav_to(fp, &format!("{label} flank {flanks}"), 2.0);
                self.lenient = false;
                blocked_streak = 0;
                aim = self.exposed_aim(di);
                last_progress = t; // the flank is the progress for now
            }
            if t % 1200 == 0 {
                let sim = self.scene.sim.as_ref().unwrap();
                eprintln!("[walk] {label}: shooting drone {di} at +{t} (health {:.0}, dist {:.1}, clip {} spare {}, exposed {})",
                    sim.drones.list[di].health, dxz(sim.bond.pos, sim.drones.list[di].pos), sim.gun.clip, sim.gun.spare, aim.is_some());
            }
        }
        let sim = self.scene.sim.as_ref().unwrap();
        eprintln!("[walk] {label}: drone {di} still alive after 10800 ticks (health {:.0})", sim.drones.list[di].health);
        false
    }

    /// Follow a moving drone (the escort): steer toward its current position until it settles near
    /// `goal` (the route's end), or truly stops (under 0.15 u/s for 15 s) short of it, or the level
    /// exits. The escort's walk crawls (~0.9 u/s [L probe 14]) — the stall test must be slower.
    pub fn follow(&mut self, di: usize, label: &str, max_ticks: u32, goal: V3) -> V3 {
        let start_ticks = self.total_ticks;
        let mut last = self.scene.sim.as_ref().unwrap().drones.list[di].pos;
        let mut still = 0u32;
        loop {
            if self.total_ticks - start_ticks >= max_ticks {
                // The escort wedged (oscillating against geometry, never 10 s still): return to the
                // caller instead of panicking — the round loop recovers (clears guards, steps out
                // of the way band, walks past him so the lead re-paths). The head-look merge's
                // corrected head box (the game's own AnimGetCollData → psiBuildMatrixPalette →
                // HeadTrack coupling) moves the fight timeline, so the escort can park in spots
                // the band-steer never unsticks — a cap is a caller-recoverable stall, not a
                // harness failure.
                eprintln!("[walk] {label}: follow cap at ({:.1},{:.1},{:.1}) after +{} ticks — returning to the caller",
                    last[0], last[1], last[2], self.total_ticks - start_ticks);
                return last;
            }
            if self.stop_on_exit && self.scene.sim.as_ref().unwrap().drones.level_exit.is_some() {
                return last;
            }
            if self.scene.sim.as_ref().unwrap().disabled { self.tick(Input::default(), false); continue; }
            let target = self.scene.sim.as_ref().unwrap().drones.list[di].pos;
            let moved = dxz(target, last);
            last = target;
            still = if moved < 0.0025 { still + 1 } else { 0 };
            let d = dxz(self.scene.sim.as_ref().unwrap().bond.pos, target);
            if dxz(target, goal) < 5.0 {
                eprintln!("[walk] {label}: the drone reached the goal at ({:.1},{:.1},{:.1}) after +{} ticks", target[0], target[1], target[2], self.total_ticks - start_ticks);
                return target;
            }
            if still > 900 {
                eprintln!("[walk] {label}: the drone stopped short of the goal at ({:.1},{:.1},{:.1}) after +{} ticks (10 s still)", target[0], target[1], target[2], self.total_ticks - start_ticks);
                return target;
            }
            // Real damage: answer a guard shooting Bond before following on (the 01 escort stood
            // still under a pistol guard's 1.7-u fire after the hall AND, 39 → 0 health; the
            // follow loop never looked at him). A no-op while the top-up is on.
            if self.return_fire(label) { continue; }
            // Steer toward the drone, keeping OUT of the lead's "Bond in the way" band: the escort
            // parks in PlayerInWay while Bond is within 3.0 [M 0x15ea28 case 3], and waits when Bond
            // is beyond 12 [M 0x15e698 case 3]. The escort band is 4.5..10.
            let sim = self.scene.sim.as_ref().unwrap();
            let desired = (target[0] - sim.bond.pos[0]).atan2(target[2] - sim.bond.pos[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            let input = Input {
                turn: err.clamp(-0.07, 0.07),
                forward: if d > 5.0 { 1.0 } else if d > 4.0 { 0.45 } else { 0.0 },
                ..Default::default()
            };
            self.tick(input, false);
        }
    }

    /// `walk_to` that reports a wedge instead of panicking (resupply / guard approach skip the
    /// unreachable target and the caller carries on).
    pub fn try_walk_to(&mut self, wp: Wp, label: &str) -> bool {
        self.lenient = true;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.walk_to(wp, label)));
        self.lenient = false;
        r.is_ok()
    }

    /// Walk to a target THROUGH the nav graph (the guard approaches and resupply runs cross rooms;
    /// the direct steer wedges on walls between them). `final_arrive`: the last leg's radius.
    pub fn walk_nav_to(&mut self, target: V3, label: &str, final_arrive: f32) {
        self.lenient = true;
        let pts = {
            let sim = self.scene.sim.as_ref().unwrap();
            leg(sim, self.pos, target)
        };
        for (k, p) in pts.iter().enumerate().skip(1) {
            // A wedged nav node is SKIPPED (the next node re-aims); the route continues.
            let r = self.walk_to(Wp::new(p[0], p[1], p[2]).r(1.3), &format!("{label} nav {k}"));
            if r == u32::MAX { self.bridge_and_retry(*p, 1.3, &format!("{label} nav {k}")); }
            if r == u32::MAX - 1 { self.lenient = false; return; } // the opt-in wound abort / tick cap: stop the WHOLE nav, not just this leg
        }
        let r = self.walk_to(Wp { at: target, act: Act::None, arrive: final_arrive }, label);
        if r == u32::MAX { self.bridge_and_retry(target, final_arrive, label); }
        self.lenient = false;
    }

    /// `bridge_wedged_nav`: after a wedged lenient leg, route Bond to `to` over the nav nodes
    /// joined by clear lines (a visibility graph: Dijkstra, edges ≤ 8 units whose segment the
    /// collision world leaves clear, dynamic parts included) and retry `to` once. The lines run
    /// at Bond's root height (the nav nodes sit ~0.5 above the floor; Bond's root ~1.0).
    fn bridge_and_retry(&mut self, to: V3, arrive: f32, label: &str) {
        if !self.bridge_wedged_nav { return; }
        let route = {
            let sim = self.scene.sim.as_ref().unwrap();
            let from = sim.bond.pos;
            let up = |q: V3| [q[0], q[1] + 0.5, q[2]];
            let clear = |a: V3, b: V3| sim.world.segment(a, b).is_none();
            // Graph points: 0 = Bond, 1 = the target, then the nav nodes near the leg.
            let span = dxz(from, to) + 8.0;
            let mut pts: Vec<V3> = vec![from, up(to)];
            for path in &sim.nav.paths {
                for n in &path.nodes {
                    if dxz(n.pos, from) < span && dxz(n.pos, to) < span
                        && (n.pos[1] - from[1]).abs() < 3.0 { pts.push(up(n.pos)); }
                }
            }
            let n = pts.len();
            let mut dist = vec![f32::INFINITY; n];
            let mut prev = vec![usize::MAX; n];
            let mut done = vec![false; n];
            dist[0] = 0.0;
            loop {
                let Some(u) = (0..n).filter(|&k| !done[k] && dist[k].is_finite())
                    .min_by(|&a, &b| dist[a].total_cmp(&dist[b])) else { break };
                if u == 1 { break; }
                done[u] = true;
                for v in 0..n {
                    if done[v] || v == u { continue; }
                    let d = dxz(pts[u], pts[v]);
                    if d > 8.0 || dist[u] + d >= dist[v] { continue; }
                    if !clear(pts[u], pts[v]) { continue; }
                    dist[v] = dist[u] + d;
                    prev[v] = u;
                }
            }
            if dist[1].is_finite() {
                let mut chain = Vec::new();
                let mut k = prev[1];
                while k != 0 && k != usize::MAX { chain.push(pts[k]); k = prev[k]; }
                chain.reverse();
                Some(chain)
            } else { None }
        };
        let Some(route) = route else { eprintln!("[walk] {label}: no clear nav route out of the wedge"); return };
        eprintln!("[walk] {label}: wedged — re-routing over {} clear nav node(s) {:?}", route.len(), route);
        for (k, b) in route.iter().enumerate() {
            let _ = self.walk_to(Wp::new(b[0], b[1] - 0.5, b[2]).r(0.8), &format!("{label} bridge {k}"));
        }
        let _ = self.walk_to(Wp { at: to, act: Act::None, arrive }, &format!("{label} retry"));
    }

    /// Steer Bond to one waypoint; returns the ticks it took. Panics with a dump when genuinely
    /// wedged (3 stuck-mitigation cycles without progress).
    /// `answer_hostage_killers`' response: the live, enabled mode-4 drone holding a live hostage
    /// who has seen Bond (`ever_seen_3c`, the +0x228 & 8 bit the clock rides) is shot through
    /// the real fire path. True when a fight ran.
    pub fn answer_spotted_killer(&mut self, label: &str) -> bool {
        let ki = {
            let sim = self.scene.sim.as_ref().unwrap();
            sim.drones.list.iter().position(|d| d.mode == 4 && d.present && d.enabled && d.health > 0.0 && !d.corpse
                && d.ever_seen_3c
                && d.hostage_target.is_some_and(|h| sim.drones.list.get(h).is_some_and(|g| g.health > 0.0 && g.state == nf_game::drone::state::HOSTAGE)))
        };
        let Some(ki) = ki else { return false };
        if self.total_ticks < self.killer_cool_until { return false; }
        eprintln!("[walk] {label}: hostage killer {ki} has seen Bond — shooting him before his clock runs out");
        let was = self.fighting_blocker;
        self.fighting_blocker = true;
        // The killer saw Bond through whatever his sight passes — the windows' glass included
        // (the guards' sight mask [M 0x176f18 mask 0xa27]); the game's rounds pass intact glass
        // too, so the answer fight takes the glass sight for its duration.
        // Close in first when he is far (past 6 u Bond's own spread outgrows the head box, and the
        // flank waits are 540 ticks each — longer than his clock): a player runs at him. No blocker
        // fights on the way (a body-block fight ran 580 ticks of the clock on the 02 walk).
        let (kpos, kd) = { let sim = self.scene.sim.as_ref().unwrap(); let k = &sim.drones.list[ki]; (k.pos, dxz(k.pos, sim.bond.pos)) };
        let from = self.scene.sim.as_ref().unwrap().bond.pos;
        let trail_end = self.trail.last().copied();
        let closed_in = kd > self.killer_close_in_over;
        if closed_in && self.killer_back_fine { self.fine_trail = Some(vec![from]); }
        if closed_in {
            let bb = self.body_block_response;
            self.body_block_response = false;
            // Stop the run-in the tick a clean line to him opens: point-blank fire next to the
            // hostage puts her in the spread (the 02 run's 1.2-u fight killed geisha 1).
            // (within 5 u: the 03 lane run's 7.6-u stop through the servant room's doorway took no
            // damage for 1800 ticks)
            let sight = self.leg_abort_on_sight.replace(ki);
            let within = std::mem::replace(&mut self.leg_abort_sight_within, self.killer_stop_within);
            // No return fire on the run-in: the 03 real-damage lane run spent the killer's whole
            // clock in return-fire fights through the servant room's window.
            let held = self.dmg.cooldown.clone();
            let n = self.scene.sim.as_ref().unwrap().drones.list.len();
            for i in 0..n { self.dmg.cooldown.push((i, u32::MAX)); }
            self.walk_nav_to(kpos, &format!("{label} hostage killer {ki} close-in"), 4.0);
            self.dmg.cooldown = held;
            self.leg_abort_on_sight = sight;
            self.leg_abort_sight_within = within;
            self.body_block_response = bb;
        }
        let glass = GLASS_SIGHT.with(|c| c.replace(true));
        let killed = self.shoot(ki, &format!("{label} hostage killer {ki}"));
        GLASS_SIGHT.with(|c| c.set(glass));
        if !killed { self.resupply(label); self.killer_cool_until = self.total_ticks + 300; }
        // Back to the route where the response left it (the leg's next step is planned from there:
        // the 03 lane leg wedged on the servant room's wall when it resumed from inside the room).
        if closed_in {
            // Retrace the run-in (the breadcrumb since it began, reversed): the straight nav back
            // from the 03 servant room wedged on the window wall it had seen him through.
            let fine = self.fine_trail.take().unwrap_or_default();
            let back: Vec<V3> = if self.killer_back_fine && fine.len() > 1 {
                // The close-in's own path, from the sample nearest Bond now back to the start.
                let bp = self.scene.sim.as_ref().unwrap().bond.pos;
                let near = (1..fine.len()).min_by(|&a, &b| dxz(fine[a], bp).total_cmp(&dxz(fine[b], bp))).unwrap();
                eprintln!("[walk] {label}: walking back over {} close-in samples from {:?}", near, fine[near]);
                fine[1..=near].iter().rev().copied().collect()
            } else {
                let start = trail_end.and_then(|e| self.trail.iter().rposition(|t| *t == e)).map_or(0, |i| i + 1);
                self.trail[start..].iter().rev().copied().collect()
            };
            let bb = self.body_block_response;
            self.body_block_response = false;
            let was_lenient = self.lenient;
            self.lenient = true;
            for (k, p) in back.iter().enumerate() {
                self.walk_to(Wp::new(p[0], p[1], p[2]).r(1.0), &format!("{label} back from hostage killer {ki} {k}"));
            }
            self.walk_to(Wp::new(from[0], from[1], from[2]).r(1.0), &format!("{label} back from hostage killer {ki}"));
            self.lenient = was_lenient;
            self.body_block_response = bb;
        }
        self.fighting_blocker = was;
        true
    }

    pub fn walk_to(&mut self, wp: Wp, label: &str) -> u32 {
        // mut: the opt-in body-block response adds its own fight ticks to the budget — the
        // fight is the RESPONSE's cost, not the leg's wedge (a 10800-tick engagement must not
        // trip the 6000-tick give-up cap on the way out; the 16 chasers walk died exactly
        // there, walker.rs:853, level-02-every-objective-5 2026-10-31).
        let mut start_ticks = self.total_ticks;
        let start_health = self.scene.sim.as_ref().map(|s| s.drones.health.health).unwrap_or(100.0);
        let mut use_left = 0u32;
        let mut ladder = false;
        let mut riding = false;
        // The last door the stuck handler used: the second use of the SAME door without Bond
        // crossing means the door is not the blocker — the wedge is the geometry beside it
        // (the 01 stairwell head's threshold door sat on the lane, opened, auto-closed, and
        // re-hijacked the mitigation forever, so the sidestep/jump ladder never ran).
        let mut last_door: Option<usize> = None;
        loop {
            if self.total_ticks - start_ticks >= 40_000 && !self.lenient {
                let dump = fail_dump(&self.scene, wp.at, label);
                panic!("walk_to {label}: 40000-tick cap\n{dump}");
            }
            let give_up = if self.lenient { LENIENT_GIVE_UP_TICKS } else { 6_000 };
            if self.total_ticks - start_ticks >= give_up {
                // Lenient or not: a leg this long is a wedge. Report and bail.
                let dump = fail_dump(&self.scene, wp.at, label);
                if self.lenient { eprintln!("[walk] {label}: gave up at the {give_up}-tick cap\n{dump}"); return u32::MAX; }
                panic!("walk_to {label}: 6000-tick cap\n{dump}");
            }
            // The opt-in leg cap (see the field doc): return early, NOT as a wedge — the
            // caller's bridge_and_retry must not run on a deliberate stop.
            if let Some(cap) = self.nav_tick_cap {
                if self.total_ticks - start_ticks >= cap {
                    eprintln!("[walk] {label}: the opt-in nav_tick_cap {cap} hit — returning early (not a wedge)");
                    return u32::MAX - 1;
                }
            }
            let sim = self.scene.sim.as_ref().unwrap();
            if let Some(th) = self.leg_abort_on_wound {
                if sim.drones.health.health < start_health - th {
                    eprintln!("[walk] {label}: the opt-in wound abort hit (health {:.1}) — returning early (not a wedge)", sim.drones.health.health);
                    return u32::MAX - 1;
                }
            }
            if let Some(named) = &self.leg_abort_on_kill {
                if named.iter().any(|&gi| {
                    sim.drones.list.get(gi).is_some_and(|d| d.corpse || d.health <= 0.0)
                }) {
                    eprintln!("[walk] {label}: the opt-in kill abort hit — a named guard is down — returning early (not a wedge)");
                    return u32::MAX - 1;
                }
            }
            if let Some(di) = self.leg_abort_on_spotted {
                if sim.drones.list.get(di).is_some_and(|d| d.ever_seen_3c) {
                    eprintln!("[walk] {label}: the opt-in spotted abort hit — drone #{di} has seen Bond — returning early (not a wedge)");
                    return u32::MAX - 1;
                }
            }
            if let Some(di) = self.leg_abort_on_sight {
                if sim.drones.list.get(di).is_some_and(|d| dxz(d.pos, sim.bond.pos) <= self.leg_abort_sight_within) && DamageLog::visible(sim, di) {
                    eprintln!("[walk] {label}: the opt-in sight abort hit — guard #{di} is in sight — returning early (not a wedge)");
                    return u32::MAX - 1;
                }
            }
            if self.stop_on_exit && sim.drones.level_exit.is_some() {
                self.report.legs.push((label.to_string(), self.total_ticks - start_ticks, self.pos));
                if std::env::var_os("NF_RF_TRACE").is_some() {
                    eprintln!("[walk] {label}: level_exit reached at +{} ticks (exit {:?} cold {} restart {} mission state {} internal {} fail_label {:#x} menu_open {} health {:.1})",
                        self.total_ticks - start_ticks, sim.drones.level_exit, sim.drones.level_exit_cold,
                        sim.drones.level_exit_restart, sim.drones.mission.state, sim.drones.mission.internal,
                        sim.drones.mission.fail_label, sim.drones.mission.menu_open, sim.drones.health.health);
                } else {
                    eprintln!("[walk] {label}: level_exit reached at +{} ticks", self.total_ticks - start_ticks);
                }
                return self.total_ticks - start_ticks;
            }
            if self.scene.sim.as_ref().unwrap().disabled {
                self.tick(Input::default(), false);
                continue;
            }
            // Real damage: answer whoever is shooting Bond before walking on (the fight's
            // ticks are the response's cost, not the leg's).
            // Ahead of the return fire: a killer's clock outranks whoever is shooting Bond.
            if self.answer_hostage_killers && !riding && !ladder && !self.fighting_blocker && self.total_ticks % 10 == 0 {
                let t0 = self.total_ticks;
                // Ahead of the return fire: a killer's clock outranks whoever is shooting Bond.
            if self.answer_spotted_killer(label) { start_ticks += self.total_ticks - t0; self.stuck = 0; continue; }
            }
            if !riding && !ladder && self.total_ticks % 10 == 0 {
                let t0 = self.total_ticks;
                if self.return_fire(label) { start_ticks += self.total_ticks - t0; continue; }
            }
            let p = self.scene.sim.as_ref().unwrap().bond.pos;
            self.pos = p;
            let d = dxz(p, wp.at);

            // Riding: strafe toward B until the wire drops us.
            if riding {
                let on = self.scene.sim.as_ref().unwrap().bond.substate;
                if on != nf_game::player::SS_WIRE && on != nf_game::player::SS_ZIPLINE {
                    riding = false;
                    self.report.legs.push((format!("{label} (wire ride)"), self.total_ticks - start_ticks, self.pos));
                    eprintln!("[walk] {label}: wire ride ended at +{} ticks, pos {:?}", self.total_ticks - start_ticks, self.pos);
                    return self.total_ticks - start_ticks;
                }
                self.tick(Input { strafe: 1.0, ..Default::default() }, false);
                continue;
            }
            // Ladder climb: hold forward until the top.
            if ladder {
                let sim = self.scene.sim.as_ref().unwrap();
                let y = sim.bond.pos[1];
                if sim.bond.substate != nf_game::player::SS_CLIMB && y > wp.at[1] - 1.2 && sim.bond.grounded {
                    ladder = false;
                    self.report.legs.push((format!("{label} (climb)"), self.total_ticks - start_ticks, self.pos));
                    eprintln!("[walk] {label}: ladder climbed to y {y:.2} at +{} ticks", self.total_ticks - start_ticks);
                    return self.total_ticks - start_ticks;
                }
                // Facing the ladder is forced by the climb; just push up.
                self.tick(Input { forward: 1.0, ..Default::default() }, false);
                continue;
            }

            // Arrival?
            if d < wp.arrive {
                match wp.act {
                    Act::None => {
                        for _ in 0..6 { self.tick(Input::default(), false); }
                        self.report.legs.push((label.to_string(), self.total_ticks - start_ticks, self.pos));
                        eprintln!("[walk] {label}: arrived at +{} ticks pos ({:.2},{:.2},{:.2})",
                            self.total_ticks - start_ticks, self.pos[0], self.pos[1], self.pos[2]);
                        return self.total_ticks - start_ticks;
                    }
                    Act::Jump => {
                        for k in 0..30 {
                            self.tick(Input { jump: k == 0, ..Default::default() }, false);
                        }
                        self.report.legs.push((label.to_string(), self.total_ticks - start_ticks, self.pos));
                        return self.total_ticks - start_ticks;
                    }
                    Act::Wait(n) => {
                        self.wait(n);
                        self.report.legs.push((label.to_string(), self.total_ticks - start_ticks, self.pos));
                        eprintln!("[walk] {label}: waited {n} at pos ({:.2},{:.2},{:.2})", self.pos[0], self.pos[1], self.pos[2]);
                        return self.total_ticks - start_ticks;
                    }
                    Act::Use { use_ticks } => {
                        if use_left == 0 { use_left = use_ticks; }
                        // Face the target. The E press is EDGE-triggered in the game (Input_Action
                        // mask 4) and a TOGGLE on doors [M Door_Activate] — pulse one tick per 6.
                        let sim = self.scene.sim.as_ref().unwrap();
                        let desired = (wp.at[0] - sim.bond.pos[0]).atan2(wp.at[2] - sim.bond.pos[2]);
                        let err = wrap_pi(desired - sim.bond.yaw);
                        let near_door = sim.drones.doors.list.iter().position(|d| dxz(d.pos, wp.at) < 3.0);
                        let (door_closed, before) = match near_door {
                            Some(i) => { let d = &sim.drones.doors.list[i]; (d.state & 0xc == 0, Some((d.pos01, d.state))) }
                            None => (true, None),
                        };
                        let input = Input { turn: err.clamp(-0.08, 0.08), ..Default::default() };
                        // Pulse: E on the first tick of every 6 (an edge), only while the door is closed.
                        let press = door_closed && use_left % 6 == 0;
                        self.tick(input, press);
                        use_left -= 1;
                        let sim = self.scene.sim.as_ref().unwrap();
                        let reacted = match (near_door, before) {
                            (Some(i), Some(b)) => {
                                let d = &sim.drones.doors.list[i];
                                // Reacted = the state moved off closed (0x8 opening / 0x4 open).
                                d.state & 0xc != 0 && b.1 & 0xc == 0
                            }
                            _ => sim.drones.level_exit.is_some(),
                        };
                        if use_left == 0 || reacted {
                            self.report.legs.push((format!("{label} (use)"), self.total_ticks - start_ticks, self.pos));
                            eprintln!("[walk] {label}: use done (reacted {reacted}) at pos ({:.2},{:.2},{:.2})", self.pos[0], self.pos[1], self.pos[2]);
                            return self.total_ticks - start_ticks;
                        }
                        continue;
                    }
                    Act::Ladder { top_y } => {
                        // Walk INTO the ladder centre; the grab runs in the walk tick. The grab needs
                        // Bond facing the wall (the ladder yaw's back [M Player_CollLadder]).
                        let desired = (wp.at[0] - self.pos[0]).atan2(wp.at[2] - self.pos[2]);
                        let err = wrap_pi(desired - self.scene.sim.as_ref().unwrap().bond.yaw);
                        let input = Input {
                            turn: if err.abs() > 0.2 { err.clamp(-0.08, 0.08) } else { 0.0 },
                            forward: if err.abs() > 0.2 { 0.3 } else { 1.0 },
                            ..Default::default()
                        };
                        self.tick(input, false);
                        if self.scene.sim.as_ref().unwrap().bond.substate == nf_game::player::SS_CLIMB {
                            ladder = true;
                            eprintln!("[walk] {label}: ladder grabbed at +{} ticks", self.total_ticks - start_ticks);
                        }
                        if self.total_ticks - start_ticks > 1200 {
                            panic!("ladder grab failed at {label}\n{}", fail_dump(&self.scene, wp.at, label));
                        }
                        let _ = top_y;
                        continue;
                    }
                    Act::WireRide => {
                        if self.scene.sim.as_ref().unwrap().bond.substate == nf_game::player::SS_WIRE
                            || self.scene.sim.as_ref().unwrap().bond.substate == nf_game::player::SS_ZIPLINE {
                            riding = true;
                            eprintln!("[walk] {label}: wire grabbed at +{} ticks", self.total_ticks - start_ticks);
                            continue;
                        }
                        // Walk toward the wire point and PULSE E — the game grabs a wire only on the
                        // action key (Player_HandleJump 0x1916b0:126-147: the action edge scans for
                        // the nearest class-0x2C object; no walk-in auto-grab).
                        let desired = (wp.at[0] - self.pos[0]).atan2(wp.at[2] - self.pos[2]);
                        let err = wrap_pi(desired - self.scene.sim.as_ref().unwrap().bond.yaw);
                        let input = Input {
                            turn: err.clamp(-0.08, 0.08),
                            forward: 1.0,
                            ..Default::default()
                        };
                        let press = self.total_ticks % 6 == 0;
                        self.tick(input, press);
                        if self.total_ticks - start_ticks > 2400 {
                            panic!("wire grab failed at {label}\n{}", fail_dump(&self.scene, wp.at, label));
                        }
                        continue;
                    }
                    Act::CrouchOn | Act::CrouchOff => unreachable!(),
                }
            }

            // Steering: turn toward the target, walk forward. Stuck detection every 60 ticks.
            let sim = self.scene.sim.as_ref().unwrap();
            let desired = (wp.at[0] - p[0]).atan2(wp.at[2] - p[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            let mut input = Input {
                turn: err.clamp(-0.07, 0.07),
                forward: if d > 2.2 { 1.0 } else { 0.45 },
                crouch: self.leg_crouch,
                ..Default::default()
            };
            if err.abs() > 1.2 { input.forward = 0.0; }
            if self.sidestep != 0 {
                // Pure lateral (no forward): the diagonal walk grinds into the same wall corner.
                input.strafe = if self.sidestep > 0 { 1.0 } else { -1.0 };
                input.forward = 0.0;
                self.sidestep -= if self.sidestep_decays { self.sidestep.signum() } else { 1 };
            }
            self.tick(input, false);

            // Stuck bookkeeping.
            self.sample_tick += 1;
            if self.sample_tick >= 60 {
                let moved = dxz(self.pos, self.last_sample);
                self.sample_tick = 0;
                self.last_sample = self.pos;
                if moved < 0.3 {
                    self.stuck += 1;
                    // The real player's reaction: a closed door in reach → press E until it moves,
                    // then let the swing finish. Anything else: sidestep, jump, then report.
                    // The door decision in its own scope (the immutable sim borrow must end
                    // before use_door's &mut self, and before the ladder's re-borrows).
                    let door_i = {
                        let sim = self.scene.sim.as_ref().unwrap();
                        sim.drones.doors.list.iter().position(|d| {
                            dxz(d.pos, self.pos) < 2.8
                                && (d.pos[1] - self.pos[1]).abs() < 2.5  // the door's own floor (the 15 crossing's lower gantry doors sit 17.6 below the lane)
                                && !(d.ch_lock != 0 && !sim.drones.channels.on(d.ch_lock as u32))  // a LOCKED door: the E thuds, never opens (the 15 keypad doors)
                                && sim.world.segment(self.pos, d.pos).is_some()
                        })
                    };
                    let repeat = door_i.is_some() && last_door == door_i;
                    let mut used_door = false;
                    if let Some(di) = door_i {
                        if !repeat {
                            last_door = Some(di);
                            self.use_door(di, label);
                            self.stuck = 0;
                            used_door = true;
                        } else {
                            // The same door again: not the blocker — clear the memory and let the
                            // plain wedge ladder below run (back up, sidestep, jump).
                            last_door = None;
                        }
                    }
                    if !used_door {
                    // A hostile BODY-BLOCK: a guard standing on the lane itself. The 02
                    // south-hall-west nav-10 wedge was exactly this — g3 closed to 0.8 u and Bond
                    // (real health) took his fire for ~1400 ticks until the fail chain
                    // auto-restarted [NF_ALARM_TRACE run06 2026-10-29; repro 2026-10-31: level_exit
                    // at +1462 into nav 10]. The player's own response: shoot the blocker through
                    // the real fire path (aim/expose/flank), then walk on. Hostiles only (team 1 —
                    // the same filter the walkreal fights use), within a body's reach on Bond's
                    // own floor.
                    // OPT-IN (body_block_response): the shared default stays master's plain
                    // sidestep ladder — team 1 is every non-civilian dtype [M drone.rs:2147],
                    // so the ungated arm shot a cover guard at the 07 party (level_exit mid-walk,
                    // the guest walk's !scared assert) and burned the 16 chasers walk's give-up
                    // cap on an unkillable blocker. Only the 02 real-health walk sets the flag.
                    if self.body_block_response {
                    let blocker = (!self.fighting_blocker).then(|| {
                        let sim = self.scene.sim.as_ref().unwrap();
                        // An enabled one only: a guard still waiting for his channel cannot be
                        // hit (the pick skips a disabled object [M 0x1eae80:72-82]); 48 rounds
                        // went into the dormant 07000003 courtyard guard #15 that way.
                        sim.drones.list.iter().enumerate().position(|(i, d)| d.team == 1 && d.health > 0.0
                            && !d.corpse && d.present && d.enabled
                            && dxz(d.pos, self.pos) < 1.8
                            && (d.pos[1] - self.pos[1]).abs() < 2.5
                            // The hostage-TAKER is not a shootable blocker: the game's Hostage
                            // tick frees the geisha the instant her captor's health hits 0
                            // (0x15cb78:25-36 → HostageSaved 12 raises the rescue channel
                            // [M 0x1441c0]), so a body-block shot here saves her mid-walk and
                            // every later assert sees state 100 (HOSTAGE_GO_TO_GOAL) — master's
                            // green walk died exactly this way on its first walker-fire pass
                            // (2026-10-31: drone 5 shot at the ch-0x17 plate → geisha 1 at 100).
                            // A player sees the kneeling situation and steps around it; the
                            // walks' own clear_captors fires the rescue shot at its step.
                            && !sim.drones.list.iter().any(|g| g.state == nf_game::drone::state::HOSTAGE
                                && g.health > 0.0 && g.captor == Some(i)))
                    }).flatten();
                    if let Some(bi) = blocker {
                        eprintln!("[walk] {label}: hostile body-block (drone {bi}) — shooting the blocker");
                        let was_lenient = self.lenient;
                        self.fighting_blocker = true;
                        // A blocker on a DIFFERENT floor (the 02 west-wing lip: drone 4 stood on
                        // the lower floor 1.1 u below the lane — no part's eye segment cleared
                        // the lip from above, run3/run4 2026-10-31): the player's own move is to
                        // come DOWN to his floor and fight at eye level.
                        let (bpos, bdy) = {
                            let sim = self.scene.sim.as_ref().unwrap();
                            let d = &sim.drones.list[bi];
                            (d.pos, (d.pos[1] - sim.bond.pos[1]).abs())
                        };
                        if bdy > 0.7 {
                            self.walk_nav_to(bpos, &format!("{label} blocker {bi} floor"), 2.5);
                        }
                        let fight_started = self.total_ticks;
                        let killed = self.shoot(bi, label);
                        if !killed {
                            // Out of ammo: the fight's own loot (the drops land at the fight
                            // floor [L drops]) — the same response clear_pursuers uses.
                            self.resupply(label);
                        }
                        self.fighting_blocker = false;
                        self.lenient = was_lenient;
                        // The fight is the response's own budget: move the leg's start forward
                        // so the give-up cap judges the WALKING, not the engagement (the arm's
                        // shoot alone can run 10800 ticks — the 16 chasers walks panicked at the
                        // 6000-tick cap right after a legitimate response).
                        start_ticks += self.total_ticks - fight_started;
                        self.stuck = 0;
                        continue;
                    }
                    } // body_block_response
                    if self.stuck == 1 {
                        // No world wall on the hip line: a knee-high rail — hop first.
                        let rail = self.scene.sim.as_ref().unwrap().world.segment([self.pos[0], self.pos[1] - 0.7, self.pos[2]], [wp.at[0], wp.at[1] - 0.7, wp.at[2]]).is_some();
                        if rail {
                            let sim = self.scene.sim.as_mut().unwrap();
                            if sim.bond.grounded { self.tick(Input { jump: true, forward: 1.0, ..Default::default() }, false); }
                        } else {
                            self.sidestep = 60; // nudge right
                        }
                    } else if self.stuck == 2 {
                        self.sidestep = -60; // nudge left
                    } else if self.stuck == 3 {
                        // jump once — with forward: a knee-high ledge (the gatehouse floor) needs the
                        // hop INTO it, a jump in place only re-tests the wall
                        let sim = self.scene.sim.as_mut().unwrap();
                        let j = sim.bond.grounded;
                        if j { self.tick(Input { jump: true, forward: 1.0, ..Default::default() }, false); }
                    } else if self.stuck == 4 {
                        // back up, sidestep, and jump (crate-top pickups need the hop)
                        self.tick(Input { forward: -0.6, ..Default::default() }, false);
                        self.tick(Input { forward: -0.6, ..Default::default() }, false);
                        self.sidestep = 40;
                        let sim = self.scene.sim.as_mut().unwrap();
                        if sim.bond.grounded { self.tick(Input { jump: true, forward: 1.0, ..Default::default() }, false); }
                    } else if self.stuck == 5 {
                        self.tick(Input { forward: -0.6, ..Default::default() }, false);
                        self.tick(Input { forward: -0.6, ..Default::default() }, false);
                        self.sidestep = -40;
                        let sim = self.scene.sim.as_mut().unwrap();
                        if sim.bond.grounded { self.tick(Input { jump: true, forward: 1.0, ..Default::default() }, false); }
                    } else {
                        let dump = fail_dump(&self.scene, wp.at, label);
                        self.note_stuck(dump.clone());
                        if self.stuck_cycles >= 6 {
                            if self.lenient { eprintln!("[walk] {label}: wedged after 6 mitigation cycles\n{dump}"); return u32::MAX; }
                            panic!("walk_to {label}: wedged after 6 mitigation cycles (stuck events: {:?})\n{}",
                                self.report.stuck_events, dump);
                        }
                        self.stuck = 0;
                    }
                    }
                } else {
                    self.stuck = 0;
                }
            }
        }
    }

    /// Press E at a nearby door until it opens, then keep walking (no wait — the auto-close is 360
    /// ticks [M Door_Update]; the doorway is straight ahead). E is EDGE-triggerED in the game
    /// (Input_Action mask 4, docs/systems/input.md §+0x12c) and a TOGGLE on doors [M Door_Activate:
    /// open or opening closes] — pulse one tick per 6, never hold.
    pub fn use_door(&mut self, di: usize, label: &str) {
        let (dpos, state) = {
            let sim = self.scene.sim.as_ref().unwrap();
            (sim.drones.doors.list[di].pos, sim.drones.doors.list[di].state)
        };
        if state & 0xc != 0 {
            // Already open/opening — walk THROUGH the opening (the real player's move), not a bare
            // return. fix-door-react-path2: at the 01 stairwell door (-14.06, 5.35, 13.05) the nav
            // leg's straight line to the far node clips the jamb west of the open doorway, Bond
            // wedges on the wall face ~2.7 short, and the leg burns its 6000-tick cap while the
            // door sits open — the escort walk's 110p timeout. Steer at the door's centre until
            // inside the threshold (~0.9), capped; the caller's stuck ladder resumes from there.
            // The door cycling (auto-close → ReactToHit reversal) just re-runs this arm.
            for _ in 0..90u32 {
                let (dpos, st) = {
                    let sim = self.scene.sim.as_ref().unwrap();
                    (sim.drones.doors.list[di].pos, sim.drones.doors.list[di].state)
                };
                if st & 0xc == 0 { break; }   // closed again mid-walk: the E arm handles the next cycle
                let sim = self.scene.sim.as_ref().unwrap();
                let dd = dxz(sim.bond.pos, dpos);
                if dd < 0.9 { break; }
                let desired = (dpos[0] - sim.bond.pos[0]).atan2(dpos[2] - sim.bond.pos[2]);
                let err = wrap_pi(desired - sim.bond.yaw);
                let input = Input { turn: err.clamp(-0.08, 0.08), forward: 0.8, crouch: self.use_door_crouch, ..Default::default() };
                self.tick(input, false);
            }
            return;
        }
        eprintln!("[walk] {label}: opening door ({:.1},{:.1},{:.1}) state {:#x}", dpos[0], dpos[1], dpos[2], state);
        // A door found CLOSING right after this walker opened it swung into Bond and reversed:
        // re-pressing from inside the leaf's sweep swings it back through him and pins him
        // between the leaf and the jamb (the 03 west double doors at (10.0/11.8, −20.2) held
        // a walk 26 legs). Step back out of the sweep first, facing the door.
        if state == nf_game::door::CLOSING {
            for _ in 0..60u32 {
                let sim = self.scene.sim.as_ref().unwrap();
                if dxz(sim.bond.pos, dpos) > 1.6 { break; }
                let desired = (dpos[0] - sim.bond.pos[0]).atan2(dpos[2] - sim.bond.pos[2]);
                let err = wrap_pi(desired - sim.bond.yaw);
                let input = Input { turn: err.clamp(-0.08, 0.08), forward: -0.8, ..Default::default() };
                self.tick(input, false);
            }
        }
        for k in 0..150u32 {
            let sim = self.scene.sim.as_ref().unwrap();
            let lc = sim.drones.doors.list[di].live_sph().0;
            let desired = (lc[0] - sim.bond.pos[0]).atan2(lc[2] - sim.bond.pos[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            // The use point is head + look (radius 1 [M 0x1a5170]): the pick keeps the door when
            // that point is inside its live world sphere and within 1.0 in front of a leaf face
            // [M Collide_PickObj 0x1eae80; Collide_Intersect 0x1ebaa8 → Intersect_PointGeom
            // 0x1e92d8; nf_game::usepick] — aim the LOOK at the leaf's live sphere centre (the
            // placement pos is its hinge base — a door a floor below the approach needs the
            // pitched look, or the E misses).
            let centre = sim.drones.doors.list[di].live_sph().0;
            let to = [centre[0] - sim.bond.pos[0], centre[1] - (sim.bond.pos[1] + sim.bond.eye - sim.bond.crouch_drop), centre[2] - sim.bond.pos[2]];
            let want_pitch = (to[1] / to[0].hypot(to[2]).max(0.5)).atan() / std::f32::consts::FRAC_PI_2;
            let perr = want_pitch - sim.bond.pitch;
            let d = &sim.drones.doors.list[di];
            // Close in to 1.85 of the leaf's centre: the use point then sits ~0.85 in front of
            // the leaf (inside the refine's 1.0), and Bond stays out of a 1-unit leaf's swing.
            let far = dxz(sim.bond.pos, centre) > 1.85;
            let pressing = d.state & 0xc == 0 && k % 6 == 0; // one edge per 6 ticks
            let input = Input {
                turn: err.clamp(-0.08, 0.08),
                look: perr.clamp(-0.06, 0.06),
                forward: if far { 0.5 } else { 0.0 },
                crouch: self.use_door_crouch,
                ..Default::default()
            };
            self.tick(input, pressing);
            if std::env::var_os("NF_WALK_DOOR_DBG").is_some() {
                let sim = self.scene.sim.as_ref().unwrap();
                let st: Vec<(usize, u16, f32)> = sim.drones.doors.list.iter().enumerate().filter(|(_, d)| dxz(d.pos, dpos) < 3.0).map(|(j, d)| (j, d.state, d.pos01)).collect();
                eprintln!("[door-dbg] k {k} press {pressing} bond {:?} yaw {:.2} pitch {:.2} doors {:?}", sim.bond.pos, sim.bond.yaw, sim.bond.pitch, st);
            }
            if self.scene.sim.as_ref().unwrap().drones.doors.list[di].state & 0x8 != 0 { break; } // opening
            // A double door: the press the pick gave to the twin leaf counts — pressing on would
            // toggle the twin shut again.
            if pressing && self.scene.sim.as_ref().unwrap().drones.doors.list.iter().enumerate()
                .any(|(j, d)| j != di && dxz(d.pos, dpos) < 3.0 && d.state & 0x8 != 0) { break; }
        }
        // Let the swing finish before walking on (the press lands from ~1.8 out — the pick's
        // refine reach — so a leaf still swinging meets Bond in the doorway and reverses).
        for _ in 0..90u32 {
            let swinging = self.scene.sim.as_ref().unwrap().drones.doors.list.iter()
                .any(|d| dxz(d.pos, dpos) < 3.0 && d.state & 0x8 != 0);
            if !swinging { break; }
            self.tick(Input::default(), false);
        }
    }

    /// A whole route. Crouch toggles are actions on their waypoint.
    pub fn walk_route(&mut self, wps: &[(&str, Wp)]) {
        for (label, wp) in wps {
            self.walk_to(*wp, label);
        }
    }
}

/// Find a trigger by kind + out channel; its bbox centre.
pub fn trigger_centre(sim: &nf_view::scene::Sim, k: u8, out: u8) -> Option<V3> {
    sim.drones.triggers.iter().filter(|t| t.kind == k && t.out == out && !t.tris.is_empty())
        .map(|t| t.centre()).next()
}

/// The nearest door position to a point.
pub fn door_near(sim: &nf_view::scene::Sim, p: V3) -> Option<(V3, usize)> {
    let mut best: Option<(f32, V3, usize)> = None;
    for (i, d) in sim.drones.doors.list.iter().enumerate() {
        let dd = dxz(d.pos, p);
        if best.map_or(true, |(bd, _, _)| dd < bd) { best = Some((dd, d.pos, i)); }
    }
    best.map(|(_, pos, i)| (pos, i))
}

/// All pickups' positions (`m` row 3) with their switch channels.
pub fn pickups(sim: &nf_view::scene::Sim) -> Vec<(V3, u16, u16)> {
    sim.drones.pickups.iter().filter(|p| !p.gone && !p.hidden)
        .map(|p| ([p.m[3][0], p.m[3][1], p.m[3][2]], p.kind, p.switch_channel)).collect()
}

/// Ladders: centres + top/bottom.
pub fn ladders(sim: &nf_view::scene::Sim) -> Vec<(V3, f32, f32)> {
    sim.ladders.iter().map(|l| (l.centre, l.top(), l.bottom())).collect()
}

/// The kind filter helpers re-exported for the tests.
pub use nf_game::triggers::kind as trigger_kind;

/// The level's LOAD_LEVEL triggers with their gate/key/fallback params.
pub fn load_levels(sim: &nf_view::scene::Sim) -> Vec<(V3, u8, u8, u8, u32)> {
    sim.drones.triggers.iter().filter(|t| t.kind == kind::LOAD_LEVEL)
        .map(|t| (t.centre(), t.gate, t.key_gate, t.fallback, t.next_level)).collect()
}

/// The AI path graph's node route from `start` to `dest` (`AINetwork_CalcRoute` + A*): every path is
/// tried (the graph is per-path; a cross-path walk needs the caller's own anchors). Returns the node
/// positions between start and dest (exclusive of both), or None when no path connects them.
pub fn nav_route(sim: &nf_view::scene::Sim, start: V3, dest: V3) -> Option<Vec<V3>> {
    let mut order: Vec<usize> = (0..sim.nav.paths.len()).collect();
    // Prefer the path whose nearest node to dest sits at dest's height.
    order.sort_by_key(|&pi| {
        let best = sim.nav.paths[pi].nodes.iter()
            .map(|n| (if (n.pos[1] - dest[1]).abs() < 4.0 { 0u8 } else { 1 }, dxz(n.pos, dest)))
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .unwrap_or((2, f32::INFINITY));
        (best.0, std::cmp::Reverse(best.1.is_finite()))
    });
    for pi in order {
        if sim.nav.paths[pi].nodes.is_empty() { continue; }
        let goal = sim.nav.target_nodes(&sim.world, pi, dest, 0.0);
        let used = vec![0u16; sim.nav.paths[pi].links.len()];
        if let Ok((_, route)) = nf_game::nav::Route::to_position(&sim.nav, &sim.world, Some(pi), start, dest, &goal, &used, &|_, _| false) {
            let pts: Vec<V3> = route.nodes.iter().map(|&n| sim.nav.paths[pi].nodes[n as usize].pos).collect();
            if pts.len() > 2 { return Some(pts[1..pts.len() - 1].to_vec()); }
        }
    }
    None
}

/// A route leg: two anchors, filled with nav nodes between them (per-path A* first, then the
/// cross-path roadmap).
pub fn leg(sim: &nf_view::scene::Sim, from: V3, to: V3) -> Vec<V3> {
    let mut pts = vec![from];
    pts.extend(nav_route(sim, from, to).or_else(|| nav_route_global(sim, from, to)).unwrap_or_default());
    pts.push(to);
    pts
}

/// Cross-path roadmap: Dijkstra over EVERY path's nodes (within-path links + cross-path hops where
/// two nodes stand within 3 units). The game's per-path A* cannot span rooms the AI paths split
/// across; the walk harness can. Returns node positions from `start` to `dest` (exclusive ends).
pub fn nav_route_global(sim: &nf_view::scene::Sim, start: V3, dest: V3) -> Option<Vec<V3>> {
    use std::collections::BinaryHeap;
    #[derive(PartialEq)]
    struct Q { cost: f32, node: usize }
    impl Eq for Q {}
    impl Ord for Q { fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.cost.total_cmp(&self.cost) } }
    impl PartialOrd for Q { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }

    let mut nodes: Vec<V3> = Vec::new();
    let mut owner: Vec<usize> = Vec::new(); // path index per node
    for (pi, p) in sim.nav.paths.iter().enumerate() {
        if p.kind & 0xd != 0 { continue; } // boundary/mission-only kinds are not walk roads
        for n in &p.nodes { nodes.push(n.pos); owner.push(pi); }
    }
    if nodes.is_empty() { return None; }
    let n = nodes.len();
    // Adjacency: within-path links, then cross-path proximity hops.
    let mut adj: Vec<Vec<(usize, f32)>> = vec![Vec::new(); n];
    for (pi, p) in sim.nav.paths.iter().enumerate() {
        if p.kind & 0xd != 0 { continue; }
        for l in &p.links {
            let (a, b) = (l.a as usize, l.b as usize);
            // Global node index: the path's nodes were pushed in order; find the offset.
            let off: usize = sim.nav.paths.iter().take(pi).map(|q| if q.kind & 0xd != 0 { 0 } else { q.nodes.len() }).sum();
            let (ga, gb) = (off + a, off + b);
            adj[ga].push((gb, l.len));
            adj[gb].push((ga, l.len));
        }
    }
    for a in 0..n {
        for b in (a + 1)..n {
            if owner[a] == owner[b] { continue; }
            let d = ((nodes[a][0] - nodes[b][0]).powi(2) + (nodes[a][1] - nodes[b][1]).powi(2) + (nodes[a][2] - nodes[b][2]).powi(2)).sqrt();
            if d < 3.0 && sim.nav.move_test(&sim.world, nodes[a], nodes[b], false, false).0 == 1 {
                adj[a].push((b, d));
                adj[b].push((a, d));
            }
        }
    }
    let nearest = |p: V3| -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (i, q) in nodes.iter().enumerate() {
            let dy = (q[1] - p[1]).abs();
            let d = dxz(*q, p) + dy * dy * 8.0;
            if best.is_none_or(|(bd, _)| d < bd) { best = Some((d, i)); }
        }
        best.map(|(_, i)| i).filter(|&i| dxz(nodes[i], p) < 12.0)
    };
    let s = nearest(start)?;
    let g = nearest(dest)?;
    let mut dist = vec![f32::INFINITY; n];
    let mut prev = vec![usize::MAX; n];
    let mut heap = BinaryHeap::new();
    dist[s] = 0.0;
    heap.push(Q { cost: 0.0, node: s });
    while let Some(Q { cost, node }) = heap.pop() {
        if cost > dist[node] { continue; }
        if node == g { break; }
        for &(nb, w) in &adj[node] {
            let c = cost + w;
            if c < dist[nb] { dist[nb] = c; prev[nb] = node; heap.push(Q { cost: c, node: nb }); }
        }
    }
    if dist[g].is_infinite() { return None; }
    let mut path = Vec::new();
    let mut k = g;
    while k != usize::MAX {
        path.push(nodes[k]);
        if k == s { break; }
        k = prev[k];
    }
    path.reverse();
    // Trim the ends (the start/dest nodes stand in for the endpoints).
    if path.len() > 2 { Some(path[1..path.len() - 1].to_vec()) } else { Some(Vec::new()) }
}

/// The smallest-volume cel bbox containing `p` (the index, for probes).
pub fn cel_of(cels: &[nf_view::scene::Cel], p: [f32; 3]) -> Option<usize> {
    nf_view::scene::find_cel(cels, p)
}

// ---- the 07000001 ambush helpers (level-01-mayhew-wait-2) -----------------------------------
// The ally-wait hold (the kind-8 route's node 33, flag 0x20 [M NDrone2_ReachedDestNode
// 0x153358:85-94]) releases only on ch 0x99 — the AND of the three ambush guards' death
// channels 0x13/0x11/0x12 [D mux pl 318] — and the real trace holds the contact in 0x21 at
// (2.94,7.22) for 1262 frames while the ambush runs [L tests/traces/01-doors.trace]. The
// player clears it on foot. These are the two ladders the hall's own geometry demands: the
// hall's south wall walls the resupply/approach nav off from the corridor (the wedged
// resupply sat at segment t≈0.095 of every southward hop, the wedged guard approach at
// ≈0.47 — both gave up at the 3000-tick cap).

/// Back to the proven inside-the-hall stage point through the meet-room corridor. The
/// guards hunt along the hall's south entry, and an approach from the courtyard side wedges
/// on the hall's south wall; the meet-room hop crosses x≈1.9 south of the wall span
/// (z 11.1–13.1 [D cels]) and the hall hop is the east-door route the stage already proved.
pub fn hall_restage(w: &mut Walker, label: &str) {
    w.walk_nav_to([6.5, 6.4, 8.2], &format!("{label}: the meet-room corridor"), 1.6);
    w.walk_nav_to([2.9, 6.3, 16.3], &format!("{label}: the hall stage (east door)"), 3.0);
}

/// Dry inside the hall: a player steps out the door he came in by. East door (7.9,5.3,11.1)
/// [D placement] → the corridor boxes (resupply's walked-path corridor) → back inside.
pub fn hall_ammo_ladder(w: &mut Walker, label: &str) {
    // Along the hall's east side first: straight from the hall middle the leg wedges at
    // (5.45, 11.6) beside the door frame.
    w.walk_nav_to([5.6, 6.37, 14.8], &format!("{label}: the hall's east side"), 1.0);
    w.walk_nav_to([7.9, 5.3, 11.1], &format!("{label}: out the hall's east door"), 1.6);
    w.resupply(label);
    hall_restage(w, label);
}

/// Drake's reveal from the hall floor (83.1, −50.5): south along the hall's own nodes ([D path-0
/// dump]: 26 (83.1,−56.2) → 41 (83.1,−61.1) the stair foot), up the west stairs (nodes 41→42→43:
/// (83.1,43.4,−61.1)→(83.2,46.4,−70.2)→(95.6,49.4,−70.6)), north onto the balcony and into
/// TouchOnce #356 (box 92.9–98.0, 49.0–53.8, −79.8–−78.9 [D]) → ch 0x15 → SP #419 (0x06000072, the
/// party fly-through where Bond first sees Drake, 3000 ticks [M levels.md §5.1]), skipped with the
/// game's own skip action; then back down the west stairs to the hall floor. Ch 21 is the door
/// guards' second channel: #404/#417 (the library door) and #441/#442 (the east corridor) leave on
/// it [D p6 = 21, p8 = 100 — the port's second-tag arm].
#[allow(dead_code)]
pub fn drakes_reveal_07(w: &mut Walker) {
    for (name, at) in [
        ("the hall south-west node", [83.1f32, 43.6, -56.2]),
        ("to the west stair foot", [83.1, 43.6, -61.1]),
    ] {
        w.walk_nav_to(at, name, 1.4);
    }
    w.climb_stairs([83.2, 46.4, -70.2], "the west stairs", 1.6, 4200);
    w.climb_stairs([95.6, 49.4, -70.6], "the stair head", 1.6, 4200);
    {
        let sim = w.scene.sim.as_ref().unwrap();
        eprintln!("[07] upstairs at tick {} bond {:?}", w.total_ticks, sim.bond.pos);
        assert!(sim.bond.pos[1] > 48.0, "Bond must stand on the upper floor (y {:.2})", sim.bond.pos[1]);
        assert!(!sim.drones.channels.on(21), "ch 21 is off before the reveal plate");
    }
    w.walk_nav_to([95.5, 49.4, -76.5], "the balcony north", 1.5);
    {
        let target = [95.4f32, 49.4, -79.4]; // inside #356's XZ (92.9–98.0, −79.8–−78.9 [D])
        for t in 0..1500u32 {
            if w.scene.sim.as_ref().unwrap().drones.channels.on(0x15) { break; }
            let sim = w.scene.sim.as_ref().unwrap();
            let p = sim.bond.pos;
            let desired = (target[0] - p[0]).atan2(target[2] - p[2]);
            let err = wrap_pi(desired - sim.bond.yaw);
            let input = Input { turn: err.clamp(-0.08, 0.08), forward: if err.abs() > 1.0 { 0.0 } else { 1.0 }, ..Default::default() };
            w.tick(input, false);
            if t % 300 == 0 { eprintln!("[07 reveal t{t}] bond {:?} 0x15 {}", w.scene.sim.as_ref().unwrap().bond.pos,
                w.scene.sim.as_ref().unwrap().drones.channels.on(0x15) as u8); }
        }
    }
    assert!(w.scene.sim.as_ref().unwrap().drones.channels.on(0x15), "Drake's reveal plate #356 fired ch 0x15 [D placements]");
    // The fly-through holds Bond; the walker's tick carries the game's skip action until it ends.
    w.wait_enabled(4200, "the Drake fly-through");
    {
        let sim = w.scene.sim.as_ref().unwrap();
        assert!(sim.drones.scripts.players.iter()
            .any(|p| p.scripts.contains(&0x0600_0072) && p.state >= 3),
            "the Drake fly-through (0x06000072) ran through the real trigger [M levels.md §5.1]");
        let guards: Vec<usize> = sim.drones.list.iter()
            .filter(|g| matches!(g.placement, 404 | 417) && g.present).map(|g| g.placement).collect();
        assert!(guards.is_empty(), "the library door guards leave on ch 21 [D p6 = 21], still there: {guards:?}");
    }
    w.walk_nav_to([95.6, 49.4, -70.6], "back on the west balcony", 1.4);
    w.climb_stairs([83.2, 46.4, -70.2], "down the west stairs", 1.6, 4200);
    for (name, at) in [
        ("the west stair foot", [83.1f32, 43.4, -61.1]),
        ("the hall south-west node", [83.1, 43.6, -56.2]),
        ("the hall floor", [83.1, 43.6, -50.5]),
    ] {
        w.walk_nav_to(at, name, 1.4);
    }
}
