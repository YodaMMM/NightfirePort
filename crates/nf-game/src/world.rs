//! Static collision world: every placed object's collision geometry (map block 0x2E, docs/formats/collision.md)
//! transformed to world space. Used for line of sight and floors. The game tests rays against each cel's box tree
//! (`Intersect_RayGeom`); here each object keeps its triangles behind one AABB — same answers, simpler culling.

use nf_formats::level::{Instance, Level};
use nf_formats::placement::transform;
/// The cylinder test's arithmetic as the PS2 (PCSX2's EE) rounds it: the VU0 macro ops (`vadd`,
/// `vsub`, `vmul`, `vmulbc`, `vaddbc`) toward zero; the FPU `add.s`/`sub.s` toward zero after the
/// smaller operand loses the bits past one guard position (ps2float::add_noguard); `mul.s` toward
/// zero; `div.s` and `sqrt.s` to nearest (PCSX2 runs both under a nearest MXCSR; the shared EE
/// interpreter's div.s/sqrt.s match [L ee.rs]).
mod pf {
    use nf_formats::ps2float as q;
    pub use q::{add, mul, sub};
    pub fn div(a: f32, b: f32) -> f32 { a / b }
    pub fn sqrt(a: f32) -> f32 { a.sqrt() }
    pub fn fadd(a: f32, b: f32) -> f32 { q::add_noguard(a, b, true) }
    pub fn fsub(a: f32, b: f32) -> f32 { q::add_noguard(a, -b, true) }
}
use std::collections::HashMap;

pub type V3 = [f32; 3];

#[derive(Clone)]
struct Object {
    lo: V3,
    hi: V3,
    tris: std::ops::Range<usize>,
}

/// The moving set: geometry, each object's id and matrices (last tick, this tick), and the matrices by id from the
/// last `set_dynamic` (for the next one's "last tick").
#[derive(Default)]
struct Moving {
    geo: Geo,
    movers: Vec<(u64, Mat4, Mat4)>,
    last: std::collections::HashMap<u64, Mat4>,
    /// The last call's `(id, hash)` parts, in order — the unchanged-set fast path's key (`set_dynamic`).
    last_parts: Vec<(u64, u32)>,
    /// The last call's shape-bearing parts `(id, hash, matrix)`, aligned with `geo.objects` — the
    /// per-part reuse key (a part whose triple is unchanged memcpy's its stored block).
    last_objects: Vec<(u64, u32, Mat4)>,
    /// Each shape-bearing part's glist flags (`celglist+0x44`, the object's obj+0xF0 through
    /// `Control_SetGList` 0x134960), aligned with `geo.objects` — what `pick_admits` reads.
    flags: Vec<u32>,
    /// frame-hitches: the set before last, kept for its buffers. A rebuild (any part moved) fills
    /// these cleared buffers instead of fresh ones. On a level whose movers never rest (0700001b's)
    /// that was ~1.4 MB of new allocations every tick. Never read as geometry.
    spare: Spare,
}

/// `Moving`'s recycled buffers (see `Moving::spare`).
#[derive(Default)]
struct Spare {
    geo: Geo,
    movers: Vec<(u64, Mat4, Mat4)>,
    last: std::collections::HashMap<u64, Mat4>,
    last_parts: Vec<(u64, u32)>,
    last_objects: Vec<(u64, u32, Mat4)>,
    flags: Vec<u32>,
}

type Mat4 = nf_formats::anim::Mat4;

impl Moving {
    /// The glist flags of `o` when it is a pane part of this set, `None` for anything else
    /// (including an object of another set: `o` must lie inside `geo.objects` to match).
    fn pane_flags(&self, o: &Object) -> Option<u32> {
        let base = self.geo.objects.as_ptr() as usize;
        let at = (o as *const Object as usize).checked_sub(base)? / std::mem::size_of::<Object>();
        if at >= self.geo.objects.len() || !std::ptr::eq(&self.geo.objects[at], o) { return None; }
        (self.movers.get(at)?.0 & PANE_PART != 0).then(|| self.flags.get(at).copied().unwrap_or(0))
    }

    /// The object's index in `geo.objects` (the `pane_flags` pointer arithmetic, shared).
    fn obj_index(&self, o: &Object) -> Option<usize> {
        let base = self.geo.objects.as_ptr() as usize;
        let at = (o as *const Object as usize).checked_sub(base)? / std::mem::size_of::<Object>();
        (at < self.geo.objects.len() && std::ptr::eq(&self.geo.objects[at], o)).then_some(at)
    }

    /// The masked walks' per-object admission pair, index-aligned with `geo.objects`: the part's
    /// `obj+0xF0` word — `Collide_PickObj` 0x1eae80:70-82 tests it on EVERY picked object (the
    /// base 0x20 plus 0x1000/0x40/0x10 against query-mask 0x20/8/4) — and its `obj+0xFF` class
    /// byte for the :83-87 type arms (0x400 rejects 3/0x12, 0x100 rejects 2/0x11, 0x200 rejects 5).
    /// The word: the placement's `glist+0x44` rides the object through `Control_SetGList`
    /// 0x134960:11-12 [M — Door_Create 0x136100:71 calls it; the script-entity glist link lands
    /// there too]; a DynObject's live hide bit (obj+0xF0 bit 0x10, the 0x1af618:58/0x1db808:27
    /// hide writers) rides the id as `SIGHT_THROUGH_PART`. RB_Create writes obj+0xD8 directly
    /// [M 0x1d6bf0:52] and never links through Control_SetGList, so a rigid body's word is 0.
    /// The body (cylinder) query's gate for dynamic part `n`: `None` = never picked (glist bit
    /// 0x20 [M Collide_PickObj 0x1eae80:72-82 with the walk's HITTEST+0x98 = 0]), `Some(nopush)`
    /// = picked, with the obj+0xF0 bit-0x40 no-push flag [M Collide_Intersect 0x1ebaa8:44-50 →
    /// HITDATA+0x51 |= 2, Intersect_CylGeom 0x10a530-0x10a538].
    fn body_gate(&self, n: usize) -> Option<bool> {
        let fl = self.flags.get(n).copied().unwrap_or(0);
        if !pick_admits(QUERY_BODY, fl) { return None; }
        Some(fl & 0x40 != 0)
    }

    fn pick_pair(&self, n: usize) -> (u32, u8) {
        let Some(&(id, _, _)) = self.last_objects.get(n) else { return (0, 0) };
        let glist = if id & 0x800_0000_0000 != 0 { 0 }
            else { self.flags.get(n).copied().unwrap_or(0) | if id & SIGHT_THROUGH_PART != 0 { 0x10 } else { 0 } };
        // [M] pane 0x20 Break_Create 0x12c230:17; rigid body 0x1a RB_Create 0x1d6bf0:49; door
        // 0x1c Door_Create 0x136100:62; DynamicObject 0x52 DynamicObject_Create 0x18dbf8:22.
        // Script entities' class is not modeled [S] — 0, which the :83-87 arms never reject.
        let class = if id & PANE_PART != 0 { 0x20 }
            else if id & 0x800_0000_0000 != 0 { 0x1a }
            else if id & 0x100_0000_0000 != 0 { 0x1c }
            else if id & 0x1000_0000_0000 != 0 { 0x52 }
            else { 0 };
        (glist, class)
    }
}

/// How the ground under a point moved over the last tick (`Control_InheritVelocity` 0x133e88): the translation, the
/// change of heading (atan2 of the matrix's +Z x / z) and the object's position (the pivot of that turn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundMotion { pub delta: V3, pub turn: f32, pub pivot: V3 }

/// The game's `Collide_LineOfSight` 0x1edf50 filter masks (HITTEST+0x98), each including the
/// wrapper's own `| 4` [M disasm 0x176fec/0x1770b0 — docs/systems/drone-armed-peer.md:53-57].
/// Drop semantics: `Collide_Intersect` 0x1ebaa8:300-319 + `Collide_Pick` 0x1eb320:140-152 (see
/// `CollisionWorld::line_of_sight`).
pub const LOS_GUARD_VISION: u32 = 0xa27; // DroneVision_CanSeeObjectFrom 0x176f18:69/95 and its family (CanSeePosition 0x178438:70, LineOfSightToObject 0x178390:22, DroneCanSeeDrone 0x1760b0:80, NDrone2_CheckUnsurrender 0x14a168:30, HandleExplosives 0x1435f0:40, MessageObjVicinity 0x13a438:31 — the 0x500 arg is dead, class-5 blast takes the plain-0xa27 else branch)
pub const LOS_PLAYER_HEADROOM: u32 = 0xd; // Player_SSCrouch 0x1924c0:100-101 / Player_HandleJump 0x1916b0:161-162 mask 9 | 4
pub const LOS_PROBE_8: u32 = 0xc; // mask 8 | 4 — Player_SSGrapple 0x192860:86-88, Searchlight_Update 0x1cb900:338-340, Sensor_SetBeam 0x1af398:73-75, Bullet_homing 0x12f358:92-93
pub const LOS_SENSOR: u32 = 0xe; // Sensor_InCone 0x1af4f0:84-86 / Check_AutoAim 0x1a73f8:164-165 / Bullet_DoTrails flash 0x12d890:343-345 mask 0xa | 4
pub const LOS_TURRET_TRACK: u32 = 0x72f; // GT_Track 0x17f9c8:258 — the target scan's per-candidate `Collide_LineOfSight(from, cand+0x80, level, obj, cand, 0x72f)` filter (already includes the wrapper's | 4)
/// The drop-BIT math is the game's, proven: `pick_admits` is `Collide_PickObj` 0x1eae80:72-82
/// word-for-word and `surface_kept` is `Collide_Intersect` 0x1ebaa8:300-319 (verified
/// bit-by-bit against the decompile, markers-world-objects 2026-11-08). The APPLICATION
/// ENVELOPE around them is ported (los-mask-envelope 2026-11-08) into every masked walk, in the
/// game's order: (1) the obj+0xF0 skip word of EVERY picked object [M 0x1eae80:82 — the dynamic
/// part's word is `Moving::pick_pair`'s: the placement glist+0x44 through Control_SetGList
/// 0x134960:11-12, the live hide bit 0x10 riding the id]; (2) the type-byte arms [M 0x1eae80:83-87]
/// (0x100 rejects obj+0xFF 2/0x11, 0x200 rejects 5, 0x400 rejects 3/0x12 — 0x72f therefore
/// ignores every body-class object; the port's part classes: pane 0x20 [M 0x12c230:17], rigid
/// body 0x1a [M 0x1d6bf0:49], door 0x1c [M 0x136100:62], DynamicObject 0x52 [M 0x18dbf8:22] —
/// none of them in the rejected sets, the arms are carried for the envelope); (3)
/// `SIGHT_THROUGH_PART` reaches `pick_admits` (mask bit 4 skips glist-0x10 objects,
/// 0x1eae80:79-81); (4) the obj-pass drop under mask bit 0x8 reaches the dynamic non-pane parts
/// through the same word (`Collide_Intersect` 0x1ebaa8:93-99 flags the hit, :317 discards it);
/// (5) the subject exclusions (HITTEST+0x74/0x78, 0x1eae80:57-59) stay on
/// `line_of_sight_excluding`'s exclude_hashes — the game's other masked callers' subjects (the
/// seer/target pair DroneVision_CanSeeObjectFrom 0x176f18:69-70, the corona+player pair
/// Searchlight_Update 0x1cb900:338-340, the pickup Pickup_Update 0x18e148:212-214) are vacuous
/// in the port: no body object poses into the dynamic set.
pub const LOS_MASKS_ON: bool = true;

/// The body queries' HITTEST+0x98: zero. Bond's walk writes it to 0 on every substate but the
/// zipline [M Player_Collision 0x194df0:88, :382], a guard's to 0 every tick [M NDrone2_Collision
/// 0x140e90:62], so neither ever filters a pane out.
pub const QUERY_BODY: u32 = 0;

/// The object half of a query's mask: `Collide_PickObj` 0x1eae80's flag test. Bit 0x20 of the
/// object's glist flags is never picked; the query's 0x20 adds 0x1000, its 0x8 adds 0x40, its 0x4
/// adds 0x10 [M 0x1eae80:70-85]. The type-byte arms (mask 0x100/0x200/0x400 against obj+0xFF 2/0x11,
/// 5, 3/0x12) cannot reject a pane, whose type byte is 0x20 [M Break_Create 0x12c230:17].
pub fn pick_admits(mask: u32, glist_flags: u32) -> bool {
    let mut skip = 0x20;
    if mask & 0x20 != 0 { skip |= 0x1000; }
    if mask & 0x8 != 0 { skip |= 0x40; }
    if mask & 0x4 != 0 { skip |= 0x10; }
    glist_flags & skip == 0
}

/// The surface half of a query's mask: `Collide_Intersect` 0x1ebaa8:300-319, for one triangle of an
/// object whose glist flags are `glist_flags` (bit 0x40 is the node's pass flag, :93-99).
pub fn surface_kept(mask: u32, mat: u8, glist_flags: u32) -> bool {
    let low = mat & 0x3f;
    if mask & 0x800 != 0 && mat & 0x40 != 0 { return false; }
    if mask & 0x1 != 0 && (low == 0xd || low == 0xe) { return false; }
    if mask & 0x2 != 0 && low == 0x10 { return false; }
    if mask & 0x8 != 0 && (glist_flags & 0x40 != 0 || mat & 0xc0 != 0) { return false; }
    true
}

/// The `set_dynamic` part id bit of the breakable panes' collision parts (drone.rs's
/// `0x400_0000_0000 | breaks index`). What a query does with a pane is its own HITTEST+0x98:
/// the body queries carry 0 and stop on it, `line_of_sight` carries its caller's mask through
/// `pick_admits` and `surface_kept`, so guard sight (0xa27) passes material-0x10 glass and stops on
/// a material-0xF pane. The rays with no mask of their own yet (`segment`, `segment_bullet`, the
/// actor and flight families) still skip every pane. SETTLED against the game
/// (markers-world-objects 2026-11-08): the game has NO pane-specific ray rule — a pane is an
/// ordinary class-0xC object [M Break_Create 0x12c230:12-19] picked by any query whose mask
/// survives the generic filters [M Collide_PickObj 0x1eae80:72-90 — the flying bullet's own
/// query is mask 0 [M Bullet_update 0x12e7b0:389] and DOES pick panes], and dropped by the
/// 0x8/0x2-masked families through the generic pass-flag/material rules [M Collide_Intersect
/// 0x1ebaa8:305-319]. The port's baked `node_pass` on pane triangles reproduces the 0x8-family
/// drop inside `segment_bullet`'s `drop_pass` walk, and the flying bullet's pane contact lands
/// through the explicit bounds loop in drone.rs (`Breaks::seg_box_t`, the `Collide_FilterBullets`
/// weapon-word gate, one drain per bullet per tick like the game's single reciprocal contact
/// [M Collide_Update 0x1ea398:161-215]) — the served families' OUTCOMES match the game while
/// the ray walks themselves skip the pane IDs. The skip is kept: blanket-enabling pane IDs in
/// the unmasked `segment` would make panes solid to stand-ins the game never runs
/// (`move_probe_clear` has no game query behind it), shifting every walkreal a window sits on.
/// A killed pane (`Break_Kill` 0x12b970:60, obj+0xFE |= 1) drops out of the set.
pub const PANE_PART: u64 = 0x400_0000_0000;

/// Set in a dynamic part's id when the sight ray skips it: obj+0xF0 bit 0x10 against HITTEST+0x98
/// bit 4 [M Collide_PickObj 0x1eae80:33-35].
pub const SIGHT_THROUGH_PART: u64 = 0x2000_0000_0000;

/// The dynamic-part id band of the gated hurt planes whose gate channel reads high (bit 46 + the
/// hurt list index, level-05-basin-floor-3). The plane joins the per-tick `set_dynamic` set only
/// while its channel reads high — the game's disabled bit law [M `Hurt_Create` 0x17e870 tail;
/// `Hurt_Update` 0x17e5d0:26-37; `Collide_Pick` 0x1eb320:140's `& 0x20` skip +
/// `Collide_PickObj` 0x1eae80:26-30's obj+0xF0 & 0x20 drop].
pub const HURT_PART: u64 = 0x4000_0000_0000;
/// The normalized-spine head-on cull [M Intersect_CylGeom 0x109da0:302-322]. level-0a-office-hatch-9
/// measured the arms' orientation: the game skips the horizontal face BELOW the spine (the
/// corner walk's y-0.19 floor-band lifter — the port dithered 1.13→1.21 on it while the game
/// crosses 1.127→1.120 [L fresh boot]) and keeps the one above/behind (the stair-step climb).
/// With f the A-from crossing fraction, a below-spine plane clamps to f=1 and an above-spine
/// one to f=0, so the skip arms are (up-face ∧ f>0.5) ∨ (down-face ∧ f<0.5) — the previous
/// arms had the f halves swapped. Still OFF: with the corrected arms the corner walk's
/// wedge MOVES (the try_walk_to line stalls at (−18.05, 5.22), 6000 ticks) — the global flip
/// needs the full real-path battery this window cannot run; the arms finding is pinned here
/// and in the report.
pub const HEAD_ON_CULL_ON: bool = false;

/// Scratch diagnostics gate (level-0a-office-hatch-9): `NF_CAPS_LOG=1` makes
/// `capsule_tri_contact` print every applied push (and every head-on-cull skip) as one
/// `eprintln` line — the per-tick capsule contact/push log the walk diagnoses run on. Off by
/// default; the hot path reads a `OnceLock` bool.
fn caps_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NF_CAPS_LOG").is_ok())
}

/// Scratch gate switch (level-0a-office-hatch-9): `NF_CAPS_GATE=1` turns the `dot(q − B, n) > 0`
/// push-tail gate on (see the contact fn). Off by default — measured before it lands.
///
/// level-0a-office-hatch-10 settled the game's reference (HITTEST+0x50 = BL+0x790) and it is NOT
/// the spine bottom: boot (0,0,0) via the object-alloc memset [M control_create_object 0x1344e0:17;
/// L ee_start_0700000a and ee_start_05 both read exactly zero at BL+0x790 while +0x760/+0x770 hold
/// the seeded A/B], the only writer is the per-landed-hit `+= world DeltaP` [M Collide_Intersect
/// 0x1ebaa8:353-373 — no other access exists: an exhaustive ACTION.ELF scan of every
/// immediate-offset instruction (sw/swc1/lw/lwc1/sqc2 0x3E-0x3F/lqc2 0x37/addiu) touching
/// 0x790/0x788/0x798 finds only menu-stack spills at 0x2012c4-8], and the live mid-play value is a
/// drift vector ≈ (1.21, 9.08, −14.45), ~15 m from its owner [L ee_snapshot.bin: BL 0x16cf0f0,
/// Bond at (104.71, 24.97, 107.05)]. The decoded tail `dot(q − HITTEST+0x50, n) > 0` +
/// `|q − HITTEST+0x50| < radius` [M Intersect_CylGeom 0x109da0:420-457] therefore fires only
/// against triangles within `radius` of that drifted point — near-never on a walked line. The
/// ref=bottom gate below is NOT the game's shape (it ports a value the field never holds) and its
/// hatch-9 pins missed both ways; the port keeps it env-gated OFF until the game's real wall-stop
/// source is identified (the tail cannot be it — see docs/reports/level-0a-office-hatch-10.md).
static CAPS_GATE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static WALK_KILL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The settle-5 radial-tail rule — level-0a-band-settle-6-c RESTRICTED state. The full suite
/// broke 21 tests across many levels with the settle-6-b all-on landing (Bond settles ~1 unit
/// high: the teleport-settle climbs the spine bottom to r above the floor — interactables_07000015
/// y 41.315 vs the walkway ~40.35 — so floor touch plates, walk-over pickups and use-key doors
/// fail). Measured on this round's repro runs, NONE of the four landed deltas is landable on the
/// port's substitute tail today:
///   — D4 (the always-on dot gate [M 0x10a568]) turns the behind-plane wedge faces inert; the
///     walk's settle then climbs the sloped skirts to the r-equilibrium (the 21-test break).
///   — D3 alone (the on-edge Q2 re-run [M 0x10a344-0x10a4fc] + the second call's flags-99 gate
///     [M 0x10a510/0x10a528]) perturbs the edge-contact push ~2e-4 and re-enters the same climb
///     (interactables_07000015 8/12 red) while its 01-plate-walk fix stands [M the bisect].
///   — D1/D5 (the always-on v̂ tail, the |v|==0 zero quad [M 0x10a5bc]) shift the same settle.
/// The tail's gates live inside the accumulator-relative arm in the decompile (v = hitpoint −
/// HITTEST+0x50 [M 0x109da0:421-431]) whose |v| < radius gate near-never passes on a walked line
/// [L ee_snapshot drift ≈15 m from the owner] — the game's real walk-vertical is the feet band
/// [M Player_FeetOnPoint 0x194188] + the walked dy, not this tail. ALL FOUR deltas are therefore
/// REVERTED to the settle-3 merged shape (the 20 non-01 levels' green state); the tail operand
/// decode [M 0x10a53c-0x10a61c] and the feet-band port stay open work — see
/// docs/reports/level-0a-band-settle-6-c.md.
/// HELD BACK (env-gated, default off): the Dist2Tri flags-99 behind-plane skip on the FIRST
/// query [M 0x109770 + 0x10a33c `beq v1,99`]. It is [M]-faithful, but its landing wedges the
/// 01 escort walk: after guard 6 dried the gun, every nav leg out of (5.48, 6.67, 11.60) gave
/// up at the 3000-tick cap with segment_to_target=Some on all targets (the resupply pocket —
/// the push shape that used to carry Bond out of it is a behind-plane face the game skips).
/// Set NF_CAPS_D2 to measure it; the next round re-derives the 01 harness pins against it.
static CAPS_D2: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

#[derive(Default)]
struct Geo {
    tris: Vec<[V3; 3]>,
    /// Each triangle's surface byte (`HITDATA+0x50`; `& 0x3F` indexes `EffectInfo`).
    mats: Vec<u8>,
    /// Per triangle: the owning glist node's bullet-pass flag — the placement's glist flags bit
    /// 0x40 (`celglist+0x44` → `cel+0x94` [M parsemap_block_map_data_static 0x1d1998:103]).
    /// `Collide_Intersect` 0x1ebaa8:143-145 ORs it into `HITDATA+0x51` bit 1 on every hit of the
    /// node, and the bullet-family queries (HITTEST+0x98 bit 0x8 — the aim trace 0x20a/0x208,
    /// `Bullet_homing`'s LOS 8) drop such hits outright (disasm 0x1ebff0-0x1ec010), so bullets fly
    /// through the whole node. fix-foliage-bullets.
    pass: Vec<bool>,
    /// Per triangle: part of a dedicated blocker mesh (every face of its object carries the
    /// surface byte 0x40 exactly, e.g. 0700000c's `ventblocker_01`). Those faces stop a body only
    /// from their front side — see `body_mat`.
    oneway: Vec<bool>,
    /// Per triangle: the game's STORED plane record (world space: n, d with n·x + d = 0), the
    /// plane `Intersect_CylGeom` 0x109da0 hands `ASH_vecutil_Dist2Tri` 0x109770 (the record at the
    /// leaf words + plane·2 [M disasm 0x10a1d8-0x10a1e8]). Empty / NaN = the winding plane.
    planes: Vec<[f32; 4]>,
    objects: Vec<Object>,
    /// Static only (`chunk`): bounds over runs of consecutive `objects` (`tris` = an object index range), so a query
    /// skips whole runs. Empty = test every object.
    groups: Vec<Object>,
    /// Static only (`chunk`): for each chunked run, the pushed object (instance) it came from — the
    /// cel-scope bucketing key (fix-safe08b). One entry per `objects` entry after `chunk`.
    owners: Vec<u32>,
    /// Static only (`chunk`): the uniform-grid index `along` reads its candidates from (perf-240e).
    /// `None` = the linear group scan.
    grid: Option<ObjGrid>,
}

/// perf-240e: a uniform 3-D grid over a chunked geometry set's objects — a candidate filter in
/// FRONT of `along`'s own box tests, never instead of them. Every object is listed in every cell its
/// bounds (padded by `GRID_PAD`) overlap; a segment query gathers the cells its sub-segments' boxes
/// (padded by `GRID_PAD` again) overlap, sorts and dedups the object indices, and then applies the
/// SAME two `seg_box` tests `along` applies (the object's group, then the object). An object that
/// passes `seg_box` (padding 1e-3) has a point of the segment within 1e-3 of its box, so its padded
/// box shares a cell with that point's sub-segment box — the candidate set is a superset of the
/// scan's set, the filter cuts it to exactly that set, and the ascending sort reproduces the scan's
/// order (groups ascending, objects ascending inside each). So every ray query sees the same
/// objects in the same order: the same hits, the same nearest, the same tie-breaks. Objects with
/// non-finite bounds or covering more than `GRID_BIG` cells sit on `always` (every query);
/// non-finite or huge query segments fall back to the scan. `NF_GRID_VERIFY` checks every query
/// against the scan and panics on any difference.
struct ObjGrid {
    origin: V3,
    cell: f32,
    dims: [usize; 3],
    /// CSR: cell `c`'s objects are `items[start[c]..start[c + 1]]`, ascending.
    start: Vec<u32>,
    items: Vec<u32>,
    always: Vec<u32>,
}

const GRID_PAD: f32 = 0.05;
const GRID_BIG: usize = 4096;
const GRID_GROUP: usize = 32;
/// `along`'s grid path: segments whose largest axis span is at most this (units).
const GRID_SHORT: f32 = 6.0;

static GRID_VERIFY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
fn grid_verify() -> bool { *GRID_VERIFY.get_or_init(|| std::env::var_os("NF_GRID_VERIFY").is_some()) }

impl ObjGrid {
    fn build(objects: &[Object]) -> Option<ObjGrid> {
        let finite = |o: &Object| (0..3).all(|k| o.lo[k].is_finite() && o.hi[k].is_finite() && o.lo[k] <= o.hi[k]);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for o in objects.iter().filter(|o| finite(o)) {
            for k in 0..3 { lo[k] = lo[k].min(o.lo[k]); hi[k] = hi[k].max(o.hi[k]); }
        }
        if !(0..3).all(|k| lo[k].is_finite() && hi[k].is_finite()) { return None; }
        let origin = [lo[0] - 2.0 * GRID_PAD, lo[1] - 2.0 * GRID_PAD, lo[2] - 2.0 * GRID_PAD];
        let ext = [0, 1, 2].map(|k| (hi[k] - lo[k]) as f64 + 4.0 * GRID_PAD as f64);
        let cell = ((ext[0] * ext[1] * ext[2] / 262_144.0).cbrt() as f32).max(2.0);
        let dims = [0, 1, 2].map(|k| ((ext[k] / cell as f64).ceil() as usize).max(1));
        let ncell = dims[0] * dims[1] * dims[2];
        let mut g = ObjGrid { origin, cell, dims, start: vec![0; ncell + 1], items: Vec::new(), always: Vec::new() };
        let mut ranges: Vec<Option<([usize; 3], [usize; 3])>> = Vec::with_capacity(objects.len());
        for (i, o) in objects.iter().enumerate() {
            let r = if finite(o) {
                let a = [o.lo[0] - GRID_PAD, o.lo[1] - GRID_PAD, o.lo[2] - GRID_PAD];
                let b = [o.hi[0] + GRID_PAD, o.hi[1] + GRID_PAD, o.hi[2] + GRID_PAD];
                g.range(a, b)
            } else { None };
            match r {
                Some((a, b)) if (b[0] - a[0] + 1) * (b[1] - a[1] + 1) * (b[2] - a[2] + 1) <= GRID_BIG => {
                    for z in a[2]..=b[2] { for y in a[1]..=b[1] { for x in a[0]..=b[0] { let c = g.idx(x, y, z); g.start[c + 1] += 1; } } }
                    ranges.push(Some((a, b)));
                }
                _ => { g.always.push(i as u32); ranges.push(None); }
            }
        }
        for c in 0..ncell { g.start[c + 1] += g.start[c]; }
        let mut fill = g.start.clone();
        g.items = vec![0; g.start[ncell] as usize];
        for (i, r) in ranges.iter().enumerate() {
            let Some((a, b)) = r else { continue };
            for z in a[2]..=b[2] { for y in a[1]..=b[1] { for x in a[0]..=b[0] {
                let c = g.idx(x, y, z);
                g.items[fill[c] as usize] = i as u32;
                fill[c] += 1;
            } } }
        }
        Some(g)
    }

    fn idx(&self, x: usize, y: usize, z: usize) -> usize { (z * self.dims[1] + y) * self.dims[0] + x }

    /// The clamped cell range of the box `a..b`; `None` when the box misses the grid.
    fn range(&self, a: V3, b: V3) -> Option<([usize; 3], [usize; 3])> {
        let (mut ra, mut rb) = ([0usize; 3], [0usize; 3]);
        for k in 0..3 {
            let fa = ((a[k] - self.origin[k]) / self.cell).floor();
            let fb = ((b[k] - self.origin[k]) / self.cell).floor();
            if fb < 0.0 || fa >= self.dims[k] as f32 { return None; }
            ra[k] = fa.max(0.0) as usize;
            rb[k] = (fb as usize).min(self.dims[k] - 1);
        }
        Some((ra, rb))
    }

    /// Visits the grid cells the segment crosses, near to far (the DDA walk `candidates`
    /// documents), handing each cell's object list to `visit`; `visit` returning true stops the
    /// walk. Returns `None` (nothing visited) when the segment is non-finite, huge, or the walk
    /// would exceed its step cap — the caller then scans.
    fn walk(&self, from: V3, to: V3, mut visit: impl FnMut(&[u32]) -> bool) -> Option<bool> {
        if !(0..3).all(|k| from[k].is_finite() && to[k].is_finite() && from[k].abs() < 1e6 && to[k].abs() < 1e6) { return None; }
        let cell = self.cell as f64;
        let f = [0, 1, 2].map(|k| (from[k] as f64 - self.origin[k] as f64) / cell);
        let dd = [0, 1, 2].map(|k| (to[k] as f64 - from[k] as f64) / cell);
        // The step cap: the cells a segment can cross is at most the sum of its per-axis spans + 3.
        if dd.iter().map(|v| v.abs()).sum::<f64>() > 8000.0 { return None; }
        let mut c = [0, 1, 2].map(|k| f[k].floor() as i64);
        let step = [0, 1, 2].map(|k| if dd[k] > 0.0 { 1i64 } else if dd[k] < 0.0 { -1 } else { 0 });
        let tdelta = [0, 1, 2].map(|k| if dd[k] != 0.0 { 1.0 / dd[k].abs() } else { f64::INFINITY });
        let mut tmax = [0, 1, 2].map(|k| {
            if dd[k] > 0.0 { ((c[k] + 1) as f64 - f[k]) / dd[k] } else if dd[k] < 0.0 { (c[k] as f64 - f[k]) / dd[k] } else { f64::INFINITY }
        });
        let dims = self.dims.map(|n| n as i64);
        loop {
            if (0..3).all(|k| c[k] >= 0 && c[k] < dims[k]) {
                let ci = self.idx(c[0] as usize, c[1] as usize, c[2] as usize);
                if visit(&self.items[self.start[ci] as usize..self.start[ci + 1] as usize]) { return Some(true); }
            }
            let k = if tmax[0] <= tmax[1] && tmax[0] <= tmax[2] { 0 } else if tmax[1] <= tmax[2] { 1 } else { 2 };
            if tmax[k] > 1.0 + 1e-6 { break; }
            c[k] += step[k];
            tmax[k] += tdelta[k];
        }
        Some(visit(&self.always))
    }

    /// The candidate objects of `from → to`, ascending and unique; `None` = use the scan.
    ///
    /// The cells come from a 3-D DDA walk (Amanatides–Woo) of the segment in f64. A point of the
    /// segment within 1e-3 of an object's box (what `seg_box` accepts) lies in a cell the walk
    /// visits or, where rounding skips a corner sliver, within ~1e-9 of one; every cell holding a
    /// point within `GRID_PAD` − 1e-3 of the box lists the object (its bounds were padded by
    /// `GRID_PAD` at insertion), so the object is a candidate. The walk runs to t = 1 + a margin
    /// (extra cells only add candidates).
    fn candidates(&self, from: V3, to: V3) -> Option<Vec<u32>> {
        let mut out: Vec<u32> = Vec::with_capacity(64);
        self.walk(from, to, |items| { out.extend_from_slice(items); false })?;
        out.sort_unstable();
        out.dedup();
        Some(out)
    }
}

thread_local! {
    /// `Geo::any_hit`'s per-object visit stamps (epoch, stamp per object index).
    static ANY_STAMP: std::cell::RefCell<(u32, Vec<u32>)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

impl Geo {
    /// perf-240e: whether any object of `along(self, from, to)` satisfies `hit` (its triangle
    /// test) — for the yes/no queries, whose answer does not depend on the order objects are
    /// tested in. Walks the grid near to far (an occluder near the start ends it early), tests
    /// each object once (a stamp per object), through the same two `seg_box` tests `along`
    /// applies, so the objects tested are exactly `along`'s set (see `ObjGrid`). `None` = no grid
    /// or an unwalkable segment: the caller scans. `NF_GRID_VERIFY` re-runs the scan and compares.
    fn any_hit(&self, from: V3, to: V3, hit: &mut dyn FnMut(&Object) -> bool) -> Option<bool> {
        let grid = self.grid.as_ref().filter(|_| !self.groups.is_empty())?;
        let d = sub(to, from);
        let r = ANY_STAMP.with(|s| {
            let mut s = s.borrow_mut();
            let (epoch, stamps) = &mut *s;
            if stamps.len() < self.objects.len() { stamps.clear(); stamps.resize(self.objects.len(), 0); *epoch = 0; }
            *epoch = epoch.wrapping_add(1);
            if *epoch == 0 { stamps.iter_mut().for_each(|v| *v = 0); *epoch = 1; }
            let e = *epoch;
            grid.walk(from, to, |items| {
                for &i in items {
                    let iu = i as usize;
                    if stamps[iu] == e { continue; }
                    stamps[iu] = e;
                    let gr = &self.groups[iu / GRID_GROUP];
                    let o = &self.objects[iu];
                    if seg_box(from, d, gr.lo, gr.hi) && seg_box(from, d, o.lo, o.hi) && hit(o) { return true; }
                }
                false
            })
        })?;
        if grid_verify() {
            let scan = along_scan(self, from, to).any(|o| hit(o));
            assert_eq!(r, scan, "grid any-hit differs from the scan for {from:?} -> {to:?}");
        }
        Some(r)
    }
}

impl Geo {
    fn push(&mut self, tris: impl IntoIterator<Item = ([V3; 3], u8)>) { self.push_flags(tris, false) }

    /// frame-hitches: empty again for a dynamic-set rebuild, the buffers kept (`set_dynamic`'s
    /// recycled set). Every field a fresh `Geo` starts empty is emptied; the static-only index
    /// fields are never built on a dynamic set.
    fn clear_dynamic(&mut self) {
        let Geo { tris, planes, mats, pass, oneway, objects, groups, owners, grid } = self;
        tris.clear(); planes.clear(); mats.clear(); pass.clear(); oneway.clear(); objects.clear(); groups.clear(); owners.clear();
        *grid = None;
    }

    fn push_flags(&mut self, tris: impl IntoIterator<Item = ([V3; 3], u8)>, node_pass: bool) {
        if self.push_kept(tris, node_pass) { return; }
        self.objects.pop();
    }

    /// `push_flags` with each triangle's plane supplied (already in world space) instead of its
    /// winding plane: the same object, bounds, materials and flags `push_flags` builds.
    fn push_flags_planed(&mut self, tris: impl IntoIterator<Item = ([V3; 3], u8, [f32; 4])>, node_pass: bool) {
        let start = self.tris.len();
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (w, m, pl) in tris {
            for p in &w { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
            self.planes.push(pl);
            self.tris.push(w);
            self.mats.push(m);
            self.pass.push(node_pass);
        }
        let blocker = self.tris.len() > start && self.mats[start..].iter().all(|&m| m == 0x40);
        self.oneway.extend(std::iter::repeat(blocker).take(self.tris.len() - start));
        if self.tris.len() > start { self.objects.push(Object { lo, hi, tris: start..self.tris.len() }); }
    }

    /// `push_flags` that always adds the object — an empty collision mesh too (an empty tri range
    /// with inverted bounds, which no box test meets and `chunk` turns into no runs). The scoped
    /// static build needs one object per pushed instance: `chunk`'s `owners` key IS the object
    /// index, and `build_scoped`'s per-instance cel list counts every instance with collision —
    /// dropping an empty one shifted every later owner by one (G-052: 07000009's security-room
    /// floor and ceiling were bucketed under the next-lower room cel, so the eye-cel tie-break
    /// rays missed the room and the lobby cel won). Returns whether any triangle was added.
    fn push_kept(&mut self, tris: impl IntoIterator<Item = ([V3; 3], u8)>, node_pass: bool) -> bool {
        let start = self.tris.len();
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (w, m) in tris {
            for p in &w { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
            self.planes.push(winding_plane(&w));
            self.tris.push(w);
            self.mats.push(m);
            self.pass.push(node_pass);
        }
        let blocker = self.tris.len() > start && self.mats[start..].iter().all(|&m| m == 0x40);
        self.oneway.extend(std::iter::repeat(blocker).take(self.tris.len() - start));
        self.objects.push(Object { lo, hi, tris: start..self.tris.len() });
        self.tris.len() > start
    }

    /// Whether a hit on triangle `k` carries the game's bullet-pass bit (`HITDATA+0x51` bit 1):
    /// the placement's glist flags bit 0x40 OR the surface byte's bit 0x40 — `Collide_Intersect`
    /// 0x1ebaa8 sets the flag from either (the node word at disasm 0x1ebaec-fc — the runtime cel's
    /// `+0x94` = the placement's `celglist+0x44` word [M parsemap_block_map_data_static 0x1d1998
    /// disasm 0x1d1ac0-0x1d1ad0], the surface byte at disasm 0x1ebf78-0x1ebf80, no query-flag gate
    /// on either). The surface byte's bit 0x80 sets the same pass bit UNCONDITIONALLY too (disasm
    /// 0x1ebf94's `movn a1,v0,a0` sits in the beq's DELAY SLOT — it executes whatever the mask),
    /// so the bit-0x8 queries hard-drop 0x80-byte hits as well; the port leaves that source out
    /// because no shipped surface byte carries 0x80 (the 02 census: bytes 0x00..0x15, 0x40 [D]) —
    /// and because for the flying round the handler re-decides the byte's 0x80 with a 50/50 roll
    /// (`Bullet_CollisionHandler` 0x12ce80 disasm 0x12cf90-0x12cfac, `Rand_Rand(0x3f) & 1`), which
    /// stays in the walk's roll (`penetration_roll_node`, effect.rs). fix-foliage-bullets.
    /// The surface byte the body contact sees: a dedicated blocker face reads 0xC0, which
    /// `capsule_tri_contact` treats as one-way [M Dist2Tri 0x109770: a query point behind the
    /// face's plane returns code 99, and Intersect_CylGeom 0x109da0 skips the face].
    fn body_mat(&self, k: usize) -> u8 { if self.oneway.get(k).copied().unwrap_or(false) { 0xC0 } else { self.mats[k] } }

    /// The plane the body push tests triangle `k` against: the stored record, else the winding.
    fn plane(&self, k: usize) -> [f32; 4] {
        match self.planes.get(k) { Some(p) if !p[3].is_nan() => *p, _ => winding_plane(&self.tris[k]) }
    }

    /// Overwrites the planes of the last `planes.len()` pushed triangles (the stored records,
    /// already in world space).
    fn set_tail_planes(&mut self, planes: &[[f32; 4]]) {
        let n = self.planes.len();
        if planes.len() > n { return; }
        self.planes[n - planes.len()..].copy_from_slice(planes);
    }

    fn bullet_pass(&self, k: usize) -> bool { self.pass[k] || self.mats[k] & 0x40 != 0 }

    /// Split every object into runs of `n` consecutive triangles with their own bounds. Static geometry only: its
    /// objects carry no identity, so the queries (`near`, `segment_in`) return exactly the same hits, but a
    /// segment no longer tests every triangle of a large room mesh whose overall box it touches. Mesh triangles
    /// are stored in strip order, so consecutive runs are spatially compact. (07000007: the per-drone `drawn`
    /// ray cost 12 of a 15 ms tick before this.)
    fn chunk(&mut self, n: usize) {
        let mut out = Vec::with_capacity(self.tris.len() / n + self.objects.len());
        let mut owners = Vec::with_capacity(self.tris.len() / n + self.objects.len());
        for (si, o) in self.objects.iter().enumerate() {
            let mut s = o.tris.start;
            while s < o.tris.end {
                let e = (s + n).min(o.tris.end);
                let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                for t in &self.tris[s..e] { for p in t { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } } }
                out.push(Object { lo, hi, tris: s..e });
                owners.push(si as u32);
                s = e;
            }
        }
        self.objects = out;
        self.owners = owners;
        self.groups.clear();
        let mut s = 0;
        while s < self.objects.len() {
            let e = (s + GRID_GROUP).min(self.objects.len());
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for o in &self.objects[s..e] { for k in 0..3 { lo[k] = lo[k].min(o.lo[k]); hi[k] = hi[k].max(o.hi[k]); } }
            self.groups.push(Object { lo, hi, tris: s..e });
            s = e;
        }
        debug_assert!(self.groups.iter().enumerate().all(|(j, gr)| gr.tris.start == j * GRID_GROUP));
        self.grid = ObjGrid::build(&self.objects);
    }
}

/// One block-0x21 portal as the two triangles `Intersect_Portal` (0x1ea7b8) tests (its `Index_189`
/// indexing: corners 0,1,2 then 0,2,3), with the two cells it joins.
#[derive(Clone)]
pub struct ScopePortal {
    pub tris: [[V3; 3]; 2],
    pub a: usize,
    pub b: usize,
    /// The portal's reference point: the 4 corners' average, stored at portal+0x70 by
    /// `build_alloc_portal` 0x1c8928 (`puVar2[0x1c..0x1e] = (c0+c1+c2+c3)·0.25`) — the point
    /// `Intersect_Portal` 0x1ea7b8's 0x800 path projects the query segment against (fix-08-collision2;
    /// the port used corner 0, which missed crossings on long doorways).
    pub centre: V3,
}

/// The cel graph the game scopes collision queries with: one bbox per runtime cel (the parse-wide
/// pCelList records) and the portals between them. Plain data — `nf-view` maps its parsed graph in
/// at `CollisionWorld::build_scoped`.
#[derive(Clone, Default)]
pub struct ScopeGraph {
    pub cells: Vec<([f32; 3], [f32; 3])>,
    pub portals: Vec<ScopePortal>,
    /// The runtime cel's room-cel bit (`cel+0x3c & 0x40000`): `build_FindCel` 0x1c8cb0's candidate
    /// walk collects ONLY room cels (both the `glb_world` `gbl_room_cels` branch and the per-world
    /// chain branch filter the flag), so the relink's FindCel fallback must too. fix-swim-entry.
    pub room: Vec<bool>,
}

/// The per-cell static buckets + the graph, built once (`build_scoped`).
struct ScopeData {
    graph: ScopeGraph,
    /// `stat.objects` (chunked-run) indices per cell.
    cells: Vec<Vec<u32>>,
    /// Runs whose instance mapped to no cell: tested by every scoped query (the port's safety net —
    /// the game leaves such objects unlinked and untested, but a mapping miss here must not eat a wall).
    always: Vec<u32>,
}

/// What a surface hit belongs to — `HITDATA+0x54` (the cel of a static hit) / `+0x58` (the
/// object of a dynamic hit) [M Effect_Create 0x1ce688:64-66, Effect_Bullet 0x1ce8a8:160-200].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitHost {
    /// A static hit: the cel-scope bucket index of the hit run (`None` when unknown).
    Cel(Option<u32>),
    /// A dynamic part (`set_dynamic` id) and its world matrix at the hit.
    Object(u64, Mat4),
}

/// A pass-flagged contact the flying round's trace walks PAST — one entry of
/// `Bullet_CollisionHandler` 0x12ce80's sorted contact walk: the fraction, the front-face normal,
/// the RAW surface byte (`HITDATA+0x50`, the game never masks it on store [M Intersect_RayGeom
/// 0x10a8c8:326]) and the decal host. The game's flight trace (the bullet's HITTEST+0x9a = 0x20
/// [M Bullet_update 0x12e7b0 disasm 0x12f030-0x12f058]) drops NOTHING at the intersect — the mask
/// bits 0x1/0x2/0x8/0x10/0x800 are all clear — so every contact lands in the sorted list and the
/// handler decides per contact: pass (the node/cel word's bit 0x40, the byte's bits 0x40/0x80 or
/// the glass rule) → `Effect_Create` at the contact (the material's `EffectInfo+0x84` emitter —
/// the water splash for byte 0xE — plus `Effect_Bullet`'s gas and decal), state stays 1, next
/// contact [M 0x12cff0 `bne s4,zero,0012d020` skips the state-2 store]; solid → state 2, the
/// round stops there. bullet-pass-water.
#[derive(Clone, Copy, Debug)]
pub struct FlightPass {
    pub t: f32,
    pub normal: V3,
    pub mat: u8,
    pub host: HitHost,
}

/// Static geometry, plus moving objects (script animations' discrete parts: docs/systems/script-player.md) placed each
/// tick with `set_dynamic` — `Collide_PickObj` (0x1eae80) tests any object linked into a cel with collision data
/// (`obj+0xD8`) whatever moves it.
pub struct CollisionWorld {
    stat: Geo,
    /// Objects whose glist flags carry 0x1000 (the "BlockingPoly_PlayerMissile" family): the game's
    /// `Collide_Pick` (0x1eb320 disasm 0x1eb480-0x1eb49c) skips collision nodes whose cel flags word
    /// (cel+0x94 = the glist flags) has bit 0x1000 when the query's HITTEST+0x98 carries bit 0x20 —
    /// the actor-movement queries — while ray/sight queries (flags 0x18 et al) still hit them. On
    /// 07000008 these objects are a bullet cage over the whole map (a lid at y 52.8, a floor at
    /// y −40 and two walls over the station walkway) that must not block Bond on foot [D level data;
    /// the level is playable in the game across that wall]. They stay solid to `segment` (bullets,
    /// sight, the floor rays).
    missile: Geo,
    dynamic: std::sync::RwLock<Moving>,
    /// Collision triangles (object space) of every hashed glist object, for `set_dynamic`.
    shapes: std::collections::HashMap<u32, Vec<[V3; 3]>>,
    shape_mats: std::collections::HashMap<u32, Vec<u8>>,
    /// Each shape's stored plane records (object space), keyed like `shapes`.
    shape_planes: std::collections::HashMap<u32, Vec<[f32; 4]>>,
    /// `WldGravity.y` (0x2d8894): -9.8, or 0 on a level whose player start has param 3 == 2 [M
    /// Player_Init 0x1910f8:152-172 `Vec_Zero(&WldGravity)`]. The disc's one such start is
    /// 0700001b's.
    gravity_y: f32,
    /// Each shape's glist flags (`MapObject::flags`, `celglist+0x44`), keyed like `shapes`.
    shape_flags: std::collections::HashMap<u32, u32>,
    /// The objects' glist flags words (celglist+0x44 = the entity-params payload +4 [M
    /// `parsemap_block_entity_params` 0x1d1508 — the runtime record's +0x44 dword]), keyed like
    /// `shapes` (real hashcodes and the anonymous `(map, object)` synthetic keys). This is the
    /// word `Control_SetGList` 0x134960:11 copies into `obj+0xF0` — the pick's gate word
    /// (`Collide_PickObj` 0x1eae80's mask, the per-cel walk's 0x3000 pre-filter).
    glist_flags: std::collections::HashMap<u32, u32>,
    /// The cel scope (`build_scoped`): when set, the actor queries (`capsule_push`, the floor ray,
    /// the take ray) test only the cels the game's straddle walk keeps — `Collide_StraddleCels`
    /// 0x1eac98 via `Intersect_Portal` 0x1ea7b8, cap 0x7e cels, the start cel always kept.
    scope: Option<ScopeData>,
    /// Static only: per pushed instance (the `owners` ordinal), whether it is CEL geometry (the
    /// placement flags' 0x8000 [M 0x1d1998:92]) — the aim ray's filter (aim-snap-objects).
    aim_pick: Vec<bool>,
    /// The gated hurt planes whose gate channel reads high this tick (level-05-basin-floor-3):
    /// the scene posts them from the hurt pass (whose per-tick gate maintenance runs first) and
    /// `Drones::tick`'s `script_parts` extend carries them into the per-tick `set_dynamic` rebuild
    /// — a gated plane is solid exactly while its channel reads high [M `Hurt_Create` 0x17e870
    /// tail + `Hurt_Update` 0x17e5d0:26-37 + the pick's bit-0x20 skips]. Empty unless posted.
    hurt_parts: std::sync::RwLock<Vec<(u64, u32, Mat4)>>,
    /// The folded hurt instances' object-hit pairs (level-05-basin-floor-4): push ordinal →
    /// (damage, kind) for every pushed stat instance that is an UNGATED kind-0xE4 placement
    /// (`Level::folded_hurt` — the static fold's exact filter). The game delivers the hurt
    /// damage through the player's object hit [M `Player_DealWithObjHit` 0x194458:94-103 —
    /// obj+0xFF == 0x27 applies `Hurt_GetDamage`], i.e. from the collide pass's per-contact
    /// hit — so a capsule STANDING on a solid plane is hit while it touches. The port's
    /// equivalent records the push contacts (the `hurt_hits` log) and the sim delivers these
    /// pairs; the per-tick capsule re-test missed the settled stand (the spine bottom rests
    /// ~r above the floor).
    pub stat_hurts: HashMap<u32, (f32, u8, usize)>,
    /// The object-hit log (level-05-basin-floor-4): the stat push ordinals and the
    /// HURT_PART-tagged dynamic part ids the pushes' capsule actually contacted (a run counts
    /// when its contact moved the push accumulator — the game's hit is the collide pass's
    /// per-contact byproduct [M `Player_CollisionHandler` 0x1949a8:139-145 walks obj+0xD0 per
    /// contact]). The sim drains it once per tick and delivers the hurt damage.
    pub hurt_hits: std::sync::Mutex<Vec<u64>>,
}

/// The triangle's unit normal (= +cross(v1−v0, v2−v0), the stored-plane orientation the port's
/// one-sided tests use — docs/formats/collision.md's whole-disc check).
pub(crate) fn tri_normal(t: &[V3; 3]) -> V3 {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let l = dot(n, n).sqrt().max(1e-12);
    [n[0] / l, n[1] / l, n[2] / l]
}

/// The scalar stand-in for the game's slab tests: `ASH_Intersect_RayBox` 0x109ad0 (the VU0
/// ray-vs-leaf-box test `Intersect_RayGeom` 0x10a8c8 drives — origin +0x20, per-axis deltas
/// +0x40, length cap +0x8c, the parallel-axis ±inf stand-in DAT_0030c748 [M]) and the
/// `Intersect_BoxBox` overlap the box-tree walks use [M 0x1edc48].
fn seg_box(from: V3, d: V3, lo: V3, hi: V3) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let (l, h) = (lo[k] - 1e-3, hi[k] + 1e-3);
        if d[k].abs() < 1e-12 { if from[k] < l || from[k] > h { return false; } continue; }
        let inv = 1.0 / d[k];
        let (mut a, mut b) = ((l - from[k]) * inv, (h - from[k]) * inv);
        if a > b { std::mem::swap(&mut a, &mut b); }
        t0 = t0.max(a); t1 = t1.min(b);
        if t0 > t1 { return false; }
    }
    true
}

/// The objects the segment `from → to` passes through the bounds of (through `groups` when present).
fn along<'a>(g: &'a Geo, from: V3, to: V3) -> Along<'a> {
    let d = sub(to, from);
    // perf-240e: the grid's candidates through the same two box tests, in the scan's order (see
    // `ObjGrid`); `NF_GRID_VERIFY` compares every query's object sequence with the scan's.
    // Ordered queries take the grid for short segments only (the floor/feet rays): a long ray's
    // sorted candidate list costs more than the group scan it replaces, while the yes/no queries
    // walk the grid lazily instead (`Geo::any_hit`).
    let short = d[0].abs().max(d[1].abs()).max(d[2].abs()) <= GRID_SHORT;
    if let (Some(grid), false, true) = (g.grid.as_ref(), g.groups.is_empty(), short) {
        if let Some(cand) = grid.candidates(from, to) {
            let picked: Vec<u32> = cand.into_iter().filter(|&i| {
                let i = i as usize;
                seg_box(from, d, g.groups[i / GRID_GROUP].lo, g.groups[i / GRID_GROUP].hi) && seg_box(from, d, g.objects[i].lo, g.objects[i].hi)
            }).collect();
            if grid_verify() {
                let base = g.objects.as_ptr();
                let scan: Vec<u32> = along_scan(g, from, to).map(|o| ((o as *const Object as usize - base as usize) / std::mem::size_of::<Object>()) as u32).collect();
                assert_eq!(picked, scan, "grid candidates differ from the scan for {from:?} -> {to:?}");
            }
            return Along::Picked(g, picked.into_iter());
        }
    }
    along_scan(g, from, to)
}

/// perf-240g: `along`'s iterator without the two boxed iterators it allocated per query: the
/// grid's picked objects, or the scan — the groups' boxes, then each passing group's objects'
/// boxes (`flat_map` then `filter`, the same order), or every object's box when there are no
/// groups.
enum Along<'a> {
    Picked(&'a Geo, std::vec::IntoIter<u32>),
    Flat { objects: std::slice::Iter<'a, Object>, from: V3, d: V3 },
    Grouped { g: &'a Geo, groups: std::slice::Iter<'a, Object>, cur: std::slice::Iter<'a, Object>, from: V3, d: V3 },
}

impl<'a> Iterator for Along<'a> {
    type Item = &'a Object;
    fn next(&mut self) -> Option<&'a Object> {
        match self {
            Along::Picked(g, it) => it.next().map(|i| &g.objects[i as usize]),
            Along::Flat { objects, from, d } => { let (f, d) = (*from, *d); objects.find(|o| seg_box(f, d, o.lo, o.hi)) }
            Along::Grouped { g, groups, cur, from, d } => {
                let (f, d) = (*from, *d);
                loop {
                    if let Some(o) = cur.find(|o| seg_box(f, d, o.lo, o.hi)) { return Some(o); }
                    let gr = groups.find(|gr| seg_box(f, d, gr.lo, gr.hi))?;
                    *cur = g.objects[gr.tris.clone()].iter();
                }
            }
        }
    }
}

/// `along`'s linear scan (the groups' boxes, then the objects').
fn along_scan<'a>(g: &'a Geo, from: V3, to: V3) -> Along<'a> {
    let d = sub(to, from);
    if g.groups.is_empty() { Along::Flat { objects: g.objects.iter(), from, d } }
    else { Along::Grouped { g, groups: g.groups.iter(), cur: [].iter(), from, d } }
}

/// The objects whose bounds overlap `lo..hi` (through `groups` when present).
/// Architecture note: the game walks each object's collision-box tree collecting leaf boxes
/// into `ColBoxs`/`BoxCnt` — `RecurseBoxesBox` 0x1edc48 and `RecurseBoxesSph` 0x1edae0 (the
/// scalar pair `Intersect_CylTriGeom` 0x1e9a70:156 and `Intersect_PointGeom` 0x1e92d8:153
/// drive) and the VU0 `ASH_RecurseBoxesBox` 0x10ae50 (`Intersect_CylGeom` 0x109da0 drives)
/// [M]. The port parses the tree (`nf-formats/src/collision.rs`) but queries the flattened
/// triangle world through this AABB filter instead — SETTLED EQUAL
/// (markers-world-objects 2026-11-08): every triangle lies inside its leaf box [M the tree's
/// leaf records bound their vertex blocks] and inside its object's exact vertex box (the
/// port's `Object.lo/hi` = `push_kept`'s min/max over the object's own triangles), and a
/// hitting triangle lies inside the query box — so both the game's tree recursion and this
/// filter triangle-test every potentially-hitting triangle; the candidate sets agree and the
/// first-hit fraction is the same. The filter is an acceleration, not a behaviour claim.
fn overlapping<'a>(g: &'a Geo, lo: V3, hi: V3) -> impl Iterator<Item = &'a Object> + 'a {
    let out = move |o: &Object| (0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]);
    let all: Box<dyn Iterator<Item = &'a Object>> = if g.groups.is_empty() { Box::new(g.objects.iter()) } else {
        Box::new(g.groups.iter().filter(move |gr| !(0..3).any(|k| gr.hi[k] < lo[k] || gr.lo[k] > hi[k])).flat_map(move |gr| g.objects[gr.tris.clone()].iter()))
    };
    all.filter(move |o| !out(o))
}

/// First hit of `from → to` in one geometry set (fraction).
fn segment_in(g: &Geo, from: V3, to: V3) -> Option<f32> {
    for k in 0..3 { if from[k].min(to[k]).is_nan() { return None; } }
    let mut best = None::<f32>;
    for o in along(g, from, to) {
        if let Some(tt) = segment_in_tris(&g.tris[o.tris.clone()], from, to) { if best.is_none_or(|b| tt < b) { best = Some(tt); } }
    }
    best
}

/// `segment_in` over a set holding the one object `o` (its triangles in `tris`): the NaN gate, the
/// object's box test, the same triangle loop.
fn segment_in_obj(tris: &[[V3; 3]], o: &Object, from: V3, to: V3) -> Option<f32> {
    for k in 0..3 { if from[k].min(to[k]).is_nan() { return None; } }
    if !seg_box(from, sub(to, from), o.lo, o.hi) { return None; }
    segment_in_tris(&tris[o.tris.clone()], from, to)
}

/// The nearest two-sided hit of `from → to` over `tris` (the `segment_in` triangle loop).
fn segment_in_tris(tris: &[[V3; 3]], from: V3, to: V3) -> Option<f32> {
    let d = sub(to, from);
    let mut best = None::<f32>;
    {
        for t in tris {
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-12 { continue; }
            let inv = 1.0 / det;
            let s = sub(from, t[0]);
            let u = dot(s, p) * inv;
            if !(0.0..=1.0).contains(&u) { continue; }
            let q = cross(s, e1);
            let v = dot(d, q) * inv;
            if v < 0.0 || u + v > 1.0 { continue; }
            let tt = dot(e2, q) * inv;
            if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b) { best = Some(tt); }
        }
    }
    best
}

/// Whether any triangle of `o` blocks `from → from + d` — the one-sided Möller–Trumbore test
/// the yes/no segment queries run per triangle (`segment_blocked`, `segment_blocked_static`),
/// with the bullet family's pass drop when `drop_pass`.
fn obj_blocks(g: &Geo, o: &Object, from: V3, d: V3, drop_pass: bool) -> bool { obj_blocks_g(g, o, from, d, drop_pass, false) }

/// `obj_blocks` with an optional glass skip (surface byte 0x10, the `Collide_Update` glass test's
/// byte [M 0x1ea398:216-229]) for the sight-only rays that stand in for the renderer.
fn obj_blocks_g(g: &Geo, o: &Object, from: V3, d: V3, drop_pass: bool, glass: bool) -> bool {
    for k in o.tris.clone() {
        if drop_pass && g.bullet_pass(k) { continue; }
        if glass && g.mats[k] & 0x3f == 0x10 { continue; }
        let t = &g.tris[k];
        let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
        if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
        let p = cross(d, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-12 { continue; }
        let inv = 1.0 / det;
        let s = sub(from, t[0]);
        let u = dot(s, p) * inv;
        if !(0.0..=1.0).contains(&u) { continue; }
        let q = cross(s, e1);
        let v = dot(d, q) * inv;
        if v < 0.0 || u + v > 1.0 { continue; }
        let tt = dot(e2, q) * inv;
        if (0.0..=1.0).contains(&tt) { return true; }
    }
    false
}

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

/// One capsule-vs-triangle contact — the per-triangle body shared by `capsule_push`,
/// `capsule_push_scoped` and the pick-contact queries (`Intersect_CylGeom` 0x109da0's per-triangle
/// loop: the crossing point of the spine with the face plane, the closest triangle point to it,
/// and when that lies on an edge the spine point nearest it; closer than `r` → pushed out along
/// the separation, each push applied before the next triangle). Returns false when the triangle is
/// skipped (AABB, water material, the head-on cull, or no contact within `r`); else applies the
/// push to `a`/`b`, adds it to `total`, and sets the surface flags:
/// - `walkable`: the port's pre-existing "a walkable face (|ny| > 0.7) touched below the bottom
///   end" (the `floor_ny = 1.0` fallback's signal);
/// - `pick`: the game's pick-contact bit (`Intersect_CylGeom` 0x10a72c-0x10a734 sets
///   `HITTEST+0x9c |= 1`, ORed per real contact into the real `+0x9c` by `Collide_Intersect`
///   0x1ebaa8 tail 0x1ec138-0x1ec150, which `Player_FeetOnPoint` 0x194188:176-185 grounds on when
///   nonzero): the bit block's `dot2 < 0` test — `R = copy+0x50 − (bottom + push)` where the
///   `copy+0x50` vector tracks the live bottom endpoint through the pick's DeltaP adds
///   [M `Collide_Intersect` 0x1ebaa8:353-373 — REAL+0x50 += DeltaP per real hit, and the per-hit
///   stack copy takes it fresh], so `R = −push_this_contact` and `dot2 < 0` reads
///   `push·axis > 0` (the axis = normalize(+0x20 top − +0x30 bottom) [M `Player_Collision`
///   0x194df0 case 0/6/3], world-up for an upright capsule). A wall contact's push is horizontal
///   (`push·axis = 0`, not > 0) and a head-bump's is downward, so neither grounds — falling past a
///   wall stays airborne, which the reverted `push != 0` arm got wrong (680's 6 merge failures).
///   The bit block's outer `0.7 < dot1` gate is NOT ported as a hard gate: read as `normal·axis`
///   it would refuse the 0700000c pier ramp (a ~58° face, `normal·axis ≈ 0.53`) that the game's
///   own ride grounds on (the ray tolerance is exceeded at the skin-rest equilibrium on that
///   steep a face, so the pick arm must fire); confirming the gate is an
///   open live check.
/// The game's one-sided cylinder push (`cyl_game_contact`) is the default; `NF_CYL_OLD=1` puts
/// back the pre-2026-11-21 two-sided push with the accumulator-relative arm, for A/B measurement.
fn cyl_game() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("NF_CYL_OLD").is_none())
}

/// The game's per-triangle cylinder push, [M Intersect_CylGeom 0x109da0] read with the
/// closest-point out-argument Ghidra drops: both `ASH_vecutil_Dist2Tri` 0x109770 calls pass
/// `t2 = HITTEST + 0x50` (disasm 0x10a2fc / 0x10a4f0 `addiu t2,s1,0x50`, s1 = the HITTEST
/// copy), and Dist2Tri stores its closest triangle point there (0x109aa0-0x109aa4
/// `bnel t2,zero` / `sqc2 vf3,0(t2)`, vf3 = the chosen vertex/edge/interior point, the return
/// = |vf3 − query|). So the push arm's `v = p − HITTEST+0x50` [M 0x10a53c-0x10a548 `vsub
/// vf3,vf3,vf1`, vf3 = the spine query point sp+0x60, vf1 = 0x50(s1)] is spine point minus the
/// fresh closest point, not a lifetime reference.
/// - query p: the spine/plane crossing clamped to [0,1] when |n·(B−A)| > 0.0002 (raw B−A), else
///   the centroid projected onto the spine; the raw-denominator head-on cull [M :321-322];
/// - Dist2Tri flags 99 (p strictly behind the plane, 0x1097a8-0x1097c4) → skip [M 0x10a33c /
///   0x10a528];
/// - an edge/vertex closest point (flags not 0) re-projects p onto the spine [M 0x10a344-0x10a3e8,
///   no second Dist2Tri on that arm];
/// - push only when `dot(v, n) > 0` and |v| < r, along v̂ by r − |v| (|v| = 0 → the zero vector
///   [M 0x10a5bc]); the spine moves before the next triangle.
/// The winding plane of `t` (unit normal, d = −n·v0): the stand-in where no record exists.
fn winding_plane(t: &[V3; 3]) -> [f32; 4] {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let l = dot(n, n).sqrt();
    if l < 1e-12 { return [0.0, 0.0, 0.0, f32::NAN]; }
    let n = [n[0] / l, n[1] / l, n[2] / l];
    [n[0], n[1], n[2], -dot(n, t[0])]
}

/// The identity matrix a static cel with the `Ident` flag uses (see [`cel_ident`]).
const CEL_IDENT: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Whether a static placement's cel carries the identity flag (cel+0x3c bit 0x8000000), set by
/// `parseentity_fixup_entity` 0x1d00c0: kinds 0x8017/0x8018/0x8019 when the cel's rotation (+0x60)
/// and translation (+0x70) both equal the zero vector, and always for 0xc023/0xc047 [M].
/// `Collide_Intersect` 0x1ebaa8 then tests the stored geometry with no matrix at all.
fn cel_ident(p: &nf_formats::placement::Placement) -> bool {
    match p.flags & 0xffff {
        0xc023 | 0xc047 => true,
        0x8017 | 0x8018 | 0x8019 => p.rotation == [0.0; 3] && p.translation == [0.0; 3],
        _ => false,
    }
}

/// An object-space plane record (n, d) moved into world space by the rigid placement `m` (rows =
/// the basis, row 3 = the translation, the `transform` convention): n' = R·n, d' = d − n'·T.
/// A NaN record (degenerate) stays NaN.
fn plane_world(m: &[[f32; 4]; 4], n: V3, d: f32) -> [f32; 4] {
    let mut o = [0f32; 3];
    for k in 0..3 { for c in 0..3 { o[c] += n[k] * m[k][c]; } }
    [o[0], o[1], o[2], d - (o[0] * m[3][0] + o[1] * m[3][1] + o[2] * m[3][2])]
}

/// `ASH_vecutil_Dist2Tri` 0x109770 [M]: the distance from `p` to triangle `t` against the stored
/// plane `pl`, the closest point, and the region flags.
/// - s = n·p + d (n raw, |n| ≈ 1 from the s16·2⁻¹⁴ record); s < 0 → flags 99, returns s.
/// - edge k (k = 0, 1, 2) runs v[k−1] → v[k]; `(p − v[k])·(e × n) > 0` sets bit k (the VU
///   `vopmula`/`vopmsub` pair = e × n). The loop stops once the flags reach 2 after an edge
///   (the `do … while (k + 1 < 3 && flags < 2)` exit), so edge 2 is tested only when the first
///   two left flags 0 or 1.
/// - flags 0: q = p − n·s (the projection on the STORED plane); 1: closest on v0→v2; 2: closest
///   on v1→v0 (t > 1 falls through to v0); 3: v0; 4: closest on v2→v1 (t > 1 falls through to
///   v1); 5: v2. Each segment arm clamps t < 0 to its start, |e|² ≤ 1e-20 → its start.
/// - returns |q − p|.
fn game_dist2tri(p: V3, t: &[V3; 3], pl: [f32; 4]) -> (f32, V3, u16) {
    let n = [pl[0], pl[1], pl[2]];
    let s = pf::add(vdot(n, p), pl[3]);
    if s < 0.0 { return (s, p, 99); }
    let mut flags: u16 = 0;
    for k in 0..3 {
        let e = vsub(t[k], t[(k + 2) % 3]);
        let c = vcross(e, n);
        if vdot(vsub(p, t[k]), c) > 0.0 { flags |= 1 << k; }
        if k < 2 && flags >= 2 { break; }
    }
    let seg = |from: V3, to: V3, past: V3| -> V3 {
        let e = vsub(to, from);
        let l2 = vdot(e, e);
        if l2.abs() <= 1e-20 { return from; }
        let u = pf::div(vdot(e, vsub(p, from)), l2);
        if u > 1.0 { past } else if u < 0.0 { from } else { vadd(from, vscale(e, u)) }
    };
    let q = match flags {
        1 => seg(t[0], t[2], t[2]),
        2 => seg(t[1], t[0], t[0]),
        3 => t[0],
        4 => seg(t[2], t[1], t[1]),
        5 => t[2],
        6 => t[1],
        _ => vadd(p, vscale(n, -s)),
    };
    let v = vsub(q, p);
    (pf::sqrt(vdot(v, v)), q, flags)
}

/// The game's per-triangle cylinder push, [M Intersect_CylGeom 0x109da0] read with the
/// closest-point out-argument Ghidra drops: both `ASH_vecutil_Dist2Tri` 0x109770 calls pass
/// `t2 = HITTEST + 0x50` (disasm 0x10a2fc / 0x10a4f0 `addiu t2,s1,0x50`, s1 = the HITTEST
/// copy), and Dist2Tri stores its closest triangle point there (0x109aa0-0x109aa4
/// `bnel t2,zero` / `sqc2 vf3,0(t2)`). So the push arm's `v = p − HITTEST+0x50` [M
/// 0x10a53c-0x10a548] is spine point minus the fresh closest point.
/// - the plane is the triangle's STORED record `pl` (n raw, d), never the winding: the head-on
///   denominator n·(B − A) (:290-302), the crossing fraction −(n·A + d)/denom (:303-320), the
///   behind test and the interior projection inside Dist2Tri (`game_dist2tri`), and the
///   `dot(v, n) > 0` gate (:422-431) all read it. [L 07000006, Bond held north into the post at
///   (36.0, 46.2): he rests at z −62.6835, the record plane (n.z −0.99994, d −62.1297) plus
///   0.55; the vertices' own plane gives −62.6792.]
/// - query p: the spine/plane crossing clamped to [0,1] when |denom| > 0.0002, else the centroid
///   projected onto the spine; the raw-denominator head-on cull [M :321-322];
/// - Dist2Tri flags 99 → skip [M 0x10a33c / 0x10a528]; flags not 0 (an edge or vertex point)
///   re-project p onto the spine on the crossing arm [M 0x10a344-0x10a3e8];
/// - `nopush`: the node's HITDATA+0x51 bit 2 (cel+0x94 / obj+0xF0 bit 0x40, `Collide_Intersect`
///   0x1ebaa8 disasm 0x1ebaec-0x1ebb04) routes the contact past the push arm [M 0x10a530-0x10a538
///   `andi v0,v0,6` / `bnez → 0x10a738`]: the hit is recorded, nothing moves.
/// - push only when `dot(v, n) > 0` and |v| < r, along v̂ by r − |v| (|v| = 0 → the zero vector
///   [M 0x10a5bc]); the spine moves before the next triangle.
#[allow(clippy::too_many_arguments)]
fn cyl_game_contact(t: &[V3; 3], pl: [f32; 4], a: &mut V3, b: &mut V3, r: f32, total: &mut V3, walkable: &mut bool, pick: &mut bool, nopush: bool) -> bool {
    let n = [pl[0], pl[1], pl[2]];
    let ab = vsub(*b, *a);
    let denom = vdot(n, ab);
    let (p, dist, q, flags) = if denom.abs() > 0.0002 {
        let s = pf::add(vdot(n, *a), pl[3]);
        let f = pf::div(-s, denom);
        let f = if f >= 0.0 { if f <= 1.0 { f } else { 1.0 } } else { 0.0 };
        if (denom > 0.999 && f > 0.5) || (denom < -0.999 && f < 0.5) { return false; }
        let p0 = vadd(*a, vscale(ab, f));
        let (dist, q, flags) = game_dist2tri(p0, t, pl);
        let p = if flags != 0 && flags != 99 { vu_closest_on_segment(*a, *b, q) } else { p0 };
        (p, dist, q, flags)
    } else {
        let c = [0, 1, 2].map(|k| pf::mul(pf::fadd(pf::fadd(t[0][k], t[1][k]), t[2][k]), 0.333_333_34));
        let p = vu_closest_on_segment(*a, *b, c);
        let (dist, q, flags) = game_dist2tri(p, t, pl);
        (p, dist, q, flags)
    };
    if !(dist >= 0.0) || flags == 99 || nopush { return false; }
    let v = vsub(p, q);
    if vdot(v, n) <= 0.0 { return false; }
    let dist = pf::sqrt(vdot(v, v));
    if dist >= r { return false; }
    // v̂ = v·(1/|v|) (the FPU reciprocal, then the VU scale), the magnitude r − |v| (FPU sub) [M
    // 0x109da0:436-456; asm 0x10a590 sqrt.s, 0x10a5a4 div.s, 0x10a5d8 sub.s], in the rounding of
    // the `pf` module above.
    let push = if dist > 0.0 { vscale(vscale(v, pf::div(1.0, dist)), pf::fsub(r, dist)) } else { [0.0; 3] };
    if caps_log() {
        eprintln!("[cap] GAME cent=({:.3},{:.3},{:.3}) q=({:.4},{:.4},{:.4}) p=({:.4},{:.4},{:.4}) d={dist:.4} push=({:.4},{:.4},{:.4}) n=({:.3},{:.3},{:.3}) flags={flags}",
            (t[0][0]+t[1][0]+t[2][0])/3.0, (t[0][1]+t[1][1]+t[2][1])/3.0, (t[0][2]+t[1][2]+t[2][2])/3.0,
            q[0], q[1], q[2], p[0], p[1], p[2], push[0], push[1], push[2], n[0], n[1], n[2]);
    }
    *a = vadd(*a, push);
    *b = vadd(*b, push);
    *total = vadd(*total, push);
    if n[1] > 0.7 && q[1] < b[1] { *walkable = true; }
    if n[1] > 0.7 { *pick = true; }
    true
}

/// The VU0 vector ops the cylinder test runs, each lane rounded toward zero (ps2float): the
/// lane-wise add/sub/scale and the `vmul` + two `vaddbc` dot ((x + y) + z).
fn vadd(a: V3, b: V3) -> V3 { [pf::add(a[0], b[0]), pf::add(a[1], b[1]), pf::add(a[2], b[2])] }
fn vsub(a: V3, b: V3) -> V3 { [pf::sub(a[0], b[0]), pf::sub(a[1], b[1]), pf::sub(a[2], b[2])] }
fn vscale(a: V3, s: f32) -> V3 { [pf::mul(a[0], s), pf::mul(a[1], s), pf::mul(a[2], s)] }
fn vdot(a: V3, b: V3) -> f32 { pf::add(pf::add(pf::mul(a[0], b[0]), pf::mul(a[1], b[1])), pf::mul(a[2], b[2])) }
/// `cross(e, n)` as the `vopmula`/`vopmsub` pair computes it.
fn vcross(a: V3, b: V3) -> V3 {
    [pf::sub(pf::mul(a[1], b[2]), pf::mul(a[2], b[1])), pf::sub(pf::mul(a[2], b[0]), pf::mul(a[0], b[2])), pf::sub(pf::mul(a[0], b[1]), pf::mul(a[1], b[0]))]
}
/// The spine re-projection [M 0x109da0:333-360]: t = (q − A)·(B − A) / |B − A|², |B − A|² ≤ 1e-20
/// → A, t > 1 → B, t < 0 → A.
fn vu_closest_on_segment(a: V3, b: V3, q: V3) -> V3 {
    let e = vsub(b, a);
    let l2 = vdot(e, e);
    if !(l2.abs() > 1e-20) { return a; }
    let u = pf::div(vdot(e, vsub(q, a)), l2);
    if u > 1.0 { b } else if u < 0.0 { a } else { vadd(a, vscale(e, u)) }
}

#[allow(clippy::too_many_arguments)]
fn capsule_tri_contact(t: &[V3; 3], mat: u8, a: &mut V3, b: &mut V3, r: f32, grow: f32, total: &mut V3, walkable: &mut bool, pick: &mut bool, top_guard: bool, walk_flat_hold: bool, ref_v: V3) -> bool {
    capsule_tri_contact_p(t, mat, a, b, r, grow, total, walkable, pick, top_guard, walk_flat_hold, ref_v, None, false)
}

#[allow(clippy::too_many_arguments)]
fn capsule_tri_contact_p(t: &[V3; 3], mat: u8, a: &mut V3, b: &mut V3, r: f32, grow: f32, total: &mut V3, walkable: &mut bool, pick: &mut bool, top_guard: bool, walk_flat_hold: bool, ref_v: V3, plane: Option<[f32; 4]>, nopush: bool) -> bool {
    let tl = [0, 1, 2].map(|k| t[0][k].min(t[1][k]).min(t[2][k]));
    let th = [0, 1, 2].map(|k| t[0][k].max(t[1][k]).max(t[2][k]));
    let (sl, sh) = ([0, 1, 2].map(|k| a[k].min(b[k]) - grow), [0, 1, 2].map(|k| a[k].max(b[k]) + grow));
    if (0..3).any(|k| th[k] < sl[k] || tl[k] > sh[k]) { return false; }
    // Water surfaces never collide the player (the cel scoping — see capsule_push).
    if mat & 0x3f == 0xE { return false; }
    // NO mat-0x40 (glass) skip here. The body query never filter-rejects glass:
    // [M Collide_Filter 0x1ed888:7-9] rejects `(surf & 0x40) && (flags & 0x800)` — but the flags
    // word is HITTEST+0x98, and Player_Collision 0x194df0:88 writes it to **0** for every
    // substate (only substate 15 zipline writes 0x1c0, :382 — no 0x800 bit either). The 0x800
    // words at :205/:229/:257/:282 land in HITTEST+**0x94** = the SHAPE word (0x800 = cylinder,
    // read by Collide_Update 0x1ea398:78 and the Collide_Intersect 0x1ebaa8:181-296 dispatch),
    // not the filter flags. [L ee_start_05.bin BL 0x16cf0f0 (ground HITTEST 0x16cf830 ✓
    // docs/fields/obj-tag-player.md:52): +0x94 = 0x0800, +0x98 = 0x0000, +0x9a = 0x0000 —
    // the body query carries no 0x800 and its +0x9a gate bit 0x10 is clear, so
    // Intersect_CylGeom 0x109da0:533-540 never even calls the filter for the walk. Ray queries
    // carry the masks instead: the feet ray passes 0xc [M Player_FeetOnPoint 0x194188:100] whose
    // bit 0x8 rejects glass/0x80-surfs via the filter's HITDATA+0x51-or-surf 0x40/0x80 path, and
    // the bullet/sensor rays pass 0x800-family masks (the segment paths below). Glass is
    // therefore BODY-SOLID (the 0700001b boundary wall [L walkreal_0700001b_live] stops the
    // float); the 0c skylight-lantern panes' [L 2026-10-26] walk-through needs a different
    // mechanism than this per-triangle reject (the hatch-3 blanket skip broke six walkreal/npc
    // tests — reverted; see docs/reports/level-0c-display-hatch-4.md).
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let nl = dot(n, n).sqrt();
    if nl < 1e-12 { return false; }
    let n = [n[0] / nl, n[1] / nl, n[2] / nl];
    // The game's head-on cull [M Intersect_CylGeom 0x109da0:302-322, inside the |n·d| > 0.0002
    // branch]: the 0.999 compare is unit-scale, and the spine is NORMALIZED before the triangle
    // loop [M the Vec_Normalise 0x1e3000 call at 0x109f74, immediately before the per-box walk;
    // on the raw walk spine |d| = 0.7597 [L ee_start_05 BL 0x16cf0f0: HITTEST+0x30 − +0x20 =
    // −0.7597198] a raw-dot 0.999 threshold is unreachable — and the raw reading is refuted on
    // the real path: with it the walk cannot descend the 07000001 stairwell (exit_aim_01_live:
    // Bond floats at the stairwell head, the step behind/above pushing him down, grounded=false
    // oscillation — the game obviously walks stairs). Direction: the normalized vector points
    // DOWN (B − A; the UP normalisation feeds the walkable/pick gate at :473, and an UP cull dot
    // would cull the floor underfoot), f is the plane-crossing fraction along the raw B − A from
    // A = param_1[2] (clamped :310-320; scale-invariant), and the face is skipped when
    // (n·d̂ > 0.999 ∧ f > 0.5) ∨ (n·d̂ < −0.999 ∧ f < 0.5) (:321-322). The port's `a`/`b` ARE the
    // game's A/B in that order: walk A = HITTEST+0x20 = BLData+0x760 = pos + up·0.275 (the TOP),
    // B = HITTEST+0x30 = BLData+0x770 = pos + up·(0.55 − cc) [M Player_Collision 0x194df0 disasm
    // 0x195444/0x195464], climb A = pos+up·0.55, B = pos+up·(0.275−cc) [M 0x194df0 case 0/6,
    // |d| = 1.3097183] — f means the game's fraction from the top end. The cull therefore lives
    // for faces within ~2.6° of horizontal (|n·ŷ| > 0.999): a step behind/above (f = 0 < 0.5) is
    // skipped — stairs descend; a floor crossed in the spine's TOP half (f < 0.5) is jumped
    // through from below; the same face crossed in the BOTTOM half (f > 0.5) is solid. Faces the
    // old |n·y| > 0.7 + top-end-side rule culled in the 0.70-0.763 band (≈45-77° slopes above the
    // capsule) are TESTED here, exactly as the game tests them.
    if cyl_game() {
        let pl = match plane { Some(p) if !p[3].is_nan() => p, _ => [n[0], n[1], n[2], -dot(n, t[0])] };
        return cyl_game_contact(t, pl, a, b, r, total, walkable, pick, nopush);
    }
    // The previous one-sided rule stays in force until the game's cull is on (HEAD_ON_CULL_ON).
    if !HEAD_ON_CULL_ON && n[1].abs() > 0.7 && dot(n, sub(*a, t[0])) < 0.0 { return false; }
    let ab = sub(*b, *a);
    let denom = dot(n, ab);
    let mut f = 0.0f32;
    if denom.abs() > 0.0002 {
        f = (-(dot(n, sub(*a, t[0]))) / denom).clamp(0.0, 1.0);
        let ab_len = dot(ab, ab).sqrt();
        if ab_len > 1e-6 {
            let nd = denom / ab_len;
            if HEAD_ON_CULL_ON && ((nd > 0.999 && f < 0.5) || (nd < -0.999 && f > 0.5)) {
                if caps_log() {
                    eprintln!("[cap] CULL cent=({:.3},{:.3},{:.3}) n=({:.3},{:.3},{:.3}) nd={nd:.4} f={f:.3} a=({:.3},{:.3},{:.3})",
                        (t[0][0]+t[1][0]+t[2][0])/3.0, (t[0][1]+t[1][1]+t[2][1])/3.0, (t[0][2]+t[1][2]+t[2][2])/3.0, n[0], n[1], n[2], a[0], a[1], a[2]);
                }
                return false;
            }
        }
    }
    let mut p = if denom.abs() > 0.0002 {
        [a[0] + ab[0] * f, a[1] + ab[1] * f, a[2] + ab[2] * f]
    } else {
        let c = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        closest_on_segment(*a, *b, c)
    };
    // Delta 2 — HELD BACK, env-gated (see the CAPS_D2 doc above): Dist2Tri's flags-99 arm on
    // the first query [M 0x109770 — the signed plane distance `dot(p, plane) + w < 0` returns
    // flags 99 with the out-pointer NEVER written; the caller skips it outright at 0x10a33c
    // `beq v1,v0(99)` → 0x10a508]: the query strictly behind the face plane never pushes.
    if *CAPS_D2.get_or_init(|| std::env::var("NF_CAPS_D2").is_ok()) && dot(sub(p, t[0]), n) < 0.0 {
        return false;
    }
    // Dedicated blocker meshes (`Geo::body_mat` 0xC0) take that rule now: they are one-way panes.
    // 0700000c's `ventblocker_01` faces south, so the crawl out of the display vent passes it from
    // the north and the hall side is shut; the disc's portal #212-#285 sits in the same opening.
    if mat == 0xC0 && dot(sub(p, t[0]), n) < 0.0 { return false; }
    let (q, on_edge) = closest_on_triangle(p, t);
    // level-0a-band-settle-6-c: the settle-6-b Delta 3 (the on-edge second query, the tail's
    // Q = Q2 [M 0x10a344-0x10a4fc] with the caller's flags-99 gate on the re-run
    // [M 0x10a510/0x10a528]) is REVERTED along with D1/D4/D5 — measured alone it still breaks
    // the teleport-settle class: the re-run's q = closest_on_triangle(p2) changes the edge
    // contact's v = p2 − q by ~2e-4 (the 07000015 walkway's tick-1 north-wall edge push x
    // −0.0005 vs master's −0.0003), which diverts the settle into the sloped-skirt wedge whose
    // repeated v̂ pushes climb the spine bottom to r above the floor (interactables_07000015
    // the_dead_ladder y 41.315 vs the walkway ~40.35; 8/12 tests in that file). Master's
    // through-push out of the wedge keeps every y-settle reachable. The 01-plate-walk need the
    // bisect proved (the second Dist2Tri call's flags-99 gate) is REAL [M] but cannot land on
    // the substitute tail without the walk's vertical coming from the game's own feet-band
    // mechanism — see docs/reports/level-0a-band-settle-6-c.md for the live-check list.
    if on_edge { p = closest_on_segment(*a, *b, q); }
    // The game's push-tail guard [M Intersect_CylGeom 0x109da0 push tail: `v = q − A`,
    // `if (0.0 < dot(v, B − A))` gates the whole `dist < r` push]: a triangle whose closest
    // point lies at/beyond the capsule's TOP end A never pushes. Without it the real-capsule
    // math pushes THROUGH thin slabs (the 02 hut deck's SW fin wedge [L probe_swim_pocket
    // PUSHDBG]). The horizontal faces ride the game's SEPARATE unguarded head-on path
    // [M the `0.7 < |dot(n, axis)|` re-push block after the guarded push], so the guard keys on
    // the oblique/vertical faces only; the SWIM path passes it (top_guard) and the walk/NPC
    // paths keep the unguarded through-push (escort_follow_07000001_live regressed with it on).
    if top_guard && n[1].abs() <= 0.7 && dot(sub(q, *a), sub(*b, *a)) <= 0.0 { return false; }
    let v = sub(p, q);
    let dist = dot(v, v).sqrt();
    // level-0a-band-settle-6-c RESTRICTION: the settle-6-b "always-on" dot gate (dot(v, n) <= 0
    // skip, [M 0x10a568]) is REVERTED here. The full suite broke 21 tests across many levels with
    // it (Bond settles ~1 unit high — the teleport-settle climbs the spine bottom to r above the
    // floor: interactables_07000015 y 41.315 vs the walkway ~40.35). Repro: with the gate, the
    // behind-plane face at the walkway's north wall goes inert (per the game's flags-99 rule
    // [M 0x109770 + 0x10a33c]) but the sloped skirt faces then push the spine up (dir = v̂,
    // mag = r − |v|, repeatedly) to the r-equilibrium; on master the same behind-plane contact
    // pushes THROUGH (out of the wedge) and every y-settle interaction stays reachable. The
    // always-on reading over-applies: in the decompile the dot test sits inside the accumulator-
    // relative arm (v = hitpoint − HITTEST+0x50 [M 0x109da0:421-431]) whose |v| < radius gate
    // near-never passes on a walked line [L ee_snapshot drift ≈15 m], so the game's tail does not
    // carry the always-on v̂-push this encoding gave it. See the D3-revert comment below for the
    // measured D3-alone result.
    if dist >= r { return false; }
    // Scratch gate (level-0a-office-hatch-9, NF_CAPS_GATE=1): the game's push tail requires
    // `0 < dot(q − ref, n)` [M Intersect_CylGeom 0x109da0:431 — v = hitpoint − HITTEST+0x50,
    // the dot against the face plane, the whole push inside the `>0` arm] AND `|q − ref| < radius`
    // [M 0x109da0:447], the push dir/mag `(q − ref)/|q − ref|·(radius − |q − ref|)`. hatch-10
    // settled HITTEST+0x50 as the lifetime push accumulator [L ee_snapshot: drift ≈15 m from the
    // owner] — NOT the spine bottom probed here; with the true ref the tail near-never fires on a
    // walked line, so the game's z 16.29 glide needs no gate (nothing pushes there at all) and the
    // port's wall-stop must come from a mechanism not yet identified. This ref=bottom probe stays
    // OFF: with it the corner crossed but the exit-y missed both ways (1.0655 / 1.2142 vs the
    // game's 1.120 [L fresh boot]) and the glide walk floated ungrounded (hatch-9's measurements).
    let gate_on = CAPS_GATE.get_or_init(|| std::env::var("NF_CAPS_GATE").is_ok());
    if *gate_on && n[1] <= 0.7 && dot(sub(q, *b), n) <= 0.0 { return false; }
    // level-0a-band-settle-6-c RESTRICTION (the Delta 1 + Delta 5 revert): the settle-6-b
    // re-encoding (dir = v̂ always; |v| == 0 → the zero quad [M 0x10a5bc `sq v0,0(sp)`]; the
    // settle-3 radial arm removed) is REVERTED to the settle-3 merged shape — the radial arm
    // (ref = HITTEST+0x50, the [L] boot-(0,0,0) lifetime push total, the only writer the add-back
    // 0x1ebaa8:353-373 [M]) behind its own |v| < radius + dot(v, n) > 0 gates, and the |v| == 0
    // spine-dir fallback. Master's shape was green on every level; the always-on v̂ tail lifted
    // the walk's vertical settle ~1 unit off the floor in 21 tests (the repro above). The tail's
    // [M 0x10a53c-0x10a61c] operand decode stays an open question for the live-check round.
    let spine_dir = if dist > 1e-6 { [v[0] / dist, v[1] / dist, v[2] / dist] } else if dot(n, sub(*a, q)) >= 0.0 { n } else { [-n[0], -n[1], -n[2]] };
    let vr = sub(q, ref_v);
    let dist_r = dot(vr, vr).sqrt();
    let (dir, mag, radial) = if dist_r > 1e-6 && dist_r < r && dot(vr, n) > 0.0 {
        ([vr[0] / dist_r, vr[1] / dist_r, vr[2] / dist_r], r - dist_r, true)
    } else {
        (spine_dir, r - dist, false)
    };
    // level-14-landing-float: the failed-ref UP-FACING hold — the walk path drops the [S] spine
    // fallback's displacement for a flat up-facing face UNDER the capsule (q below the spine
    // bottom). The game's push tail is [M Intersect_CylGeom 0x109da0:431-447] the radial arm
    // alone: `0 < dot(q − HITTEST+0x50, n)` AND `|q − HITTEST+0x50| < radius`, ref = the
    // lifetime DeltaP accumulator [M Collide_Intersect 0x1ebaa8:353-373; L ee_start_* boots
    // (0,0,0); L ee_snapshot drifts ~15 m from the owner] — for a face under the capsule
    // dot(q − ref, n) is the q-vs-ref height difference against an UP normal and the tail does
    // not push (the same gates the port's radial arm replicates — when the radial arm fails, the
    // game's tail gives NONE; there is no fallback in the decompile). The port's [S] spine
    // fallback (dir = v̂ = p − q ≈ +Y, mag = r − dist) is what holds a falling capsule at the
    // r-equilibrium above such a face FOREVER: probe14_pocket_settle measured the 1.72-landing
    // hover — Bond parked at (33.9712, 0.6500, 30.9501) grounded=false for 240 quiet ticks with
    // the fallback push (0, +0.0027, 0) every tick (d 0.5473, r 0.55) off the flat y≈0 floor
    // (n = (0,1,0), cent (34.320, 0.000, 32.067)), the band failing by dy 0.65 > cc + 0.1. The
    // walk keeps the CONTACT (walkable/pick below — the feet band grounds on the real floor
    // once the fall completes) and keeps the SLOPED/wall fallbacks (n[1] ≤ 0.7: the 07000015
    // settle-escape through-push the settle-6-c revert protects) and keeps the radial arm
    // wherever its gates pass (that IS the game's tail). Scope: the Bond walk query only
    // (walk_flat_hold) — the climb, the pick-contact and the rigid-body queries keep master
    // behaviour.
    // The scope is the QUIET-DITHER regime only (level-14-landing-float): the fallback's mag at
    // the hover equilibrium is r − dist ≈ 0.0027 (the tick's re-accumulated fall — probe14_
    // pocket_settle), while the same fallback class at real work — the jump arcs' band lift, the
    // landing cushions, the stair-edge rolls — fires at large mag (the arc dips deep into the
    // r-shell). mag < 0.02 skips only the hold that never does work: the capsule sinks the last
    // ~0.02 into the band (dy ≤ cc + 0.1 grounds) before the push would matter. Measured: the
    // 07000014 stairwell pit-band jump (a big-mag lift the walks depend on) is preserved; the
    // pocket rest grounds (hist 0xf) where the flat-only skip without the mag gate also broke
    // the stairwell approach.
    let flat_hold = walk_flat_hold && !radial && n[1] > 0.7 && q[1] < b[1] && mag < 0.02;
    let push = if flat_hold { [0f32; 3] } else { [dir[0] * mag, dir[1] * mag, dir[2] * mag] };
    if flat_hold && caps_log() {
        eprintln!("[cap] HOLD-SKIP cent=({:.3},{:.3},{:.3}) q=({:.3},{:.3},{:.3}) d={dist:.4} n=({:.3},{:.3},{:.3}) b=({:.3},{:.3},{:.3})",
            (t[0][0]+t[1][0]+t[2][0])/3.0, (t[0][1]+t[1][1]+t[2][1])/3.0, (t[0][2]+t[1][2]+t[2][2])/3.0,
            q[0], q[1], q[2], n[0], n[1], n[2], b[0], b[1], b[2]);
    }
    if caps_log() {
        eprintln!("[cap] PUSH cent=({:.3},{:.3},{:.3}) q=({:.3},{:.3},{:.3}) p=({:.3},{:.3},{:.3}) d={dist:.4} push=({:.4},{:.4},{:.4}) n=({:.3},{:.3},{:.3}) edge={on_edge} a=({:.3},{:.3},{:.3}) b=({:.3},{:.3},{:.3})",
            (t[0][0]+t[1][0]+t[2][0])/3.0, (t[0][1]+t[1][1]+t[2][1])/3.0, (t[0][2]+t[1][2]+t[2][2])/3.0,
            q[0], q[1], q[2], p[0], p[1], p[2], push[0], push[1], push[2], n[0], n[1], n[2], a[0], a[1], a[2], b[0], b[1], b[2]);
    }
    // The below-B displacement kill (level-0a-band-settle-2, re-landing band-settle's
    // experiment (a)): a contact whose closest point q sits well BELOW the capsule bottom B
    // loses its displacement but keeps the grounding signals. The game's own per-face gate is
    // `0 < dot(q − ref, n)` [M Intersect_CylGeom 0x109da0:421-431 — the whole push inside the
    // `>0` arm, ref = HITTEST+0x50], which for a walked-floor contact (q under the capsule,
    // ref above it) never pushes — the game's floor ride is the feet band alone [M
    // Player_FeetOnPoint 0x194188:106] and the walked dy itself carries the climb [L band-settle
    // finding 1: the game's walked dy grows over the flat slab]. The real ref is the lifetime
    // DeltaP accumulator [M 0x1ebaa8:353-373 the only writer; L ee_start boots (0,0,0)], whose
    // live walked value cannot be pinned statically — the ref≈B reading here is the port choice
    // …gated OFF by default (NF_WALK_KILL=1 to measure): with the kill on, 05 walks 8/8 green
    // and the 0a corner crosses (870 ticks, was a permanent wedge), but 01's
    // walk_from_the_spawn_to_the_exit_with_the_contact fails (the AND-touch never fires — the
    // contact's plate approach shifts) — the keep-01/05-green constraint wins until
    // that walk is re-verified. The ref≈B reading is the port choice [S] unverified, measured
    // against the walkreal battery. The walked floor sits 0.604 below B
    // (dy 1.0891 [L] − 0.4847 [M 0x194df0's B arm]) — the 0.5 carve-out keeps every shallower
    // contact (the stair/step edges the 01/05 climbs ride) pushing.
    let deep_below = *WALK_KILL.get_or_init(|| std::env::var("NF_WALK_KILL").is_ok())
        && q[1] < b[1] - 0.5;
    if !deep_below {
        for k in 0..3 { a[k] += push[k]; b[k] += push[k]; total[k] += push[k]; }
    }
    // The walkable gate is the game's dot1 [M Intersect_CylGeom 0x109da0 disasm 0x10a650-0x10a674:
    // `dot(face normal, axis) > 0.7` — the axis runs B→A (up), so UP-facing faces only; the old
    // `.abs()` let CEILING/underside faces ground the walk (level-14-full-walk-2: the mouths' hood
    // underside at 07000014 y ~3.5 froze the release fall 1.1 above the lane — a contact the
    // game's gate never sets walkable). Same sign discipline as the pick bit below.
    if n[1] > 0.7 && q[1] < b[1] { *walkable = true; }
    // The pick bit's dot1 gate [M Intersect_CylGeom 0x109da0 disasm 0x10a650-0x10a674: the bit
    // block requires `dot(face normal, capsule axis) > 0.7` — up-facing faces only; a wall's
    // horizontal normal and a ceiling's down normal never set the bit]. The dot2 gate
    // (`+0x50 − (B + push)` — 0x10a66c-0x10a6a0) is pass-global, not per-contact: HITTEST+0x50
    // is the lifetime push accumulator and the tick's pushes cancel between its operands, so
    // the queries apply it once as `pick_ref_y < b_pre_y` (see capsule_pick_contact_scoped).
    if n[1] > 0.7 { *pick = true; }
    true
}

/// The move-clip contact — `NF_WALK_CLIP=1`'s walk model (the walk-move-clip task's experiment;
/// default OFF, measured against the whole walkreal battery before anything lands). Per triangle
/// the game's contact test [M `Intersect_CylGeom` 0x109da0: the per-triangle plane-crossing query
/// point f clamped 0..1, the closest triangle point, the `dist < r` contact gate] with the radial
/// push tail left DEAD — its reference HITTEST+0x50 is the lifetime DeltaP accumulator [M
/// `Collide_Intersect` 0x1ebaa8:353-373; [L] ee_start_* boots (0,0,0), ee_snapshot drifts ~15 m
/// from the owner] so the tail never fires on a walked line — and the tick's move CLIPPED at the
/// contact instead of pushing out. Port choices ([S] unverified, this flag is the measurement):
/// - the clip retracts the tick's move so the closest spine point lands ON the contact face's
///   plane (the spine-plane rest — the game's own glide rest holds the spine ~0.011 inside the
///   wall plane [L fresh boot, the 16.29 line]; no radius skin);
/// - only face-interior contacts clip: an edge or a side overlap never displaces (the game walks
///   through the door[19] slab poke and the 0.88 funnel pinch the stand-ins pin — the dead tail);
/// - the head-on cull runs with the GAME's own pairing [M 0x109da0:321-322 — skip when
///   (n·d̂ > 0.999 ∧ f > 0.5) ∨ (n·d̂ < −0.999 ∧ f < 0.5); `capsule_tri_contact`'s
///   HEAD_ON_CULL_ON copy has the arms flipped and stays off], so stair descents skip the step
///   behind/above (f = 0 < 0.5 on a down spine) and a floor crossed in the spine's TOP half
///   (f < 0.5) is jumped through from below — the walked settle's climb; the BOTTOM half is
///   solid and clips (the landing).
/// Returns true when this triangle clipped the move (a/b already pulled back along `move_v`);
/// `walkable`/`pick` keep `capsule_tri_contact`'s contact signals.
#[allow(clippy::too_many_arguments)]
fn capsule_tri_clip(t: &[V3; 3], mat: u8, a: &mut V3, b: &mut V3, r: f32, grow: f32, move_v: V3, walkable: &mut bool, pick: &mut bool, top_guard: bool) -> bool {
    let tl = [0, 1, 2].map(|k| t[0][k].min(t[1][k]).min(t[2][k]));
    let th = [0, 1, 2].map(|k| t[0][k].max(t[1][k]).max(t[2][k]));
    let (sl, sh) = ([0, 1, 2].map(|k| a[k].min(b[k]) - grow), [0, 1, 2].map(|k| a[k].max(b[k]) + grow));
    if (0..3).any(|k| th[k] < sl[k] || tl[k] > sh[k]) { return false; }
    // Water surfaces never collide the player (the cel scoping — see capsule_push).
    if mat & 0x3f == 0xE { return false; }
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let nl = dot(n, n).sqrt();
    if nl < 1e-12 { return false; }
    let n = [n[0] / nl, n[1] / nl, n[2] / nl];
    // The port's one-sided floor rule (the same skip set as the push — see capsule_tri_contact).
    if n[1].abs() > 0.7 && dot(n, sub(*a, t[0])) < 0.0 { return false; }
    let ab = sub(*b, *a);
    let denom = dot(n, ab);
    let mut f = 0.0f32;
    if denom.abs() > 0.0002 {
        f = (-(dot(n, sub(*a, t[0]))) / denom).clamp(0.0, 1.0);
        let ab_len = dot(ab, ab).sqrt();
        if ab_len > 1e-6 {
            let nd = denom / ab_len;
            // The game's own head-on pairing [M 0x109da0:321-322].
            if (nd > 0.999 && f > 0.5) || (nd < -0.999 && f < 0.5) { return false; }
        }
    }
    let mut p = if denom.abs() > 0.0002 {
        [a[0] + ab[0] * f, a[1] + ab[1] * f, a[2] + ab[2] * f]
    } else {
        let c = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        closest_on_segment(*a, *b, c)
    };
    let (q, on_edge) = closest_on_triangle(p, t);
    if on_edge { p = closest_on_segment(*a, *b, q); }
    let v = sub(p, q);
    let dist = dot(v, v).sqrt();
    if dist >= r { return false; }
    if top_guard && n[1].abs() <= 0.7 && dot(sub(q, *a), sub(*b, *a)) <= 0.0 { return false; }
    // The contact signals (capsule_tri_contact's rules — see the walkable/pick docs there).
    if n[1] > 0.7 && q[1] < b[1] { *walkable = true; }
    if n[1] > 0.7 { *pick = true; }
    // THE CLIP: a face-interior contact whose face the move pushes INTO retracts the tick's move
    // to the face plane. d(t) = d0 + t·dot(n, move_v) from the closest spine point p; the move
    // fraction kept is t* = −d0/dot(n, move_v) ∈ [0, 1). Each clip applies before the next
    // triangle (the game's shifted-segment per-triangle flow [M 0x109da0's A/B += push]).
    if on_edge { return false; }
    let md = dot(n, move_v);
    if md > -1e-9 { return false; } // the move does not push into the face
    let d0 = dot(n, sub(p, t[0]));
    let s = (-d0 / md).clamp(0.0, 1.0);
    if s >= 1.0 { return false; }
    let dl = [move_v[0] * (s - 1.0), move_v[1] * (s - 1.0), move_v[2] * (s - 1.0)];
    for k in 0..3 { a[k] += dl[k]; b[k] += dl[k]; }
    true
}

/// The segment's AABB.
fn box_of(from: V3, to: V3) -> (V3, V3) {
    ([from[0].min(to[0]), from[1].min(to[1]), from[2].min(to[2])], [from[0].max(to[0]), from[1].max(to[1]), from[2].max(to[2])])
}

/// Whether the segment `from → to` crosses the triangle `t` (Möller–Trumbore, t in [0, 1]).
/// TWO-SIDED — the portal crossing's semantics; do not "fix" onto the ray walks' one-sided rule.
/// The fraction along `from → to` where the segment crosses the triangle from its front, the
/// world traces' own rule [M 0x10a8c8:168 — the back face is no contact].
pub fn seg_tri_t(from: V3, to: V3, t: &[V3; 3]) -> Option<f32> {
    let d = sub(to, from);
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    if dot(cross(e1, e2), d) >= 0.0 { return None; }
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 { return None; }
    let inv = 1.0 / det;
    let s = sub(from, t[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 { return None; }
    let tt = dot(e2, q) * inv;
    (0.0..=1.0).contains(&tt).then_some(tt)
}

fn seg_tri_hit(from: V3, to: V3, t: &[V3; 3]) -> bool {
    let d = sub(to, from);
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 { return false; }
    let inv = 1.0 / det;
    let s = sub(from, t[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) { return false; }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 { return false; }
    let tt = dot(e2, q) * inv;
    (0.0..=1.0).contains(&tt)
}

/// The ray-triangle fraction for the bullet walks (Möller–Trumbore, ONE-SIDED like every game ray
/// test [M Intersect_RayGeom 0x10a8c8:168: `n·dir >= 0` skips the triangle]) — the same arithmetic
/// `segment_in_sets_drop_pass` inlines, as a shared body so the scoped and flat bullet walks agree
/// term for term.
/// Whether the aim ray (`Collide_RayIntersect` 0x1ec690 with HITTEST+0x98 = 0x20a, or 0x208 for a
/// record with +0x6C & 0x800) drops a node hit whose nearest triangle carries surface byte `mat`
/// [M Collide_Intersect 0x1ebaa8 disasm 0x1ebf78-0x1ec000]: glass (byte & 0x3f == 0x10) under
/// bit 0x2, and the pass bit under bit 0x8 — the node word's 0x40 (`node_pass`), the byte's 0x40,
/// and the byte's 0x80 (its `movn` at 0x1ebf94 sits in the delay slot of the bit-0x1 branch, so
/// it always runs).
pub(crate) fn aim_drops(node_pass: bool, mat: u8, glass: bool) -> bool {
    node_pass || mat & 0xc0 != 0 || glass && mat & 0x3f == 0x10
}

pub(crate) fn ray_tri_t(from: V3, d: V3, t: &[V3; 3]) -> Option<f32> {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    if dot(cross(e1, e2), d) >= 0.0 { return None; } // back face [M 0x10a8c8:168]
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 { return None; }
    let inv = 1.0 / det;
    let s = sub(from, t[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 { return None; }
    let tt = dot(e2, q) * inv;
    (0.0..=1.0).contains(&tt).then_some(tt)
}

impl CollisionWorld {
    /// From the level's instances (as drawn: cel placements; skipped-cel blockers included — they block).
    pub fn build(level: &Level, instances: &[Instance]) -> CollisionWorld {
        Self::build_scoped(level, instances, None)
    }

    /// `build` with the cel scope. Each instance's runs join **its own runtime cel's bucket**: the
    /// instances are the cel placements in parse order (`Level::instances(true)`) and the scope
    /// graph's cells are `parse_cel_graph`'s one-cell-per-placement list in the same order, so the
    /// k-th pushed instance IS the k-th cell — `parsemap_block_map_data_static` 0x1d1998 creates
    /// one runtime cel per placement whose glist IS the placement's object, and the game's
    /// per-hit cel word (`HITDATA+0x54`, the input of `Collide_SphereIntersect` 0x1ec940's
    /// candidate-scoped queries and of the chain-owner pick `build_link_objects_to_rooms`
    /// 0x1c9150 makes at load) carries that cel. (The old smallest-volume-containing-bbox rule
    /// put a room's floor in whatever tiny generic bbox held the floor's centre — the 07000006
    /// guard-room floor under the table's bbox, the courtyard floor under the fountain's — so
    /// every candidate room's bucket read empty at `build_chains` time and the generics were
    /// left unchained: the fountain, the guard-room furniture and the lockers never drew.)
    /// fix-missing-objects. `attribute_scope` re-keys the generics' runs to their chain owners
    /// after `build_chains` (the game's final attribution); instances whose own cell is out of
    /// range stay in the `always` bucket.
    pub fn build_scoped(level: &Level, instances: &[Instance], graph: Option<ScopeGraph>) -> CollisionWorld {
        let mut stat = Geo::default();
        let mut missile = Geo::default();
        // The folded hurt instances' (damage, kind) pairs by push ordinal (level-05-basin-floor-4),
        // with the placement index (level-05-basin-floor-5): the sim routes the delivery through
        // the matching `Hurt`'s own state side (`deliver_contact` — the witness, the one-shot
        // expiry, the disabled bit), the way the game's per-contact hit runs the volume's
        // obj+0xFF class arm on the LIVE object [M Player_DealWithObjHit 0x194458:94-103]. The
        // raw pair stays the fallback for a fold whose placement built no Hurt (hurt.rs creates
        // from the main map only).
        let mut stat_hurts: HashMap<u32, (f32, u8, usize)> = HashMap::new();
        // Per pushed stat instance: is it CEL geometry (the 0x8000 flag) — the aim ray's filter.
        let mut stat_aim_pick: Vec<bool> = Vec::new();
        // Per pushed object: its own runtime cel (the pushed ordinal — see the doc above).
        let mut obj_cell: Vec<Option<u32>> = Vec::new();
        for inst in instances {
            let Some(c) = &level.maps[inst.map].objects[inst.object].collision else { continue };
            // NO glist-bit-0x1 skip here (the level-14-complete/2 skip, reverted): the game's static
            // collision is the parsemap 0x8000 cel gate plus two glist bits, and bit 0x1 is NOT one
            // of them. [M] parsemap_block_map_data_static 0x1d1998:92 allocates a runtime cel only
            // for a placement whose flags word carries 0x8000 (`cel+0x3c = flags & 0xffff` :102),
            // copying the object's glist word into `cel+0x94` (:103); [M] Collide_Pick 0x1eb320
            // — the candidate stage every query passes (the movement capsule rides
            // Collide_CylinderIntersect 0x1ecc00:61's kind 0x800) — skips a node ONLY on
            // `cel+0x94 & 0x20` (:140) and on `& 0x1000` when the query's HITTEST+0x98 carries
            // bit 0x20 (:145-151); no bit-0x1 test exists anywhere in the pick path. [D
            // probe14_plcflags on 07000014] the skipped set is real world art the game KEEPS:
            // AirConGrill1-4/SCCP_Grate (plc 0x00008019 — kind 0x19, 0x8000 set, 24 tris each,
            // glist 0x1), the fixed ServerRoomGlass1-5 panes, the labels, the chairbases — 96
            // cel-placements carry bit 0x1 with tris. The door twins (Door_Slide_*, kind 0xdb,
            // plc 0x000000db) and the Breakable windows (kind 0x20, plc 0x00000020) carry NO
            // 0x8000 — they never had a static cel, so skipping bit 0x1 "for them" solved a
            // non-problem while dropping the grills/glass. The grill plane at z=58.86 blocking
            // the west duct's south end is the GAME's own geometry: the route leaves through the
            // EAST duct mouth (past lid SP #328) and descends south to the stairwell slot —
            // see walkreal_07000014_live and docs/levels/07000014.md §1a.
            // [M] cel+0x94 bit 0x20 (the shadow/overlay cels: CargoArea*Shadows glist 0x21 [D
            // probe14_plcflags]) is the real never-picked bit (Collide_Pick :140) — skip it.
            if level.maps[inst.map].objects[inst.object].flags & 0x20 != 0 {
                continue;
            }
            // The node's bullet-pass flag: the placement's glist flags bit 0x40 (cel+0x94 [M
            // 0x1d1998:103]; Collide_Intersect 0x1ebaa8:143-145 turns every hit on the node into a
            // pass, and the bit-0x8 bullet queries drop those hits — bullets fly through the node).
            let node_pass = level.maps[inst.map].objects[inst.object].flags & 0x40 != 0;
            // The 0x1000-flagged objects (the player-missile cage) never block the actor capsule [M
            // Collide_Pick 0x1eb320 — the cel flags 0x1000 skip for queries with HITTEST+0x98 bit 0x20].
            if level.maps[inst.map].objects[inst.object].flags & 0x1000 != 0 {
                let cel_m = if cel_ident(&inst.placement) { &CEL_IDENT } else { &inst.matrix };
                missile.push_flags(c.triangles_with_material().into_iter().map(|(t, m)| (t.map(|p| transform(cel_m, p)), m)), node_pass);
                continue;
            }
            if graph.is_some() {
                obj_cell.push(Some(obj_cell.len() as u32));
            }
            // aim-snap-objects: the game's RAY pick (Collide_RayIntersect 0x1ec690 -> Collide_Pick
            // 0x1eb320's cel walk) only ever sees CEL geometry — placements whose flags word
            // carries 0x8000 got the runtime cel [M parsemap_block_map_data_static 0x1d1998:92].
            // The doors (kind 0xdb) and the breakable windows carry NO 0x8000 — they never had a
            // static cel, so the level walk never sees them (the doors join the pick as cel-linked
            // OBJECTS instead: `Drones::aim_snap`'s door stage). The port's stat fold includes them
            // (the flight's door stops ride it), so the aim query needs the per-instance flag.
            stat_aim_pick.push(inst.placement.flags & 0x8000 != 0);
            let pushed = stat_aim_pick.len() - 1;
            // The cel's identity flag (cel+0x3c bit 0x8000000): `Collide_Intersect` 0x1ebaa8 reads
            // it as `Ident` and then tests the stored geometry with NO matrix at all (no
            // RotTransMatrix, no RotPreTransVec of the spine, the push used as is). The flag is
            // set by `parseentity_fixup_entity` 0x1d00c0 for the kinds 0x8017/0x8018/0x8019 when
            // the cel's rotation (+0x60) and translation (+0x70) both equal the zero vector, and
            // always for 0xc023/0xc047 [M]. Transforming those through `object_matrix` instead
            // (its sinf(pi/2) diagonal is 1.0000002) moved every plane ~1e-5 at |p| ~ 50 [L 16 ring
            // kerb landing push 0.0065899 game vs 0.0065792 through the matrix, 0.0065903 without].
            let cel_m = if cel_ident(&inst.placement) { &CEL_IDENT } else { &inst.matrix };
            stat.push_kept(c.triangles_with_material().into_iter().map(|(t, m)| (t.map(|p| transform(cel_m, p)), m)), node_pass);
            stat.set_tail_planes(&c.triangles_with_planes().into_iter().map(|(_, _, n, d)| plane_world(cel_m, n, d)).collect::<Vec<_>>());
            // The folded hurt planes' object-hit pairs (level-05-basin-floor-4): the sim
            // delivers these when the capsule contacts the run (`Level::folded_hurt` is the
            // static fold's own filter — one source, no drift).
            if let Some((damage, kind)) = nf_formats::level::Level::folded_hurt(&inst.placement) {
                stat_hurts.insert(pushed as u32, (damage, kind, inst.placement.index as usize));
            }
        }
        // Index collision shapes by hashcode, AND by (map,object) packed into a synthetic key for objects whose
        // hashcode is u32::MAX (anonymous objects — e.g. 4/5 doors on 07000001 have hashcode=MAX, so the hashcode
        // lookup fails and bullets pass through). The synthetic key is the port's INTERNAL index
        // (never a game value): the game needs no hashcode map at all — its pick walks each cel's
        // object list directly [M Collide_Pick 0x1eb320:314-329] and so reaches hashcode-MAX
        // objects naturally; the key only restores that reachability in the port's hash index.
        let mut shapes: HashMap<u32, Vec<[V3; 3]>> = HashMap::new();
        let mut shape_mats: HashMap<u32, Vec<u8>> = HashMap::new();
        let mut shape_planes: HashMap<u32, Vec<[f32; 4]>> = HashMap::new();
        let mut shape_flags: HashMap<u32, u32> = HashMap::new();
        let mut glist_flags: HashMap<u32, u32> = HashMap::new();
        for (&h, &(m, o)) in &level.by_hash {
            glist_flags.insert(h, level.maps[m].objects[o].flags);
            if let Some(c) = level.maps[m].objects[o].collision.as_ref() {
                shapes.insert(h, c.triangles());
                shape_flags.insert(h, level.maps[m].objects[o].flags);
                shape_mats.insert(h, c.triangles_with_material().into_iter().map(|t| t.1).collect());
                shape_planes.insert(h, c.triangles_with_planes().into_iter().map(|(_, _, n, d)| [n[0], n[1], n[2], d]).collect());
            }
        }
        // Also index by (map, object) for the anonymous (hashcode == MAX) objects — the doors the
        // game's list walk reaches without any key [M 0x1eb320:314-329; D 07000001's 4/5 doors].
        for (m, map) in level.maps.iter().enumerate() {
            for (o, obj) in map.objects.iter().enumerate() {
                if obj.hashcode == u32::MAX {
                    let key = 0x8000_0000 | ((m as u32) << 16) | o as u32;
                    glist_flags.insert(key, obj.flags);
                    if let Some(c) = obj.collision.as_ref() {
                        shapes.insert(key, c.triangles());
                        shape_flags.insert(key, obj.flags);
                        shape_mats.insert(key, c.triangles_with_material().into_iter().map(|t| t.1).collect());
                        shape_planes.insert(key, c.triangles_with_planes().into_iter().map(|(_, _, n, d)| [n[0], n[1], n[2], d]).collect());
                    }
                }
            }
        }
        stat.chunk(16);
        missile.chunk(16);
        // The per-cell buckets over the chunked runs (fix-safe08b). Runs of an instance that mapped to
        // no cell (or built without a graph) test in every scoped query.
        let scope = graph.map(|graph| {
            let mut cells = vec![Vec::new(); graph.cells.len()];
            let mut always = Vec::new();
            for (run, src) in stat.owners.iter().enumerate() {
                match obj_cell.get(*src as usize).copied().flatten() {
                    Some(c) if (c as usize) < cells.len() => cells[c as usize].push(run as u32),
                    _ => always.push(run as u32),
                }
            }
            ScopeData { graph, cells, always }
        });
        let gravity_y = if level.main_map().is_some_and(|m| level.maps[m].placements.iter()
            .any(|p| p.flags & 0xff == 0x24 && p.params.iter().any(|&(k, v)| k == 3 && v == 2))) { 0.0 } else { -9.8 };
        CollisionWorld { stat, missile, dynamic: Default::default(), shapes, shape_mats, shape_planes, gravity_y, shape_flags, glist_flags, scope, aim_pick: stat_aim_pick, hurt_parts: Default::default(), stat_hurts, hurt_hits: Default::default() }
    }

    /// The glist flags word (celglist+0x44) of the object a hash resolves to — the port's
    /// `obj+0xF0` source [M 0x1d1508 / 0x134960:11]. `None`: the hash is not a level object.
    pub fn glist_flags(&self, hash: u32) -> Option<u32> { self.glist_flags.get(&hash).copied() }

    /// Re-keys the cel-scope buckets by an explicit per-instance attribution — the collision side
    /// of the game's per-cel attribution (`build_link_objects_to_rooms` 0x1c9150 hangs every
    /// generic's collision on the room whose chain holds it; the rooms' own geometry stays with
    /// the room). `instance_cell[i]` = the cell for the i-th pushed object (the `stat.owners`
    /// source index — instances that pushed static geometry, in push order); `None` leaves the
    /// runs in the `always` bucket (the actor queries' safety net). fix-portal-eyecel: the
    /// `build_FindCel` 0x1c8cb0 tie-break reads these buckets per candidate, so the buckets must
    /// carry the game's chain owners, not the smallest-volume centre rule `build_scoped` stands
    /// in with.
    pub fn attribute_scope(&mut self, instance_cell: &[Option<u32>]) {
        let Some(sc) = &mut self.scope else { return };
        let mut cells = vec![Vec::new(); sc.graph.cells.len()];
        let mut always = Vec::new();
        for (run, src) in self.stat.owners.iter().enumerate() {
            match instance_cell.get(*src as usize).copied().flatten() {
                Some(c) if (c as usize) < cells.len() => cells[c as usize].push(run as u32),
                _ => always.push(run as u32),
            }
        }
        sc.cells = cells;
        sc.always = always;
    }

    /// Whether the world carries a cel scope (`build_scoped` with a graph).
    pub fn has_scope(&self) -> bool { self.scope.is_some() }

    /// Diagnostic (level-0d-yard-sniper-los): `AINetwork_TestRayCels` 0x15ab78's cel walk — the
    /// BFS from `start` across the portals the raw ray `from → to` straddles (`Collide_StraddleCels`
    /// 0x1eac98 with `Intersect_Portal`'s 0x201 ray path, the same walk `scoped_runs` uses for the
    /// capsule queries) — returned as the reached cell list, so a probe can compare the game's
    /// cel-graph sight gate against the raw collision ray.
    pub fn debug_ray_cels(&self, start: usize, from: V3, to: V3) -> Vec<usize> {
        self.straddle(start, &mut Self::ray_portal_hit(from, to))
    }

    /// `AINetwork_TestRayCels` 0x15ab78: `Collide_StraddleCels` 0x1eac98 from `start` along the
    /// ray `from → to` (the HITTEST the caller built: each portal's two triangles against the
    /// segment, `Intersect_Portal` 0x1ea7b8 — the same walk `scoped_runs` takes), then 1 when
    /// `need` is among the reached cels [M 0x15ab78:70-86]; a null cel on either side answers 0
    /// [M :66-67]. `None` here when the world has no scope graph (the flat world: no cel walk).
    pub fn ray_reaches_cel(&self, start: usize, from: V3, to: V3, need: usize) -> Option<bool> {
        self.scope.as_ref()?;
        Some(self.straddle(start, &mut Self::ray_portal_hit(from, to)).contains(&need))
    }

    /// `Collide_StraddleCels` 0x1eac98 for a 0x201 ray HITTEST from `start` along `from → to`: the
    /// reached cels in walk order (the start cel first), the list `AINetwork_BoundsTest` 0x157d80
    /// walks [M 0x157e50-0x157e70]. `None` when the world has no scope graph.
    pub fn ray_cels(&self, start: usize, from: V3, to: V3) -> Option<Vec<usize>> {
        self.scope.as_ref()?;
        Some(self.straddle(start, &mut Self::ray_portal_hit(from, to)))
    }

    /// An empty world carrying only a cel graph (unit tests of the cel walks).
    pub fn empty_with_graph(graph: ScopeGraph) -> CollisionWorld {
        let n = graph.cells.len();
        let mut w = Self::empty();
        w.scope = Some(ScopeData { graph, cells: vec![Vec::new(); n], always: Vec::new() });
        w
    }

    /// Debug introspection (level-15-ladder-3): the scope graph's cell boxes and room flags, so a
    /// test can ask which cel boxes contain a point without reaching into the private `ScopeData`.
    pub fn debug_scope_cells(&self) -> Vec<([f32; 3], [f32; 3], bool)> {
        match &self.scope {
            Some(sc) => sc.graph.cells.iter().enumerate()
                .map(|(i, (lo, hi))| (*lo, *hi, sc.graph.room.get(i).copied().unwrap_or(false)))
                .collect(),
            None => Vec::new(),
        }
    }

    /// Debug introspection (fix-08-collision): for every cell's scope bucket plus the `always`
    /// remainder, how many chunked runs whose bounds meet `lo..hi` it holds. Probes the per-cel
    /// attribution without reaching into the private `ScopeData`.
    pub fn debug_bucket_owners(&self, lo: V3, hi: V3) -> Vec<(i32, usize)> {
        let meets = |r: u32| {
            let o = &self.stat.objects[r as usize];
            !(0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k])
        };
        let Some(sc) = &self.scope else { return Vec::new() };
        let mut out: Vec<(i32, usize)> = sc.cells.iter().enumerate()
            .map(|(c, runs)| (c as i32, runs.iter().copied().filter(|&r| meets(r)).count()))
            .collect();
        out.push((-1, sc.always.iter().copied().filter(|&r| meets(r)).count()));
        out.retain(|(_, n)| *n > 0);
        out
    }

    /// Debug introspection (fix-08-collision2): the straddle set a capsule query at `a..b` with
    /// radius `r` keeps from `cell` — the `Collide_StraddleCels` result the scoped passes test —
    /// so a missing portal crossing is probeable from a test.
    pub fn debug_straddle(&self, cell: usize, a: V3, b: V3, r: f32) -> Vec<usize> {
        let mut hit = Self::capsule_portal_hit(a, b, r);
        self.straddle(cell, &mut hit)
    }

    /// `Intersect_PointGeom` 0x1e92d8 as the use pick drives it (mask 0x101, HITTEST+0x9a = 0):
    /// the sphere (centre `p`, radius `r` = HITTEST+0x8C) against the object's glist triangles —
    /// per triangle the signed plane distance must lie in (0, r] (`fVar25 = 0` when +0x9a & 8 is
    /// clear [M :116-121, :200-201] — the front side only), then the point-to-triangle distance
    /// ≤ r [M `vecutil_Dist2Tri_PointGeom` 0x1dfac8, :222-229]. A miss leaves the hit node's
    /// distance at 1e8 (`Collide_Intersect` 0x1ebaa8:187), and `Collide_SphereIntersect` 0x1ec940
    /// frees every 1e8 node before returning the list [M :120-125] — no node, no activation.
    /// The plane normal is the stored winding's +cross(v1−v0, v2−v0) (`tris_near`'s note).
    pub fn sphere_meets_tris(p: V3, r: f32, tris: &[[V3; 3]]) -> bool {
        tris.iter().any(|t| {
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = dot(n, n).sqrt();
            if l <= 0.0 { return false; }
            let dp = dot(sub(p, t[0]), n) / l;
            if !(dp > 0.0 && dp <= r) { return false; }
            let (cp, _) = closest_on_triangle(p, t);
            let d = sub(p, cp);
            dot(d, d) <= r * r
        })
    }

    /// `Intersect_CylGeom` 0x109da0 as the body pick's refine drives it (mode 0x800, the
    /// `Collide_Intersect` 0x1ebaa8 arm at 0x1ebe00-0x1ebe68: the node distance preset to 1e8,
    /// then the cylinder test against the object's coll data): true when the capsule `a..b`,
    /// radius `r`, makes a contact with any of `tris` (the per-triangle body `capsule_tri_contact`
    /// shared with the movement push; the pushes are applied in order, as the game's loop does).
    /// A miss leaves the node at 1e8 and `Collide_Update` 0x1ea398 frees it before the mirror onto
    /// the hit object's own list.
    pub fn capsule_meets_tris(a: V3, b: V3, r: f32, tris: &[[V3; 3]]) -> bool {
        let (mut a, mut b) = (a, b);
        let (mut total, mut walkable, mut pick) = ([0f32; 3], false, false);
        let mut hit = false;
        for t in tris {
            if capsule_tri_contact(t, 0, &mut a, &mut b, r, r + 0.1, &mut total, &mut walkable, &mut pick, false, false, [0.0; 3]) { hit = true; }
        }
        hit
    }

    pub fn triangle_count(&self) -> usize { self.stat.tris.len() }

    /// Every static triangle whose object's box meets `lo`..`hi`, in stored winding order (the [D]
    /// evidence path: the game's plane is the stored normal = +cross(v1−v0, v2−v0), so the winding's
    /// direction IS the game's facing — `Intersect_RayGeom` 0x10a8c8 skips `n·dir >= 0`).
    pub fn tris_near(&self, lo: V3, hi: V3) -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        for o in overlapping(&self.stat, lo, hi) {
            out.extend(self.stat.tris[o.tris.clone()].iter().copied());
        }
        out
    }

    /// Probe support (level-14-complete-2): the missile-set (glist flags 0x1000) triangles whose
    /// object's box meets `lo`..`hi` — solid to the ray queries, skipped by the actor-movement
    /// capsule queries when HITTEST+0x98 carries bit 0x20 [M Collide_Pick 0x1eb320 disasm
    /// 0x1eb480-0x1eb49c].
    pub fn missile_tris_near(&self, lo: V3, hi: V3) -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        for o in overlapping(&self.missile, lo, hi) {
            out.extend(self.missile.tris[o.tris.clone()].iter().copied());
        }
        out
    }

    /// Probe support: the dynamic set's triangles (the hashed glist movers — doors and the
    /// scripted props) whose object's box meets `lo`..`hi`.
    pub fn dynamic_tris_near(&self, lo: V3, hi: V3) -> Vec<[[f32; 3]; 3]> {
        let d = self.dynamic.read().unwrap();
        let mut out = Vec::new();
        for o in overlapping(&d.geo, lo, hi) {
            out.extend(d.geo.tris[o.tris.clone()].iter().copied());
        }
        out
    }

    /// No geometry (tests).
    pub fn empty() -> CollisionWorld { Self::from_triangles(Vec::new()) }

    /// One object holding these world-space triangles (tests).
    pub fn from_triangles(tris: Vec<[V3; 3]>) -> CollisionWorld {
        let mut stat = Geo::default();
        stat.push(tris.into_iter().map(|t| (t, 0)));
        CollisionWorld { stat, missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(), glist_flags: Default::default(), scope: None, aim_pick: Vec::new(), hurt_parts: Default::default(), stat_hurts: Default::default(), hurt_hits: Default::default() }
    }

    /// One object holding these world-space triangles with surface bytes and per-triangle
    /// bullet-pass flags (tests; the live path derives the flag from the placement's glist flags).
    pub fn from_triangles_flags(tris: Vec<([V3; 3], u8, bool)>) -> CollisionWorld {
        let mut stat = Geo::default();
        let pass = tris.iter().map(|(_, _, p)| *p).collect::<Vec<_>>();
        stat.push_flags(tris.into_iter().map(|(t, m, _)| (t, m)), false);
        for (k, p) in pass.into_iter().enumerate() { stat.pass[k] = p; }
        CollisionWorld { stat, missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(), glist_flags: Default::default(), scope: None, aim_pick: Vec::new(), hurt_parts: Default::default(), stat_hurts: Default::default(), hurt_hits: Default::default() }
    }

    /// `WldGravity.y`, see the field.
    pub fn gravity_y(&self) -> f32 { self.gravity_y }

    /// Glist object `hash`'s collision triangles in object space.
    pub fn shape(&self, hash: u32) -> Option<&[[V3; 3]]> { self.shapes.get(&hash).map(Vec::as_slice) }
    /// The surface bytes of `shape(hash)`'s triangles, in the same order (HITDATA+0x50's source).
    pub fn shape_materials(&self, hash: u32) -> Option<&[u8]> { self.shape_mats.get(&hash).map(Vec::as_slice) }

    /// Whether glist object `hash` has collision geometry.
    pub fn has_shape(&self, hash: u32) -> bool { self.shapes.contains_key(&hash) }

    /// An FNV-1a digest of the moving-object set `set_dynamic` built (every triangle, plane,
    /// surface byte and flag, the objects' bounds and ranges, the movers, the glist flags) — the
    /// bit-identity check for changes to how the set is built.
    pub fn dynamic_digest(&self) -> u64 {
        let d = self.dynamic.read().unwrap();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |b: &[u8]| for &x in b { h ^= x as u64; h = h.wrapping_mul(0x1000_0000_01b3); };
        let g = &d.geo;
        for t in &g.tris { for p in t { for f in p { eat(&f.to_bits().to_le_bytes()); } } }
        for q in &g.planes { for f in q { eat(&f.to_bits().to_le_bytes()); } }
        eat(&g.mats);
        for &x in &g.pass { eat(&[x as u8]); }
        for &x in &g.oneway { eat(&[x as u8]); }
        for o in &g.objects {
            for f in o.lo.iter().chain(o.hi.iter()) { eat(&f.to_bits().to_le_bytes()); }
            eat(&(o.tris.start as u64).to_le_bytes()); eat(&(o.tris.end as u64).to_le_bytes());
        }
        for (id, p, c) in &d.movers {
            eat(&id.to_le_bytes());
            for r in p.iter().chain(c.iter()) { for f in r { eat(&f.to_bits().to_le_bytes()); } }
        }
        for f in &d.flags { eat(&f.to_le_bytes()); }
        h
    }

    /// Replaces the moving objects: each `(id, glist hash, row-vector world matrix)`; the id (stable from tick to
    /// tick) pairs an object with its matrix of the previous call.
    pub fn set_dynamic(&self, parts: &[(u64, u32, Mat4)]) {
        let mut d = self.dynamic.write().unwrap();
        // Unchanged fast path: the same `(id, hash)` parts with the same matrices as the last call
        // (a door at rest, a static SS object — most ticks on most levels). The stored geo IS this
        // set's world-space triangles (the same matrix over the same object-space points gives the
        // same floats, in the same parts order) and `last` is already current. Only `movers` may
        // need the cheap no-transform rebuild (a matrix that moved last call and stopped: its
        // `prev` must read the now-current matrix). The probe's baseline put the full
        // transform+allocation rebuild at ~0.19 ms/tick on the moving-object levels (sim-tick-cost).
        let same = d.last_parts.len() == parts.len()
            && parts.iter().zip(d.last_parts.iter())
                .all(|((&(id, h, m)), &(lid, lh))| id == lid && h == lh && d.last.get(&id).is_some_and(|pm| *pm == m));
        if same {
            // movers must read `(id, cur, cur)` for the shape-bearing parts, in parts order.
            let (mut mi, mut ok) = (0usize, true);
            for &(id, h, m) in parts {
                if !self.shapes.contains_key(&h) { continue; }
                match d.movers.get(mi) { Some(&(mid, p, c)) if mid == id && p == m && c == m => {}, _ => { ok = false; break } }
                mi += 1;
            }
            if ok && mi == d.movers.len() { return; }
            d.movers = parts.iter().filter(|(_, h, _)| self.shapes.contains_key(h)).map(|&(id, _, m)| (id, m, m)).collect();
            return;
        }
        // frame-hitches: the rebuild fills the set-before-last's buffers (cleared: the same empty
        // start a fresh set had; only their capacity carries over).
        let Spare { geo: mut geo, mut movers, mut last, last_parts: mut new_last_parts, mut last_objects, mut flags } = std::mem::take(&mut d.spare);
        geo.clear_dynamic();
        movers.clear();
        last.clear();
        new_last_parts.clear();
        last_objects.clear();
        flags.clear();
        geo.tris.reserve(d.geo.tris.len());
        geo.mats.reserve(d.geo.mats.len());
        last_objects.reserve(parts.len());
        for &(id, h, m) in parts {
            last.insert(id, m);
            let Some(t) = self.shapes.get(&h) else { continue };
            let n = geo.objects.len();
            let mats = self.shape_mats.get(&h);
            // Partial reuse: an unchanged (id, hash, matrix) part memcpy's its previous world-space
            // block (the same floats the transform re-derives) — on the animating levels the
            // resting doors/static SS objects were paying a full re-transform every tick
            // (sim-tick-cost's `drones: set_dynamic` 0.4–0.6 ms on 07000008/16/1b). The `pass`
            // bytes ride along (the dynamic build pushes node_pass = false except the pane
            // parts, the same value a re-transform would store).
            // The breakable panes' parts carry the node pass flag: the RAY sets drop them (see
            // PANE_PART's room-scope note) exactly as the bit-0x8 bullet queries drop every
            // pass-flagged node [M Collide_Intersect 0x1ebff0]. The capsule queries and the
            // effect/impact walks read the triangles regardless.
            let pane_part = id & PANE_PART != 0;
            let reused = d.last_objects.get(n).copied().is_some_and(|(pid, ph, pm)| pid == id && ph == h && pm == m)
                && n < d.geo.objects.len();
            if reused {
                let po = &d.geo.objects[n];
                let (start, end) = (po.tris.start, po.tris.end);
                geo.tris.extend_from_slice(&d.geo.tris[start..end]);
                geo.mats.extend_from_slice(&d.geo.mats[start..end]);
                geo.planes.extend_from_slice(&d.geo.planes[start..end]);
                geo.pass.extend(std::iter::repeat(pane_part).take(end - start));
                geo.oneway.extend_from_slice(&d.geo.oneway[start..end.min(d.geo.oneway.len())]);
                geo.oneway.resize(geo.tris.len(), false);
                geo.objects.push(Object { lo: po.lo, hi: po.hi, tris: geo.tris.len() - (end - start)..geo.tris.len() });
            } else if let Some(pl) = self.shape_planes.get(&h).filter(|pl| pl.len() == t.len()) {
                // frame-cost-1122: a shape with one stored plane per triangle gets those planes
                // moved into world space directly. The old path built each triangle's winding
                // plane first and then overwrote every one of them with these same records (the
                // push keeps every triangle, so the count test it ran is `t.len()`); same floats,
                // without the throwaway plane maths and the per-part plane Vec.
                geo.push_flags_planed(t.iter().zip(pl).enumerate().map(|(k, (t, q))| (
                    t.map(|p| transform(&m, p)),
                    mats.and_then(|v| v.get(k).copied()).unwrap_or(0),
                    plane_world(&m, [q[0], q[1], q[2]], q[3]),
                )), pane_part);
            } else {
                geo.push_flags(t.iter().enumerate().map(|(k, t)| (t.map(|p| transform(&m, p)), mats.and_then(|v| v.get(k).copied()).unwrap_or(0))), pane_part);
            }
            if geo.objects.len() > n { movers.push((id, d.last.get(&id).copied().unwrap_or(m), m)); last_objects.push((id, h, m)); flags.push(self.shape_flags.get(&h).copied().unwrap_or(0)); }
        }
        new_last_parts.extend(parts.iter().map(|&(id, h, _)| (id, h)));
        let old = std::mem::replace(&mut *d, Moving { geo, movers, last, last_parts: new_last_parts, last_objects, flags, spare: Spare::default() });
        d.spare = Spare { geo: old.geo, movers: old.movers, last: old.last, last_parts: old.last_parts, last_objects: old.last_objects, flags: old.flags };
    }

    /// Posts this tick's gated hurt planes whose gate channel reads high (level-05-basin-floor-3):
    /// each `(HURT_PART | hurt index, shape key, obj+0x90 pose)`. The scene calls this from the
    /// hurt pass (after the per-tick gate maintenance [M `Hurt_Update` 0x17e5d0:26-37]) and
    /// `Drones::tick`'s `script_parts` reads it back, so the plane enters the `set_dynamic` set
    /// the same tick the channel rises and leaves it the tick the channel falls — the game's
    /// disabled-bit law (the pick skips bit-0x20 objects [M 0x1eb320:140 / 0x1eae80:26-30]).
    pub fn set_hurt_parts(&self, parts: Vec<(u64, u32, Mat4)>) { *self.hurt_parts.write().unwrap() = parts; }
    /// The posted hurt parts (a copy — the set is rebuilt from it this tick).
    pub fn hurt_parts(&self) -> Vec<(u64, u32, Mat4)> { self.hurt_parts.read().unwrap().clone() }
    /// Drains the object-hit log (level-05-basin-floor-4) — the sim calls this once per tick
    /// after the bond step; the entries are stat push ordinals and HURT_PART-tagged part ids.
    pub fn take_hurt_hits(&self) -> Vec<u64> { std::mem::take(&mut *self.hurt_hits.lock().unwrap()) }

    /// When the first collision surface along `from → to` belongs to a moving object, how that object moved over the
    /// last tick (`Player_FeetOnPoint` 0x194188 → `Control_InheritVelocity`).
    pub fn ground_motion(&self, from: V3, to: V3) -> Option<GroundMotion> {
        // perf-240e: each moving object tested in place (`segment_in_obj` = `segment_in` over a
        // one-object set, the copy the old per-object `Geo` built), and the static ray only when a
        // moving object was hit — without one the answer is `None` whatever the static ray says.
        let d = self.dynamic.read().unwrap();
        let mut best: Option<(f32, usize)> = None;
        for (i, o) in d.geo.objects.iter().enumerate() {
            if let Some(t) = segment_in_obj(&d.geo.tris, o, from, to) { if best.is_none_or(|b| t < b.0) { best = Some((t, i)); } }
        }
        let (t, i) = best?;
        let stat = self.stat_segment(from, to);
        if stat.is_some_and(|s| s < t) { return None; }
        let (_, prev, cur) = d.movers[i];
        let heading = |m: &Mat4| m[2][0].atan2(m[2][2]);
        let mut turn = heading(&cur) - heading(&prev);
        if turn > std::f32::consts::PI { turn -= std::f32::consts::TAU; } else if turn < -std::f32::consts::PI { turn += std::f32::consts::TAU; }
        Some(GroundMotion { delta: [cur[3][0] - prev[3][0], cur[3][1] - prev[3][1], cur[3][2] - prev[3][2]], turn, pivot: [cur[3][0], cur[3][1], cur[3][2]] })
    }

    /// The dynamic objects' `(id, lo, hi)` boxes this tick — the contact-list source for
    /// `SS_Operate` 0x1a9df8 (the game's collision pass registers every overlapping body into the
    /// SS object's `obj+0xD0` contact list; the port queries the same registered dynamic set).
    pub fn dynamic_boxes(&self) -> Vec<(u64, V3, V3)> {
        let d = self.dynamic.read().unwrap();
        d.geo.objects.iter().zip(&d.movers).map(|(o, (id, _, _))| (*id, o.lo, o.hi)).collect()
    }

    fn stat_segment(&self, from: V3, to: V3) -> Option<f32> { segment_in(&self.stat, from, to) }

    /// Every triangle of the objects whose box meets `lo`..`hi`, static first.
    /// Every triangle whose object's bounds the segment `from → to` passes through (`near` for segments).
    fn near_seg(&self, from: V3, to: V3, mut f: impl FnMut(&[V3; 3], u8)) {
        self.near_seg_drop_pass(from, to, false, f)
    }

    /// `near_seg` with the bullet-family's pass-flag drop (HITTEST+0x98 bit 0x8 [M 0x1ebff0]).
    fn near_seg_drop_pass(&self, from: V3, to: V3, drop_pass: bool, mut f: impl FnMut(&[V3; 3], u8)) {
        let dynamic = self.dynamic.read().unwrap();
        for g in [&self.stat, &self.missile, &dynamic.geo] {
            for o in along(g, from, to) {
                for k in o.tris.clone() {
                    if drop_pass && g.bullet_pass(k) { continue; }
                    f(&g.tris[k], g.mats[k]);
                }
            }
        }
    }

    /// The actor-capsule neighbourhood: static geometry MINUS the 0x1000 missile cage (the game's
    /// actor queries skip those nodes [M Collide_Pick 0x1eb320:0x1eb480-0x1eb49c]), dynamic objects included.
    fn near_actor(&self, lo: V3, hi: V3, mut f: impl FnMut(&[V3; 3], u8)) {
        self.near_actor_p(lo, hi, |t, m, _, _| f(t, m));
    }

    /// `near_actor` with each triangle's stored plane and the node's no-push flag (static: the
    /// placement's glist bit 0x40 = cel+0x94; dynamic: `Moving::body_gate`, which also drops the
    /// never-picked bit-0x20 parts).
    fn near_actor_p(&self, lo: V3, hi: V3, mut f: impl FnMut(&[V3; 3], u8, [f32; 4], bool)) {
        let dynamic = self.dynamic.read().unwrap();
        for o in overlapping(&self.stat, lo, hi) {
            for k in o.tris.clone() { f(&self.stat.tris[k], self.stat.body_mat(k), self.stat.plane(k), self.stat.pass[k]); }
        }
        let g = &dynamic.geo;
        for (oi, o) in g.objects.iter().enumerate() {
            if (0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) { continue; }
            let Some(nopush) = dynamic.body_gate(oi) else { continue };
            for k in o.tris.clone() { f(&g.tris[k], g.body_mat(k), g.plane(k), nopush); }
        }
    }

    fn near(&self, lo: V3, hi: V3, mut f: impl FnMut(&[V3; 3], u8)) {
        let dynamic = self.dynamic.read().unwrap();
        for g in [&self.stat, &self.missile, &dynamic.geo] {
            for o in overlapping(g, lo, hi) {
                for k in o.tris.clone() { f(&g.tris[k], g.mats[k]); }
            }
        }
    }

    /// `Collide_StraddleCels` (0x1eac98): the cells the query keeps — the start cell plus, BFS, every
    /// cell across a portal the query shape straddles (`Intersect_Portal` 0x1ea7b8), cap 0x7e cells,
    /// each cell entered once. `portal_hit` = the shape test for the query's kind.
    fn straddle(&self, start: usize, portal_hit: &mut dyn FnMut(&ScopePortal) -> bool) -> Vec<usize> {
        let Some(sc) = &self.scope else { return Vec::new() };
        let mut seen = vec![false; sc.graph.cells.len()];
        let mut out = Vec::new();
        let start = if start < seen.len() { start } else { return out };
        seen[start] = true;
        out.push(start);
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(start);
        while let Some(c) = queue.pop_front() {
            if out.len() >= 0x7e { break; }
            for p in &sc.graph.portals {
                let dest = if p.a == c { Some(p.b) } else if p.b == c { Some(p.a) } else { None };
                let Some(dest) = dest else { continue };
                if dest >= seen.len() || seen[dest] { continue; }
                if !portal_hit(p) { continue; }
                seen[dest] = true;
                out.push(dest);
                queue.push_back(dest);
                if out.len() >= 0x7e { break; }
            }
        }
        out
    }

    /// The `stat.objects` runs the scoped query tests: the straddle cells' buckets plus the `always`
    /// remainder (`None` when there is no scope — the caller falls back to the flat query).
    fn scoped_runs(&self, cell: usize, portal_hit: &mut dyn FnMut(&ScopePortal) -> bool) -> Option<Vec<u32>> {
        let sc = self.scope.as_ref()?;
        let mut taken = vec![false; self.stat.objects.len()];
        let mut out = Vec::new();
        for c in self.straddle(cell, portal_hit) {
            for &r in &sc.cells[c] { if !taken[r as usize] { taken[r as usize] = true; out.push(r); } }
        }
        for &r in &sc.always { if !taken[r as usize] { taken[r as usize] = true; out.push(r); } }
        Some(out)
    }

    /// Diagnostic (level-11-stairwell-bullet-wall-4): the scoped bucket for `cell` as the ray
    /// `from → to` straddles it — the same run list `segment_hit_scoped` tests, as (run, owner
    /// pushed-instance ordinal) pairs so a probe can name every owner. Read-only. The owner is
    /// indexed by the RUN's own ordinal (`chunk` pushes one owner per run; the per-cell buckets
    /// iterate `owners` by run ordinal too) — the old read `owners[run.tris.start]` (the tri
    /// offset) read past the table for every run past the first few and misnamed owners as
    /// u32::MAX (level-13-lobby-rifles geom dump).
    pub fn scoped_run_owners(&self, cell: usize, from: V3, to: V3) -> Option<Vec<(u32, u32)>> {
        let runs = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to))?;
        Some(runs.into_iter().map(|r| {
            let owner = self.stat.owners.get(r as usize).copied().unwrap_or(u32::MAX);
            (r, owner)
        }).collect())
    }

    /// Diagnostic (level-13-lobby-rifles): the scoped run list with each run's pushed-instance
    /// owner and world-space bounds, so a blocking run can be named against the level's objects.
    pub fn scoped_run_bounds(&self, cell: usize, from: V3, to: V3) -> Option<Vec<(u32, u32, V3, V3)>> {
        let runs = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to))?;
        Some(runs.into_iter().map(|r| {
            let o = &self.stat.objects[r as usize];
            let owner = self.stat.owners.get(r as usize).copied().unwrap_or(u32::MAX);
            (r, owner, o.lo, o.hi)
        }).collect())
    }

    /// The bullet-family segment over the game's cel-scoped pick: `segment_bullet` MINUS every
    /// static triangle outside the straddle cells — `Collide_Pick` 0x1eb320:125 takes its candidate
    /// nodes ONLY from `Collide_StraddleCels` 0x1eac98 (the BFS from the query's cel through the
    /// portals the segment crosses), and the flying bullet re-feeds that start cel every tick
    /// [M Bullet_update 0x12e7b0 disasm 0x12f0cc-0x12f0d8]. The missile cage and the dynamic set
    /// stay in (the ForcedList walk runs when HITTEST+0x98's bit 0x10 is clear — the bullet's
    /// +0x98 = 0 [M 0x12f040]; the cage rides the with-missile half the flat bullet query uses).
    /// Falls back to the flat `segment_bullet` when there is no scope or the cell is unknown — the
    /// caller's safety net, same as the scoped actor queries.
    pub fn segment_bullet_scoped(&self, cell: Option<usize>, from: V3, to: V3) -> Option<f32> {
        self.flight_scoped_impl(cell, from, to, false)
    }

    /// The flying round's world trace with the game's GLASS PASS: everything `segment_bullet_scoped`
    /// models, plus the contact walk's glass arm — when the round's weapon record `+0x6C` has bit
    /// 0x800 clear, the flight's HITTEST+0x9a carries 0x20 every flying tick [M `Bullet_update`
    /// 0x12e7b0 disasm 0x12f030-0x12f058: `sh $zero,0xe8($s4)` zeroes the +0x98 pick mask, then
    /// `sh $v0,0xea($s4)` stores `(record+0x6c & 0x800 == 0) << 5`], and the contact walk treats a
    /// surface byte 0x10 (glass) contact as a PASS — `bVar3 = 1` unless the byte differs [M
    /// `Collide_Update` 0x1ea398:216-229: `if ((hittest+0x9a & 0x20) != 0) { bVar3 = 1; if
    /// (contact+0x50 != 0x10) bVar3 = pass_bits; }`] — the round continues past the glass while the
    /// mirrored contact still lands on the glass object (the pane's obj+0xD0 chain takes the damage
    /// [M 0x1ea398:160-233]). [L weapon_data]: every gun + the AT-420 0x2c (0x00012204) has bit 0x800
    /// clear; 0x01/0x45 have it set. [L coll-obj 07000008 map1]: the 16 ride panes (OBJECT_Glass1a/
    /// 6a, DOOR_Glass_1/4, Glass10) are ALL mat 0x10 — this rule is what lets the 00agent Hind
    /// flight leave the bottom-terminal cabin through its windows.
    pub fn segment_flight_scoped(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> Option<f32> {
        self.flight_scoped_impl(cell, from, to, glass)
    }

    /// The AIM-RAY twin (aim-snap-objects): the cel-scoped flight query that additionally skips
    /// the stat runs owned by NON-cel instances (the placement flags' 0x8000 gate [M
    /// parsemap_block_map_data_static 0x1d1998:92 — the doors/breakable-windows never had a
    /// static cel; Collide_RayIntersect's pick walks cels, so it never sees them]). The dynamic
    /// set is not in the scoped walk anyway.
    pub fn segment_aim_scoped(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> Option<f32> {
        let Some(cell) = cell else { return self.flight_scoped_impl(cell, from, to, glass) };
        let in_range = self.scope.as_ref().is_some_and(|sc| cell < sc.graph.cells.len());
        if !in_range { return self.flight_scoped_impl(Some(cell), from, to, glass); }
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to)) else { return self.flight_scoped_impl(Some(cell), from, to, glass) };
        let d = sub(to, from);
        let stat = &self.stat;
        // Per NODE (the pushed instance), not per triangle: `Collide_Intersect` 0x1ebaa8 refines a
        // picked node with `Intersect_RayGeom` 0x10a8c8, which keeps only the node's NEAREST
        // front-facing triangle — the per-triangle `Collide_Filter` runs only on HITTEST+0x9a & 0x10,
        // and the ray query stores only +0x94 and +0x98 [M disasm 0x1ec738/0x1ec750] — and then
        // drops the whole node hit on that triangle's byte (`aim_drops`). A glass or pass triangle
        // in front of a solid one of the same node hides the solid one from the snap.
        let mut nodes: HashMap<u64, (f32, usize)> = HashMap::new();
        for r in &runs {
            // the run's owner instance (post-chunk index -> the pushed instance ordinal)
            let owner = stat.owners.get(*r as usize).copied();
            if owner.and_then(|si| self.aim_pick.get(si as usize)).is_some_and(|p| !*p) { continue; }
            let key = owner.map_or(1u64 << 40 | *r as u64, u64::from);
            let o = &stat.objects[*r as usize];
            for k in o.tris.clone() {
                if let Some(tt) = ray_tri_t(from, d, &stat.tris[k]) {
                    let e = nodes.entry(key).or_insert((tt, k));
                    if tt < e.0 { *e = (tt, k); }
                }
            }
        }
        nodes.into_values().filter(|&(_, k)| !aim_drops(stat.pass[k], stat.mats[k], glass)).map(|(t, _)| t).min_by(f32::total_cmp)
    }

    /// The Q-Claw bolt's world stop on one flight segment, in the fraction of `from → to`. The
    /// claw's contact rule differs from every other round's in one arm: `Bullet_CollisionHandler`
    /// 0x12ce80:145-160 skips the surface-byte pass (`hit+0x50 & 0x40` → pass, the `& 0x80` roll)
    /// for the weapon bases 0x50/0x51, so the bolt passes a contact only on its HITDATA+0x51 bit 1
    /// (the node flags: a glist node / cel with 0x40 [M Collide_Intersect 0x1ebaa8:93-97,
    /// :142-145]; the surface byte's 0x40/0x80 only feed the intersect's local drop test and never
    /// reach +0x51 [M 0x1ebaa8:304-310]) or on the glass pass (surface 0x10 with the record's
    /// `+0x6c & 0x800` clear [M 0x12ce80:136-139]). So a pass-surface triangle that every bullet
    /// flies through — a vent grating's 0x40 mesh — stops the claw. The cel scope, the missile
    /// cage and the dynamic set are the flight's own (`segment_flight_scoped`).
    pub fn segment_claw_scoped(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> Option<f32> {
        let d = sub(to, from);
        let mut best = None::<f32>;
        let claw_pass = |pass: bool, mat: u8| pass || (glass && mat & 0x3f == 0x10);
        let scoped_runs = cell.filter(|&c| self.scope.as_ref().is_some_and(|sc| c < sc.graph.cells.len()))
            .and_then(|c| self.scoped_runs(c, &mut Self::ray_portal_hit(from, to)));
        match scoped_runs {
            Some(runs) => {
                for r in &runs {
                    let o = &self.stat.objects[*r as usize];
                    for k in o.tris.clone() {
                        if claw_pass(self.stat.pass[k], self.stat.mats[k]) { continue; }
                        if let Some(tt) = ray_tri_t(from, d, &self.stat.tris[k]) { if best.is_none_or(|b| tt < b) { best = Some(tt); } }
                    }
                }
            }
            None => {
                for o in along(&self.stat, from, to) {
                    for k in o.tris.clone() {
                        if claw_pass(self.stat.pass[k], self.stat.mats[k]) { continue; }
                        if let Some(tt) = ray_tri_t(from, d, &self.stat.tris[k]) { if best.is_none_or(|b| tt < b) { best = Some(tt); } }
                    }
                }
            }
        }
        let dynamic = self.dynamic.read().unwrap();
        for o in along(&self.missile, from, to) {
            for k in o.tris.clone() {
                if claw_pass(self.missile.pass[k], self.missile.mats[k]) { continue; }
                if let Some(tt) = ray_tri_t(from, d, &self.missile.tris[k]) { if best.is_none_or(|b| tt < b) { best = Some(tt); } }
            }
        }
        for (i, o) in dynamic.geo.objects.iter().enumerate() {
            if dynamic.movers.get(i).is_some_and(|&(id, _, _)| id & PANE_PART != 0) { continue; }
            if !seg_box(from, d, o.lo, o.hi) { continue; }
            for k in o.tris.clone() {
                if claw_pass(dynamic.geo.pass[k], dynamic.geo.mats[k]) { continue; }
                if let Some(tt) = ray_tri_t(from, d, &dynamic.geo.tris[k]) { if best.is_none_or(|b| tt < b) { best = Some(tt); } }
            }
        }
        best
    }

    /// The flat twin of [`CollisionWorld::segment_flight_scoped`] (no cel scope).
    pub fn segment_flight(&self, from: V3, to: V3, glass: bool) -> Option<f32> {
        self.segment_in_sets_drop_pass_glass(from, to, true, true, glass)
    }

    fn flight_scoped_impl(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> Option<f32> {
        self.flight_scoped_contacts_impl(cell, from, to, glass).0
    }

    /// [`Self::segment_flight_scoped`] with the pass contacts — the same walk, collecting every
    /// pass-flagged or glass-pass contact nearer than the stop. The game's flight intersect mask
    /// (+0x9a = 0x20 [M Bullet_update 0x12e7b0 disasm 0x12f030-0x12f058]) drops NOTHING — the
    /// handler's sorted contact walk passes these with their `Effect_Create` treatment and stops
    /// at the first solid one [M Bullet_CollisionHandler 0x12ce80 disasm 0x12cff0 `bne s4,zero,
    /// 0012d020` — the pass skips the state-2 store]. Falls back to the flat
    /// [`Self::segment_flight_contacts`] when there is no scope or the cell is unknown — the
    /// caller's safety net, same as the scoped actor queries. bullet-pass-water.
    pub fn segment_flight_contacts_scoped(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> (Option<f32>, Vec<FlightPass>) {
        self.flight_scoped_contacts_impl(cell, from, to, glass)
    }

    /// The flat twin of [`Self::segment_flight_contacts_scoped`] (no cel scope).
    pub fn segment_flight_contacts(&self, from: V3, to: V3, glass: bool) -> (Option<f32>, Vec<FlightPass>) {
        self.flight_contacts_impl(from, to, true, true, glass)
    }

    fn flight_scoped_contacts_impl(&self, cell: Option<usize>, from: V3, to: V3, glass: bool) -> (Option<f32>, Vec<FlightPass>) {
        let Some(cell) = cell else { return self.segment_flight_contacts(from, to, glass) };
        // An out-of-range cell is a caller bug: the flat answer is the conservative fallback (the
        // scoped actor queries instead test nothing — their callers keep a valid `bond.cel`).
        let in_range = self.scope.as_ref().is_some_and(|sc| cell < sc.graph.cells.len());
        if !in_range { return self.segment_flight_contacts(from, to, glass); }
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to)) else { return self.segment_flight_contacts(from, to, glass) };
        let d = sub(to, from);
        let mut best = None::<f32>;
        let mut pass: Vec<FlightPass> = Vec::new();
        {
            let stat = &self.stat;
            for r in &runs {
                let o = &stat.objects[*r as usize];
                let host = HitHost::Cel(Some(u32::MAX - *r));
                for k in o.tris.clone() {
                    let is_pass = stat.bullet_pass(k);
                    let is_glass = glass && stat.mats[k] & 0x3f == 0x10;
                    let t = &stat.tris[k];
                    let Some(tt) = ray_tri_t(from, d, t) else { continue };
                    if is_pass || is_glass {
                        if best.is_none_or(|b| tt < b) {
                            pass.push(FlightPass { t: tt, normal: tri_normal(t), mat: stat.mats[k], host });
                        }
                    } else if best.is_none_or(|b| tt < b) {
                        best = Some(tt);
                    }
                }
            }
        }
        let dynamic = self.dynamic.read().unwrap();
        for g in [&self.missile, &dynamic.geo] {
            for o in along(g, from, to) {
                for k in o.tris.clone() {
                    let is_pass = g.bullet_pass(k);
                    let is_glass = glass && g.mats[k] & 0x3f == 0x10;
                    let t = &g.tris[k];
                    let Some(tt) = ray_tri_t(from, d, t) else { continue };
                    if is_pass || is_glass {
                        if best.is_none_or(|b| tt < b) {
                            pass.push(FlightPass { t: tt, normal: tri_normal(t), mat: g.mats[k], host: HitHost::Cel(None) });
                        }
                    } else if best.is_none_or(|b| tt < b) {
                        best = Some(tt);
                    }
                }
            }
        }
        drop(dynamic);
        pass.retain(|p| best.is_none_or(|b| p.t < b));
        pass.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
        let scope_runs = |h: &mut HitHost| if let HitHost::Cel(Some(k)) = h { let kk = *k; *h = HitHost::Cel(self.run_cell((u32::MAX - kk) as usize)); };
        for p in &mut pass { scope_runs(&mut p.host); }
        (best, pass)
    }

    /// The actor-capsule portal test (`Intersect_Portal`'s 0x800 path [M 0x1ea7b8]: the point on the
    /// capsule's segment closest to the portal's +0x70 reference point, then that point's distance to
    /// the portal's two triangles against radius × 1.5). The reference point is the portal's CENTRE —
    /// the 4 corners' average `build_alloc_portal` 0x1c8928 stores at +0x70 — not a corner
    /// (fix-08-collision2: corner 0 sat a doorway's height away from the capsule's band and missed the
    /// crossing, dropping the neighbouring cel's walls out of the straddle set — the 01 escort wedge).
    fn capsule_portal_hit(a: V3, b: V3, r: f32) -> impl FnMut(&ScopePortal) -> bool {
        move |p: &ScopePortal| {
            let mut hit = false;
            for t in &p.tris {
                // The closest point on the capsule's segment (HITTEST+0x20..+0x30) to portal+0x70
                // [M 0x1ea7b8's 0x800 branch: the clamped projection against the stored centre].
                let q = closest_on_segment(a, b, p.centre);
                let (cp, _) = closest_on_triangle(q, t);
                let d = sub(q, cp);
                if dot(d, d) < (r * 1.5) * (r * 1.5) { hit = true; break; }
            }
            hit
        }
    }

    /// The ray portal test (`Intersect_Portal`'s 0x201 path [M 0x1ea7b8]: `Collide_RayTriangle` over
    /// the portal's two triangles — a hit on either straddles).
    fn ray_portal_hit(from: V3, to: V3) -> impl FnMut(&ScopePortal) -> bool {
        move |p: &ScopePortal| p.tris.iter().any(|t| seg_tri_hit(from, to, t))
    }

    /// The actor capsule against the straddle cells' static geometry (`capsule_push` over the cel
    /// scope; falls back to the flat world when there is no scope or the query's cell is unmapped).
    pub fn capsule_push_scoped(&self, cell: Option<usize>, a: V3, b: V3, r: f32, top_guard: bool, ref_v: V3) -> (V3, bool) {
        self.capsule_push_scoped_impl(cell, a, b, r, top_guard, false, ref_v, true)
    }

    /// A guard's body query (`NDrone2_Collision` 0x140e90): HITTEST shape +0x94 = 0x800 and filter
    /// mask +0x98 = 0 [M 0x140e90:62, :79-85] — the same pick the player's walk capsule runs
    /// (Player_Collision 0x194df0:88/205 write the same 0 / 0x800), so `Collide_Pick` 0x1eb320 takes
    /// the straddled cels' own collision (mask & 0x40 clear) and their linked objects (mask & 0x10
    /// clear), and `Intersect_CylGeom` 0x109da0 pushes the capsule out of each. The sum is the
    /// HITTEST+0x10 DeltaP `Drone_CollisionHandler` 0x140968:204-208 adds to obj+0x30 (drone+0x3E0).
    /// The object-hit log is NOT fed: that log is the player's hurt-plane delivery.
    pub fn drone_body_push(&self, cell: Option<usize>, a: V3, b: V3, r: f32) -> V3 {
        // No cel: HITTEST+0x80 is the obj+0x20 cel (`NDrone2_Collision` 0x140e90 copies it to
        // drone+0x450) and `Collide_Pick` 0x1eb320 returns at once when it is null [M :41-43].
        // The flat-world builders (no scope) test everything.
        if cell.is_none() && self.has_scope() { return [0.0; 3]; }
        self.capsule_push_scoped_impl(cell, a, b, r, false, false, [0.0; 3], false).0
    }

    /// The walk pass's own query (level-14-landing-float): identical to `capsule_push_scoped`
    /// with the failed-ref up-facing hold skip on (see `capsule_tri_contact`'s walk_flat_hold).
    pub fn capsule_push_scoped_hold(&self, cell: Option<usize>, a: V3, b: V3, r: f32, top_guard: bool, hold: bool, ref_v: V3) -> (V3, bool) {
        // real-health-00agent-14-landing: the hold flag is the CALLER's scope now — the walk
        // pass gates it on NF_HOLD_SKIP (off by default = master behaviour everywhere; the
        // merged-tree A/B measured the skip's cost on this stream: the pit-band jump's east
        // gate rides master's small-mag tail and the skip as scoped loses it at tick 1260).
        self.capsule_push_scoped_impl(cell, a, b, r, top_guard, hold, ref_v, true)
    }

    fn capsule_push_scoped_impl(&self, cell: Option<usize>, a: V3, b: V3, r: f32, top_guard: bool, walk_flat_hold: bool, ref_v: V3, log_hurt: bool) -> (V3, bool) {
        let Some(cell) = cell else { return self.capsule_push_impl(a, b, r, top_guard, walk_flat_hold, ref_v) };
        let Some(runs) = self.scoped_runs(cell, &mut Self::capsule_portal_hit(a, b, r)) else { return self.capsule_push_impl(a, b, r, top_guard, walk_flat_hold, ref_v) };
        let dynamic = self.dynamic.read().unwrap();
        let (mut a, mut b) = (a, b);
        // ref_v = the caller's HITTEST+0x50 lifetime push accumulator (the radial arm's ref — see
        // capsule_tri_contact).
        let mut total = [0f32; 3];
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        let stat = &self.stat;
        let mut test = |t: &[V3; 3], mat: u8, pl: [f32; 4], nopush: bool, a: &mut V3, b: &mut V3, total: &mut V3, walkable: &mut bool, pick: &mut bool| {
                capsule_tri_contact_p(t, mat, a, b, r, grow, total, walkable, pick, top_guard, walk_flat_hold, ref_v, Some(pl), nopush);
        };
        for r in runs {
            let o = &stat.objects[r as usize];
            if !(0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) {
                let before = total;
                for k in o.tris.clone() { test(&stat.tris[k], stat.body_mat(k), stat.plane(k), stat.pass[k], &mut a, &mut b, &mut total, &mut walkable, &mut pick); }
                // The object-hit log (level-05-basin-floor-4): a run whose contact moved the
                // push accumulator is the collide pass's hit — the folded hurt planes deliver
                // their damage through it (the sim maps the push ordinal via `stat_hurts`).
                // u32::MAX when the world is not chunk-built (the test builders) — no pair to
                // deliver, the sim ignores it.
                if log_hurt && total != before {
                    let owner = stat.owners.get(r as usize).copied().unwrap_or(u32::MAX);
                    self.hurt_hits.lock().unwrap().push(owner as u64);
                }
            }
        }
        // The per-tick dynamic set (the doors, the SS objects, the panes, the gated hurt
        // planes): one object per shape-bearing part, `movers` 1:1 (set_dynamic pushes them
        // together) — the same linear walk `pane_push` runs, with each part's id so the
        // HURT_PART planes' contacts land in the object-hit log exactly once.
        for (oi, o) in dynamic.geo.objects.iter().enumerate() {
            if (0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) { continue; }
            let id = dynamic.movers[oi].0;
            let Some(nopush) = dynamic.body_gate(oi) else { continue };
            let before = total;
            for k in o.tris.clone() { test(&dynamic.geo.tris[k], dynamic.geo.body_mat(k), dynamic.geo.plane(k), nopush, &mut a, &mut b, &mut total, &mut walkable, &mut pick); }
            if log_hurt && id & HURT_PART != 0 && total != before { self.hurt_hits.lock().unwrap().push(id); }
        }
        (total, walkable)
    }

    /// A guard's body query against the panes: kind 0x800 with mask 0 [M NDrone2_Collision
    /// 0x140e90:62, :79-85], the push `Drone_CollisionHandler` 0x140968 adds to obj+0x30 (+0x3E0, the
    /// HITTEST+0x10 accumulator). The spine is `a -> b`, radius `r`. Panes only: the port's guards
    /// take the rest of the world from `Drone::move_by`'s ray probe. Returns the push and the
    /// `Breaks` index of the last pane that pushed: the pair `Collide_Update` 0x1ea398 mirrors onto
    /// the pane's own contact list.
    pub fn pane_push(&self, a: V3, b: V3, r: f32) -> (V3, Option<usize>) {
        let dynamic = self.dynamic.read().unwrap();
        let (mut a, mut b) = (a, b);
        let (mut total, mut walkable, mut pick, mut pane) = ([0f32; 3], false, false, None);
        let grow = r + 0.1;
        for ((o, (id, _, _)), &fl) in dynamic.geo.objects.iter().zip(&dynamic.movers).zip(&dynamic.flags) {
            if id & PANE_PART == 0 || !pick_admits(QUERY_BODY, fl) { continue; }
            if (0..3).any(|k| o.hi[k] < a[k].min(b[k]) - grow || o.lo[k] > a[k].max(b[k]) + grow) { continue; }
            for k in o.tris.clone() {
                let before = total;
                capsule_tri_contact(&dynamic.geo.tris[k], dynamic.geo.mats[k], &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, false, false, [0.0; 3]);
                if total != before { pane = Some((id & !PANE_PART) as usize); }
            }
        }
        (total, pane)
    }

    /// The static-only, single-cel cylinder push the rigid-body sweep drives:
    /// `Collide_CylinderIntersect` 0x1ecc00 walks the pick's cel nodes and `Collide_Intersect`
    /// 0x1ebaa8:296-345 runs `Intersect_CylGeom` 0x109da0 per cel node with h+0x88 =
    /// *(cel+0x38) — the cel's own static coll data (the pick's 0x10 flag skips dynamic
    /// objects [M 0x1eb8f8]). The per-triangle push math is the ported `capsule_tri_contact`
    /// (the same `Intersect_CylGeom` core the player pick drives); the moving-object geo is
    /// deliberately not tested (the port's `dynamic` geo is the door/lift set — a different
    /// candidate class the game's body pick never adds). Returns the accumulated push for
    /// this cel's geometry, `0` on a miss (the node stays at 1e8 [M 0x1ebaa8:187]).
    pub fn rb_cyl_push_cell(&self, cell: usize, a: V3, b: V3, r: f32, ref_v: V3) -> V3 {
        let Some(runs) = self.scoped_runs(cell, &mut Self::capsule_portal_hit(a, b, r)) else { return [0.0; 3] };
        let (mut a, mut b) = (a, b);
        let mut total = [0f32; 3];
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        let stat = &self.stat;
        for run in runs {
            let o = &stat.objects[run as usize];
            if !(0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) {
                for k in o.tris.clone() { capsule_tri_contact_p(&stat.tris[k], stat.body_mat(k), &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, false, false, ref_v, Some(stat.plane(k)), stat.pass[k]); }
            }
        }
        total
    }

    /// The game's pick-contact grounded signal for the actor capsule: whether any contact this
    /// query resolves sets the pick bit the game grounds on (`Player_FeetOnPoint` 0x194188:176-185
    /// sets `obj+0x60 |= 8` when `HITTEST+0x9c != 0`; the bit is ORed in per real contact by
    /// `Collide_Intersect` 0x1ebaa8 tail 0x1ec138-0x1ec150 and set by `Intersect_CylGeom`
    /// 0x10a72c-0x10a734). Scoped like `capsule_push_scoped`; falls back to the flat world.
    /// Runs UNGUARDED (`top_guard = false`): the game's bit block rides the head-on re-push
    /// path, which master's swim push-tail guard explicitly does not gate.
    ///
    /// `pick_ref_y` is the caller's `HITTEST+0x50` accumulator (Bond.pick_ref[1]). The bit's
    /// dot2 gate [M Intersect_CylGeom 0x109da0 disasm 0x10a664-0x10a6a0: `dot(+0x50 − (B + push),
    /// axis) < 0`] is pass-global: +0x50 is the lifetime DeltaP accumulator [M Collide_Intersect
    /// 0x1ebaa8:353-373; no static writer — the full-.text sdc2/sw scan], and the tick's own
    /// pushes appear on BOTH operands (the accumulator already includes them, and the resolved
    /// bottom B+push carries the same adds), so per contact dot2 collapses to
    /// `acc_y < b_pre_y` with b_pre = the pass's starting bottom — the world-y comparison that
    /// kills the arm on low/negative-floor levels and keeps it on high ones. dot3
    /// (0x10a6a8-0x10a734, `normalize(R)·axis < 0.7`) is vacuous once dot2 holds
    /// (R·axis < 0 ⟹ R·axis/|R| < 0) and is not ported as a separate test.
    pub fn capsule_pick_contact_scoped(&self, cell: Option<usize>, a: V3, b: V3, r: f32, pick_ref_y: f32, ref_v: V3) -> bool {
        let b_pre_y = b[1];
        let Some(cell) = cell else { return self.capsule_pick_contact(a, b, r, pick_ref_y, ref_v) };
        let Some(runs) = self.scoped_runs(cell, &mut Self::capsule_portal_hit(a, b, r)) else { return self.capsule_pick_contact(a, b, r, pick_ref_y, ref_v) };
        let dynamic = self.dynamic.read().unwrap();
        let (mut a, mut b) = (a, b);
        let mut total = [0f32; 3];
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        let stat = &self.stat;
        for run in runs {
            let o = &stat.objects[run as usize];
            if !(0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) {
                for k in o.tris.clone() { capsule_tri_contact_p(&stat.tris[k], stat.body_mat(k), &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, false, false, ref_v, Some(stat.plane(k)), stat.pass[k]); }
            }
        }
        {
            let g = &dynamic.geo;
            for (oi, o) in g.objects.iter().enumerate() {
                if (0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) { continue; }
                let Some(nopush) = dynamic.body_gate(oi) else { continue };
                for k in o.tris.clone() { capsule_tri_contact_p(&g.tris[k], g.body_mat(k), &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, false, false, ref_v, Some(g.plane(k)), nopush); }
            }
        }
        // dot2 pass-global [M 0x10a66c-0x10a6a0; the collapse argument in the doc above]: the
        // bit needs the resolved bottom ABOVE the +0x50 accumulator's y.
        pick && pick_ref_y < b_pre_y
    }

    /// The flat-world `capsule_pick_contact_scoped` (no cel scope).
    pub fn capsule_pick_contact(&self, a: V3, b: V3, r: f32, pick_ref_y: f32, ref_v: V3) -> bool {
        let b_pre_y = b[1];
        let (mut a, mut b) = (a, b);
        let mut total = [0f32; 3];
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        self.near_actor_p(lo, hi, |t, mat, pl, nopush| {
            capsule_tri_contact_p(t, mat, &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, false, false, ref_v, Some(pl), nopush);
        });
        pick && pick_ref_y < b_pre_y
    }

    /// The floor ray against the straddle cells' static geometry (the walk's `segment_hit`).
    pub fn segment_hit_scoped(&self, cell: Option<usize>, from: V3, to: V3) -> Option<(f32, V3)> {
        let Some(cell) = cell else { return self.segment_hit(from, to) };
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to)) else { return self.segment_hit(from, to) };
        let d = sub(to, from);
        let mut best = None::<(f32, V3)>;
        let stat = &self.stat;
        // The water planes (mat 0xE) never ground the player — the same rule as the flat
        // grounding ray `segment_hit` (the cel scoping of `Player_FeetOnPoint` 0x194188 [M]; see
        // `capsule_push`). G-052's bucket alignment put 07000002's pond surface in the pond cel's
        // own bucket, which the bank's floor ray straddles, so the scoped ray must drop it too.
        for r in runs {
            let o = &stat.objects[r as usize];
            for k in o.tris.clone() {
                if stat.mats[k] & 0x3f == 0xE { continue; }
                let t = &stat.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b.0) {
                    let n = cross(e1, e2);
                    let l = dot(n, n).sqrt().max(1e-12);
                    best = Some((tt, [n[0] / l, n[1] / l, n[2] / l]));
                }
            }
        }
        let dynamic = self.dynamic.read().unwrap();
        let (blo, bhi) = box_of(from, to);
        for o in overlapping(&dynamic.geo, blo, bhi) {
            for k in o.tris.clone() {
                let t = &dynamic.geo.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b.0) {
                    let n = cross(e1, e2);
                    let l = dot(n, n).sqrt().max(1e-12);
                    best = Some((tt, [n[0] / l, n[1] / l, n[2] / l]));
                }
            }
        }
        best
    }

    /// The first static hit of `from → to` in `cell`'s OWN scope bucket — the port's reading of
    /// `Collide_RayIntersect` (0x1ec690)'s owner filter: the query is handed the candidate cel
    /// (`build_FindCel` 0x1c8cb0's tie-break passes each candidate as the cel argument with obj
    /// lists 0 and flags 1 [M disasm 0x1c900c: a3 = 0, stack0 = 0, t2 = 1, t3 = 0x90]), and the
    /// post-pass exact-tests a static hit only when `HITDATA+0x54` (the static-geometry cel
    /// [M docs/fields/hitdata-spawner-ally.md:41, writer `Collide_Pick` 0x1eb320: `sw $s3, 0x54`
    /// = the walked chain node]) equals the passed cel [M disasm 0x1ec784-0x1ec794: hit+0x54 vs
    /// HITTEST+0x80]. So the ray sees the candidate's OWN chain geometry — the straddle collects
    /// neighbour cels' nodes but the filter rejects every one of them. No `always` runs: the game
    /// leaves unlinked objects untested. Static only: the dynamic-object hits carry +0x54 = 0 and
    /// pass the game's filter, but the port's dynamic set is not cel-keyed (Bond's own parts
    /// would tie both candidates) — a documented deviation [S].
    /// `None` = no scope, the cell is unmapped, or nothing in the cel's own set is hit.
    pub fn segment_hit_cell(&self, cell: usize, from: V3, to: V3) -> Option<(f32, V3)> {
        let sc = self.scope.as_ref()?;
        let runs = sc.cells.get(cell)?;
        let d = sub(to, from);
        let mut best = None::<(f32, V3)>;
        let stat = &self.stat;
        // perf-240g: an object whose bounds (its triangles' exact vertex box, `push_kept` /
        // `chunk`) miss the segment's box cannot hold a hit — a hit point lies on the segment and
        // in the triangle. The boxes are padded far past the test's rounding (absolute 1e-3 plus
        // 1e-4 of the largest coordinate involved, against an error of a few float ulps of it), so
        // only objects with no possible hit are skipped and the result is the same.
        let (slo, shi) = ([0, 1, 2].map(|k| from[k].min(to[k])), [0, 1, 2].map(|k| from[k].max(to[k])));
        let big = (0..3).fold(0.0f32, |m, k| m.max(from[k].abs()).max(to[k].abs()));
        for r in runs {
            let o = &stat.objects[*r as usize];
            let scale = (0..3).fold(big, |m, k| m.max(o.lo[k].abs()).max(o.hi[k].abs()));
            let pad = 1e-3 + 1e-4 * scale;
            if (0..3).any(|k| o.hi[k] + pad < slo[k] || o.lo[k] - pad > shi[k]) { continue; }
            for k in o.tris.clone() {
                let t = &stat.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b.0) {
                    let n = cross(e1, e2);
                    let l = dot(n, n).sqrt().max(1e-12);
                    best = Some((tt, [n[0] / l, n[1] / l, n[2] / l]));
                }
            }
        }
        best
    }

    /// The closest distance from `p` to `cell`'s OWN scoped static triangles plus the unmapped
    /// `always` runs — `Collide_SphereIntersect` (0x1ec940)'s per-cel closest hit the way the chain
    /// builder `build_link_objects_to_rooms` (0x1c9150) uses it: a sphere at `p` with a containing
    /// radius (4001), the query scoped so hits outside the queried cel read 1e8 while hits whose
    /// cel is 0 (unmapped instances — the port's `always` runs) still intersect. fix-portal5: this
    /// orders the candidate rooms of a generic's chain hang by their nearest collision point.
    /// `None` = no scope or the cell is unmapped.
    pub fn closest_point_scoped(&self, cell: usize, p: V3) -> Option<f32> {
        let sc = self.scope.as_ref()?;
        let runs = sc.cells.get(cell)?;
        let stat = &self.stat;
        let mut best: Option<f32> = None;
        for r in runs.iter().chain(sc.always.iter()) {
            let o = &stat.objects[*r as usize];
            // Bounding reject: the run's box against the best distance so far.
            let slack = best.unwrap_or(f32::MAX);
            if (0..3).any(|k| p[k] < o.lo[k] - slack || p[k] > o.hi[k] + slack) { continue; }
            for k in o.tris.clone() {
                let (cp, _) = closest_on_triangle(p, &stat.tris[k]);
                let d = sub(cp, p);
                let dist = dot(d, d).sqrt();
                if best.is_none_or(|b| dist < b) { best = Some(dist); }
            }
        }
        best
    }

    /// The move segment against one cell's portals — `Cel_ObjectLeftCel` 0x1e0d58 [M]: the segment
    /// `from→to` against each portal quad the cell participates in (the portal chain at `cel+0x28`),
    /// two `Collide_RayTriangle` tests per quad (the 0,1,2 / 0,2,3 split, `Index_189`), a hit within
    /// the segment returns the portal's OTHER cell. The caller relinks to it BEFORE the bbox keep
    /// runs, so a crossing wins even while the new position is still inside the old cell's box.
    pub fn cel_portal_dest(&self, cell: usize, from: V3, to: V3) -> Option<usize> {
        let sc = self.scope.as_ref()?;
        let dir = sub(to, from);
        let hit = |tri: [V3; 3]| -> bool {
            // Möller–Trumbore over the move segment [0, 1], both sides (the game's RayTriangle has
            // no back-face skip here — `Cel_ObjectLeftCel` 0x1e0d58:95-108 tests the quad twice).
            let e1 = sub(tri[1], tri[0]);
            let e2 = sub(tri[2], tri[0]);
            let pv = [dir[1] * e2[2] - dir[2] * e2[1], dir[2] * e2[0] - dir[0] * e2[2], dir[0] * e2[1] - dir[1] * e2[0]];
            let det = dot(e1, pv);
            if det.abs() < 1e-12 { return false; }
            let inv = 1.0 / det;
            let tv = sub(from, tri[0]);
            let u = dot(tv, pv) * inv;
            if !(-1e-9..=1.0 + 1e-9).contains(&u) { return false; }
            let qv = [tv[1] * e1[2] - tv[2] * e1[1], tv[2] * e1[0] - tv[0] * e1[2], tv[0] * e1[1] - tv[1] * e1[0]];
            let v = dot(dir, qv) * inv;
            if !(-1e-9..=1.0 + 1e-9).contains(&v) || u + v > 1.0 + 2e-9 { return false; }
            let t = dot(e2, qv) * inv;
            (0.0..=1.0).contains(&t)
        };
        for p in &sc.graph.portals {
            let dest = if p.a == cell { p.b } else if p.b == cell { p.a } else { continue };
            let c = &p.tris;
            if hit(c[0]) || hit(c[1]) { return Some(dest); }
        }
        None
    }

    /// `build_point_in_bounding_box` 0x1c9500 [M]: the inclusive bbox test over one runtime cel
    /// (`cel+0x40..0x58`). `None` cell → false.
    pub fn cel_contains(&self, cell: Option<usize>, p: V3) -> bool {
        let Some(cell) = cell else { return false };
        self.scope.as_ref().and_then(|sc| sc.graph.cells.get(cell))
            .is_some_and(|(lo, hi)| (0..3).all(|k| lo[k] <= p[k] && p[k] <= hi[k]))
    }

    /// `build_FindCel` 0x1c8cb0 [M] over the scope graph: the containing ROOM cels (`cel+0x3c &
    /// 0x40000`, cap 0x40 — `CelListCount_154`), then the game's tie-break when several contain the
    /// point: per candidate a collision raycast up (length `len`, 256 first, then the best-so-far
    /// distance) and down (length `min(up hit, len)`), both scoped to the CANDIDATE'S OWN geometry
    /// (`Collide_RayIntersect`'s cel argument + owner filter 1 — `segment_hit_cell`); the nearest
    /// hit distance wins (`if hit->0xc < fVar11`), and with no hit at all the FIRST candidate
    /// stands (0x1c8cb0's tail `return CelList_153`). One candidate returns directly [M
    /// `if (CelListCount_154 != 1)` guards the tie-break]; none returns NULL.
    /// `NDrone2_FindCel` (0x149a80): the shared candidate search + tie-break this reimplements.
    pub fn find_cel(&self, p: V3) -> Option<usize> {
        self.find_cel_report(p).0
    }

    /// `find_cel` plus what the census and the tie-break tests read: the candidate count (the
    /// game's `CelListCount_154`) and the candidate cells in `gbl_room_cels` order.
    pub fn find_cel_report(&self, p: V3) -> (Option<usize>, Vec<usize>) {
        let Some(sc) = self.scope.as_ref() else { return (None, Vec::new()) };
        let mut cands: Vec<usize> = Vec::new();
        for (i, (lo, hi)) in sc.graph.cells.iter().enumerate() {
            if !sc.graph.room.get(i).copied().unwrap_or(false) { continue; }
            if (0..3).all(|k| lo[k] <= p[k] && p[k] <= hi[k]) {
                cands.push(i);
                if cands.len() >= 0x40 { break; }
            }
        }
        if cands.len() <= 1 { return (cands.first().copied(), cands); }
        let mut best: Option<(usize, f32)> = None;
        for &i in &cands {
            let len = best.map_or(256.0, |(_, d)| d);
            let up = self.segment_hit_cell(i, p, [p[0], p[1] + len, p[2]]).map(|(t, _)| t * len);
            let dlen = up.map_or(len, |ud| ud.min(len));
            let down = self.segment_hit_cell(i, p, [p[0], p[1] - dlen, p[2]]).map(|(t, _)| t * dlen);
            match (up, down) {
                (None, None) => continue,
                (a, b) => {
                    let d = a.iter().chain(b.iter()).copied().fold(f32::MAX, f32::min);
                    if best.map_or(true, |(_, bd)| d < bd) { best = Some((i, d)); }
                }
            }
        }
        (Some(best.map_or(cands[0], |(i, _)| i)), cands)
    }

    /// The player object's per-tick cel relink — `control_handle_cel_change` 0x133288 [M] as the
    /// movement handler's moved pass runs it (`Control_BuildWorldSph` then the change): the move
    /// segment `prev→pos` crossed a portal of the current cel → that portal's other cell
    /// (`Cel_ObjectLeftCel` 0x1e0d58); else `pos` still inside the current cel's box → keep
    /// (`build_point_in_bounding_box` 0x1c9500); else `build_LinkToRoom` 0x1c9680 → `build_FindCel`
    /// 0x1c8cb0 AT THE WORLD-SPHERE CENTRE (`obj+0x80`, `Control_BuildWorldSph` 0x133070 — the
    /// model's local sphere centre through the object matrix, `Bond::sphere_centre`) with the
    /// raycast tie-break; a FindCel miss leaves the object unlinked (`build_LinkToRoom` returns 0
    /// without linking — `Player_InWater` 0x195e50 reads `*(obj+0x20) == 0` → no water).
    /// Deviation [S], cited: the game's `build_LinkToRoom` 0x1c9680:41-45 passes obj+0x80..0x8c (the
    /// world-sphere centre, 0.1267 below the player position [L ee_start_05 M_CONTROL+0x80]); the port
    /// passes POS — the caller's `centre` argument — because the port's per-cell bucket attribution
    /// (`build_scoped`) is coarser than the game's per-cel chains, and at the 07000001 seam the
    /// 0.1267-shorter down-ray flips the tie-break to a root whose bucket misses the floor under Bond
    /// (fix-08-collision2's traced 01 pin, kept green). `find_cel` itself is the game's.
    /// `build_LinkToRoom` 0x1c9680's relink. The game's per-cel object list is an intrusive
    /// doubly-linked list the movers maintain by hand — `control_unlink_object` 0x134608
    /// (next/prev splice at obj+0xC/+0x8, then +0x20/+0xC/+0x8 cleared [M 0x134608:4-11], 18
    /// call sites from `control_delete_object` 0x133178 to `MP_ReSpawn` 0x185368) — which the
    /// port's `Vec`-of-objects model replaces by re-deriving the SAME membership per tick here:
    /// storage differs, membership does not — the relink logic above is the game's own
    /// ([M control_handle_cel_change 0x133288 / build_LinkToRoom 0x1c9680 / Cel_ObjectLeftCel
    /// 0x1e0d58 / build_point_in_bounding_box 0x1c9500]) and the walkreal battery pins the
    /// resulting cel attributions on every level.
    pub fn player_cel_relink(&self, cur: Option<usize>, prev: V3, pos: V3, centre: V3) -> Option<usize> {
        if let Some(cell) = cur {
            if let Some(dest) = self.cel_portal_dest(cell, prev, pos) { return Some(dest); }
            if self.cel_contains(Some(cell), pos) { return Some(cell); }
        }
        self.find_cel(centre)
    }

    /// The out-of-cel recovery — `control_handle_cel_change` 0x133288's default arm (the tail the
    /// type-2 drone case falls through to in SP): for an object that was LINKED to `cell`, left
    /// that cel's box (`build_point_in_bounding_box` 0x1c9500 miss) with no portal crossing
    /// (`Cel_ObjectLeftCel` 0x1e0d58 miss) and no `build_FindCel` 0x1c8cb0 hit at the retry
    /// (`build_LinkToRoom` 0x1c9680 → 0), the position resets to `obj+0x40` (the move segment's
    /// from — the caller's `prev`) and each axis clamps into the OLD cel's box `cel+0x40..0x58`
    /// minus the world-sphere radius: `if v >= min + r → min(v, max − r) else v := min + r` — the
    /// else branches PULL IN from the low edge, the then branches cap at the high edge [M
    /// 0x133288:186-221: x 0x40/0x50, y 0x44/0x54, z 0x48/0x58, r = obj+0x8C; the recovered vector
    /// is copied to obj+0x70 and obj+0xC0, the object relinks into the old cel's list, and the
    /// channels refresh]. `None` cell stays `None` — the unlinked retry path (0x133288:63-73)
    /// returns without any recovery [M]. The guard bit `obj+0xF0 & 0x20` is clear for the player
    /// [S: the measured recovery runs on Bond]. Measured [D live]: the (12.0, 6.3, −32) teleport on
    /// 07000003 returns Bond to the pre-teleport position (the level start) inside 1 s, and the
    /// (16.5, 6.3, −33) teleport lands standing at x 15.99 = cel 8's max x 17.04 − 1.0576 — the
    /// radius [`Bond::SPHERE_RADIUS` L ee_start_05 M_CONTROL+0x8C] — with the ground disc (r 0.4)
    /// reaching back onto the floor edge at x 15.59.
    pub fn out_of_cel_recovery(&self, cur: Option<usize>, prev: V3, radius: f32) -> Option<(usize, V3)> {
        let cell = cur?;
        let sc = self.scope.as_ref()?;
        let (lo, hi) = sc.graph.cells.get(cell).copied()?;
        let clamp = |v: f32, mn: f32, mx: f32| if v < mn + radius { mn + radius } else { v.min(mx - radius) };
        Some((cell, [
            clamp(prev[0], lo[0], hi[0]),
            clamp(prev[1], lo[1], hi[1]),
            clamp(prev[2], lo[2], hi[2]),
        ]))
    }

    /// The take's LOS ray: the straddle cells' static geometry, the 0x1000 missile cage excluded
    /// (`Collide_Pick`'s bit-0x20 skip, flags 0x721 [M 0x1eb480-0x1eb49c + 0x18e148:213-214]) and the
    /// surface classes the take's query-type filter skips — `Collide_Intersect` 0x1ebaa8's tail: the
    /// HITTEST+0x98 bit 0x1 (0x721 carries it) drops every hit whose surface byte's low 6 bits are
    /// 0xd or 0xe (`(byte & 0x3f) - 0xd < 2`).
    pub fn segment_take_scoped(&self, cell: Option<usize>, from: V3, to: V3) -> Option<f32> {
        let Some(cell) = cell else { return self.segment_actor(from, to) };
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to)) else { return self.segment_actor(from, to) };
        let d = sub(to, from);
        let mut best = None::<f32>;
        let stat = &self.stat;
        for r in runs {
            let o = &stat.objects[r as usize];
            for k in o.tris.clone() {
                let m = stat.mats[k];
                if (m as u32 & 0x3f).wrapping_sub(0xd) < 2 { continue; }
                let t = &stat.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b) { best = Some(tt); }
            }
        }
        let dynamic = self.dynamic.read().unwrap();
        let (blo, bhi) = box_of(from, to);
        for o in overlapping(&dynamic.geo, blo, bhi) {
            for k in o.tris.clone() {
                let t = &dynamic.geo.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b) { best = Some(tt); }
            }
        }
        best
    }

    /// First hit along the segment `from → to` as a fraction in [0, 1] (Möller–Trumbore). One-sided
    /// like every game ray test [M Intersect_RayGeom 0x10a8c8:168: `n·dir >= 0` skips the triangle].
    /// The game's ray query returns a LINKED LIST of HITDATA nodes from a fixed pool
    /// (`Coll_AddHitToList` 0x1ede68 cuts a 0x60-byte node from the LList pool 0x34B7B0,
    /// links it at the head, stores cel at +0x54 / obj at +0x58 [M 0x1ede68:4-24];
    /// `Collide_FreeHitList` 0x1ede00 walks the list back into the pool [M :4-14] — 37
    /// consumers from `Bullet_update` to `control_delete_object`). The port returns the first
    /// fraction and frees implicitly — no pool, no node list [S].
    pub fn segment(&self, from: V3, to: V3) -> Option<f32> {
        self.segment_in_sets(from, to, true)
    }

    /// The bullet-family segment: `segment` MINUS every hit whose hit-data would carry the pass
    /// flag (the glist node's flags bit 0x40 or the surface byte's bit 0x40). The game's bullet
    /// queries run HITTEST+0x98 with bit 0x8 — the aim trace 0x20a/0x208 (`Player_WeaponInitBullet`
    /// 0x1a4bf0:154-159 [M]) and `Bullet_homing`'s LOS 8 (0x12f358:92 [M]) — and
    /// `Collide_Intersect` 0x1ebaa8 drops pass-flagged hits outright for them (fraction 1e8,
    /// disasm 0x1ebff0-0x1ec010), so the trace's first report is the first NON-pass surface and
    /// bullets fly through the flagged node (the 07000005 trees, glist flags 0x41 [D]).
    /// fix-foliage-bullets.
    pub fn segment_bullet(&self, from: V3, to: V3) -> Option<f32> {
        self.segment_in_sets_drop_pass(from, to, true, true)
    }

    /// The actor-class segment: static MINUS the 0x1000 missile cage, plus the dynamic set — the
    /// game's queries whose HITTEST+0x98 carries bit 0x20 skip the 0x1000-flagged nodes [M
    /// `Collide_Pick` 0x1eb320 disasm 0x1eb480-0x1eb49c, fix-objects2], and the take test's
    /// `Collide_LineOfSight` runs with flags 0x721 (bit 0x20 set) [M 0x18e148:214]. The flat
    /// `segment` (bullets/sight) still hits the cage. fix-safe08: the 07000008 safe take's LOS ray
    /// crossed the cage's hidden wall beside the safe and refused every take.
    pub fn segment_actor(&self, from: V3, to: V3) -> Option<f32> {
        self.segment_in_sets(from, to, false)
    }

    /// The SIGHT-class segment: the masked ray behind the game's vision tests. The drone vision
    /// call runs `Collide_LineOfSight` whose last argument ORs 0xa27 into the caller's flags [M
    /// `DroneVision_CanSeeObjectFrom` 0x176f18:69-70 and 95-96 — the 0xa27 immediates at
    /// 0x176fec/0x1770b0 sit directly before both calls], and `Collide_LineOfSight` 0x1edf50
    /// forwards it as `Collide_RayIntersect`'s HITTEST+0x98 mask (disasm 0x1edf54 `ori t3,t1,4`
    /// — 0xa27 already carries bit 2, and `Collide_RayIntersect` 0x1ec690 stores arg7 at
    /// HITTEST+0x98). `Collide_Pick`/`Collide_Intersect` then drop, before a hit is reported:
    /// - the 0x1000-flagged nodes (mask bit 0x20) [M `Collide_Pick` 0x1eb320:149-152] — the port's
    ///   missile cage, the same skip `segment_actor` already ports;
    /// - any surface whose material byte carries 0x40 (mask bit 0x800) [M `Collide_Intersect`
    ///   0x1ebaa8:301];
    /// - materials 0xD and 0xE (mask bit 0x1: `(mat & 0x3f) - 0xd < 2`) [M 0x1ebaa8:311];
    /// - material 0x10 (mask bit 0x2) [M 0x1ebaa8:314];
    /// and still tests objects (mask bit 0x10 clear → `Collide_PickObj` runs [M 0x1eb320:314]).
    /// So unlike `segment_bullet` (mask bit 0x8: the NODE pass flag drops the hit) the sight ray
    /// drops only the 0x40 MATERIAL byte — the raw `segment` is strictly stricter, which is what
    /// blocked the 01 escort's stairwell peer (the game sees guard 2, the raw ray did not).
    pub fn segment_masked(&self, from: V3, to: V3) -> Option<f32> {
        let d = sub(to, from);
        let mut best = None::<f32>;
        let dynamic = self.dynamic.read().unwrap();
        for g in [&self.stat, &dynamic.geo] {
            let moving = std::ptr::eq(g, &dynamic.geo);
            for o in along(g, from, to) {
                if moving {
                    let i = (o as *const Object as usize - g.objects.as_ptr() as usize) / std::mem::size_of::<Object>();
                    if dynamic.movers.get(i).is_some_and(|m| m.0 & SIGHT_THROUGH_PART != 0) { continue; }
                }
                if dynamic.pane_flags(o).is_some_and(|fl| !pick_admits(LOS_GUARD_VISION, fl)) { continue; }
                for k in o.tris.clone() {
                    let m = g.mats[k];
                    let low = m & 0x3f;
                    if m & 0x40 != 0 || low == 0xd || low == 0xe || low == 0x10 { continue; } // the 0xa27 drops [M 0x1ebaa8:301/311/314]
                    let t = &g.tris[k];
                    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                    if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if det.abs() < 1e-12 { continue; }
                    let inv = 1.0 / det;
                    let s = sub(from, t[0]);
                    let u = dot(s, p) * inv;
                    if !(0.0..=1.0).contains(&u) { continue; }
                    let q = cross(s, e1);
                    let v = dot(d, q) * inv;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let tt = dot(e2, q) * inv;
                    if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b) { best = Some(tt); }
                }
            }
        }
        best
    }

    fn segment_in_sets(&self, from: V3, to: V3, with_missile: bool) -> Option<f32> {
        self.segment_in_sets_drop_pass(from, to, with_missile, false)
    }

    fn segment_in_sets_drop_pass(&self, from: V3, to: V3, with_missile: bool, drop_pass: bool) -> Option<f32> {
        self.segment_in_sets_drop_pass_glass(from, to, with_missile, drop_pass, false)
    }

    /// [`Self::segment_in_sets_drop_pass`] with the flight's glass pass: `glass` drops every
    /// surface-byte-0x10 hit (the game's contact walk passes glass for the rounds whose
    /// HITTEST+0x9a carries 0x20 [M Collide_Update 0x1ea398:216-229; Bullet_update 0x12e7b0
    /// disasm 0x12f048-0x12f058]).
    fn segment_in_sets_drop_pass_glass(&self, from: V3, to: V3, with_missile: bool, drop_pass: bool, glass: bool) -> Option<f32> {
        self.flight_contacts_impl(from, to, with_missile, drop_pass, glass).0
    }

    /// The flight trace WITH the pass contacts: the first solid fraction (the same nearest-of the
    /// flat walk returns, term for term) plus every pass-flagged or glass-pass contact nearer than
    /// it, in distance order — `Bullet_CollisionHandler` 0x12ce80's sorted walk. The stop comes out
    /// of the SAME per-triangle arithmetic as [`Self::segment_in_sets_drop_pass_glass`]; the pass
    /// entries are the contacts the walk used to swallow silently. bullet-pass-water.
    fn flight_contacts_impl(&self, from: V3, to: V3, with_missile: bool, drop_pass: bool, glass: bool) -> (Option<f32>, Vec<FlightPass>) {
        let d = sub(to, from);
        let mut best = None::<f32>;
        let mut pass: Vec<FlightPass> = Vec::new();
        let dynamic = self.dynamic.read().unwrap();
        // The stat set's run identity rides as Cel(Some(u32::MAX − run)) until the walk ends
        // (segment_surface_host's trick), then resolves once.
        let base = self.stat.objects.as_ptr() as usize;
        for o in along(&self.stat, from, to) {
            let run = (o as *const Object as usize - base) / std::mem::size_of::<Object>();
            let host = HitHost::Cel(Some(u32::MAX - run as u32));
            for k in o.tris.clone() {
                let is_pass = drop_pass && self.stat.bullet_pass(k);
                let is_glass = glass && self.stat.mats[k] & 0x3f == 0x10;
                let t = &self.stat.tris[k];
                let Some(tt) = ray_tri_t(from, d, t) else { continue };
                if is_pass || is_glass {
                    if best.is_none_or(|b| tt < b) {
                        pass.push(FlightPass { t: tt, normal: tri_normal(t), mat: self.stat.mats[k], host });
                    }
                } else if best.is_none_or(|b| tt < b) {
                    best = Some(tt);
                }
            }
        }
        if with_missile {
            for o in along(&self.missile, from, to) {
                for k in o.tris.clone() {
                    let is_pass = drop_pass && self.missile.bullet_pass(k);
                    let is_glass = glass && self.missile.mats[k] & 0x3f == 0x10;
                    let t = &self.missile.tris[k];
                    let Some(tt) = ray_tri_t(from, d, t) else { continue };
                    if is_pass || is_glass {
                        if best.is_none_or(|b| tt < b) {
                            pass.push(FlightPass { t: tt, normal: tri_normal(t), mat: self.missile.mats[k], host: HitHost::Cel(None) });
                        }
                    } else if best.is_none_or(|b| tt < b) {
                        best = Some(tt);
                    }
                }
            }
        }
        // The dynamic set's pane parts (`PANE_PART` ids) are not ray targets (see `PANE_PART`'s
        // doc: the game reaches pane contacts through its own query masks and the one reciprocal
        // contact per bullet per tick [M 0x1ea398:161-215], which the port's bounds loop serves;
        // master's perf-240g note above the flat walk); every other dynamic part is.
        for (i, o) in dynamic.geo.objects.iter().enumerate() {
            if dynamic.movers.get(i).is_some_and(|&(id, _, _)| id & PANE_PART != 0) { continue; }
            if !seg_box(from, d, o.lo, o.hi) { continue; }
            let host = dynamic.movers.get(i).map_or(HitHost::Cel(None), |&(id, _, m)| HitHost::Object(id, m));
            for k in o.tris.clone() {
                let is_pass = drop_pass && dynamic.geo.bullet_pass(k);
                let is_glass = glass && dynamic.geo.mats[k] & 0x3f == 0x10;
                let t = &dynamic.geo.tris[k];
                let Some(tt) = ray_tri_t(from, d, t) else { continue };
                if is_pass || is_glass {
                    if best.is_none_or(|b| tt < b) {
                        pass.push(FlightPass { t: tt, normal: tri_normal(t), mat: dynamic.geo.mats[k], host });
                    }
                } else if best.is_none_or(|b| tt < b) {
                    best = Some(tt);
                }
            }
        }
        drop(dynamic);
        pass.retain(|p| best.is_none_or(|b| p.t < b));
        pass.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
        // The winner's stat run resolves once (the same post-pass segment_surface_host uses).
        let scope_runs = |h: &mut HitHost| if let HitHost::Cel(Some(k)) = h { let kk = *k; *h = HitHost::Cel(self.run_cell((u32::MAX - kk) as usize)); };
        for p in &mut pass { scope_runs(&mut p.host); }
        (best, pass)
    }

    /// mp-perf-16: whether ANY triangle of the sets blocks `from → to` — the exact predicate
    /// `segment_in_sets_drop_pass(..).is_none()` evaluates (same sets, same pass drop, the same
    /// Möller–Trumbore arithmetic term for term), but it stops at the first blocking triangle
    /// instead of searching on for the nearest. The boolean callers (`line_of_sight`, the bots'
    /// sight lines) only ask "is there a hit", so the answer is bit-identical and the work is the
    /// prefix up to the first hit [S port optimisation].
    fn segment_blocked(&self, from: V3, to: V3, with_missile: bool, drop_pass: bool, pane_mask: Option<u32>) -> bool {
        self.segment_blocked_g(from, to, with_missile, drop_pass, false, pane_mask)
    }

    /// `segment_bullet_clear` that also sees through glass (surface byte 0x10): the stand-in for
    /// the renderer's "drawn" verdict (`View_AddObjects` 0x1e62d8 sets `obj+0xFC` from the cel/view
    /// walk, which no glass pane hides), so a guard walking behind a window counts as drawn.
    pub fn segment_sight_clear(&self, from: V3, to: V3) -> bool { !self.segment_blocked_g(from, to, true, true, true, None) }

    fn segment_blocked_g(&self, from: V3, to: V3, with_missile: bool, drop_pass: bool, glass: bool, pane_mask: Option<u32>) -> bool {
        let d = sub(to, from);
        let dynamic = self.dynamic.read().unwrap();
        let sets: [Option<&Geo>; 2] = [Some(&self.stat), with_missile.then_some(&self.missile)];
        for g in sets.into_iter().flatten() {
            // perf-240e: the grid's lazy near-to-far walk where the set has one (the same object
            // set, the answer independent of the order — `Geo::any_hit`), the scan otherwise.
            match g.any_hit(from, to, &mut |o| obj_blocks_g(g, o, from, d, drop_pass, glass)) {
                Some(true) => return true,
                Some(false) => {}
                None => { for o in along(g, from, to) { if obj_blocks_g(g, o, from, d, drop_pass, glass) { return true; } } }
            }
        }
        // The dynamic set: the objects ride in `movers` order, so the id rides the zip. A pane
        // part answers to `pane_mask`, the query's own HITTEST+0x98; a query with none skips it
        // (PANE_PART's note).
        for ((o, (id, _, _)), &fl) in dynamic.geo.objects.iter().zip(&dynamic.movers).zip(&dynamic.flags) {
            if !seg_box(from, d, o.lo, o.hi) { continue; }
            if id & PANE_PART != 0 {
                let Some(mask) = pane_mask else { continue };
                if !pick_admits(mask, fl) { continue; }
                for k in o.tris.clone() {
                    let t = &dynamic.geo.tris[k];
                    if !surface_kept(mask, dynamic.geo.mats[k], fl) { continue; }
                    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                    if seg_tri_hit(from, to, t) { return true; }
                }
                continue;
            }
            if obj_blocks_g(&dynamic.geo, o, from, d, drop_pass, glass) { return true; }
        }
        false
    }

    /// `segment(from, to).is_none()`, early-out (see `segment_blocked`).
    pub fn segment_clear(&self, from: V3, to: V3) -> bool { !self.segment_blocked(from, to, true, false, None) }

    /// `segment_clear` over the moving set alone: doors and script objects, no static geometry.
    /// The pane parts are not in it: a guard's step presses the glass and the body query's push
    /// (`pane_push`) is what holds him and drains the pane [M Drone_CollisionHandler 0x140968,
    /// Break_Update 0x12bfd8:23-34] — the same rule `move_probe_clear` keeps for the walled walk.
    pub fn segment_clear_dynamic(&self, from: V3, to: V3) -> bool {
        let d = sub(to, from);
        let dynamic = self.dynamic.read().unwrap();
        let g = &dynamic.geo;
        let blocks = |o: &Object| dynamic.pane_flags(o).is_none() && obj_blocks(g, o, from, d, false);
        let blocked = match g.any_hit(from, to, &mut |o| blocks(o)) {
            Some(r) => r,
            None => along(g, from, to).any(|o| blocks(o)),
        };
        !blocked
    }

    /// `segment_surface_bullet(from, to).is_none()` (= `segment_bullet(..).is_none()`: the same
    /// sets, pass drop and triangle test), early-out (see `segment_blocked`).
    pub fn segment_bullet_clear(&self, from: V3, to: V3) -> bool { !self.segment_blocked(from, to, true, true, None) }

    /// `segment_surface_bullet(from, to).is_none()` with the ray's SUBJECT shapes excluded from
    /// the DYNAMIC set — `Collide_LineOfSight`'s subject-argument rule: the game passes the ray's
    /// subject objects to `Collide_RayIntersect` (args 4/5) and the ray cannot report its own
    /// subjects' collision nodes — a ray whose endpoint sits inside a subject's glist would never
    /// return clear, so no LOS gated on it could ever pass
    /// [M Bullet_homing 0x12f358:92-93 — the bullet obj and the CANDIDATE obj;
    /// M Copter_Update 0x17dbb8:171-172 — the copter obj and Bond]. The port's script entities
    /// (the copter SP streams among them) pose into the dynamic set (`script_parts` →
    /// `set_dynamic`), whose `last_objects` carry each part's shape hash, index-aligned with
    /// `geo.objects` — `exclude_hashes` keys on those hashes. The static and missile sets never
    /// exclude: a wall between the shooter and the candidate still stops the ray.
    ///
    /// The per-object skip keys on pointer identity against the `last_objects`-derived object
    /// addresses: the read guard is held across the whole walk, so the addresses are stable, and
    /// the grid's `any_hit` closure hands back references into the same `geo.objects` vec.
    pub fn segment_bullet_clear_excluding(&self, from: V3, to: V3, exclude_hashes: &[u32]) -> bool {
        if exclude_hashes.is_empty() { return self.segment_bullet_clear(from, to); }
        let d = sub(to, from);
        let dynamic = self.dynamic.read().unwrap();
        // last_objects is index-aligned with geo.objects (set_dynamic pushes one entry per
        // object it builds); `take` is belt-and-braces for any future drift.
        let skip: Vec<*const Object> = dynamic.last_objects.iter().take(dynamic.geo.objects.len())
            .enumerate()
            .filter(|(_, (_, h, _))| exclude_hashes.contains(h))
            .map(|(i, _)| &dynamic.geo.objects[i] as *const Object)
            .collect();
        let sets: [(&Geo, bool); 3] = [(&self.stat, false), (&self.missile, false), (&dynamic.geo, true)];
        for (g, is_dynamic) in sets {
            let mut blocked = |o: &Object| -> bool {
                if is_dynamic && skip.iter().any(|p| std::ptr::eq(*p, o as *const Object)) { return false; }
                obj_blocks(g, o, from, d, true)
            };
            // perf-240e: the same grid-first walk as `segment_blocked` (the answer is order-
            // independent; the skip set only removes candidate objects).
            match g.any_hit(from, to, &mut blocked) {
                Some(true) => return true,
                Some(false) => {}
                None => { for o in along(g, from, to) { if blocked(o) { return true; } } }
            }
        }
        false
    }

    /// `segment_bullet_clear` over the dynamic set alone: the script-posed parts (doors, lids,
    /// SS panels), early-out.
    pub fn segment_bullet_clear_dynamic(&self, from: V3, to: V3) -> bool {
        let d = sub(to, from);
        let dynamic = self.dynamic.read().unwrap();
        let g = &dynamic.geo;
        !match g.any_hit(from, to, &mut |o| obj_blocks(g, o, from, d, true)) {
            Some(r) => r,
            None => along(g, from, to).any(|o| obj_blocks(g, o, from, d, true)),
        }
    }

    /// First hit along `from → to`: the fraction in [0, 1] and the unit normal of the triangle hit (facing `from`).
    /// The player's GROUNDING variant: water surfaces (material 0xE) never ground him — the cel scoping
    /// of `Player_FeetOnPoint` 0x194188 (the ray tests only the current cel `obj+0x20`; the water planes
    /// live in the water cels, whose bbox tops sit at the surface below the walking root) [M] — see
    /// `capsule_push` for the full note. The flat `segment_hit` keeps water for bullets/LOS/AI.
    pub fn segment_hit(&self, from: V3, to: V3) -> Option<(f32, V3)> {
        self.segment_surface(from, to, true).map(|h| (h.0, h.1))
    }

    /// The static-only first hit along `from → to` (fix-portal-sweep): `segment_hit` minus the
    /// missile cage and the dynamic objects. The near-LOS rescue's ray must not be blocked by the
    /// player's own collision or the script-animated parts standing next to him — the game's
    /// `Vision_InView` (0x1e89e0) consults no collision at all (a pure frustum test); this ray is
    /// the port-side unocclusion guard only, so it reads the static world like the level's own
    /// glists do.
    /// Whether `segment_hit_static(from, to)` is `Some` — the same per-triangle tests, stopping at
    /// the first triangle that passes them instead of ranking every hit (a line-of-sight query
    /// needs only the yes/no).
    pub fn segment_blocked_static(&self, from: V3, to: V3) -> bool {
        let d = sub(to, from);
        let g = &self.stat;
        match g.any_hit(from, to, &mut |o| obj_blocks(g, o, from, d, false)) {
            Some(r) => r,
            None => along(g, from, to).any(|o| obj_blocks(g, o, from, d, false)),
        }
    }

    pub fn segment_hit_static(&self, from: V3, to: V3) -> Option<(f32, V3)> {
        let d = sub(to, from);
        let mut best: Option<(f32, V3)> = None;
        for o in along(&self.stat, from, to) {
            for k in o.tris.clone() {
                let t = &self.stat.tris[k];
                let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 { continue; }
                let inv = 1.0 / det;
                let s = sub(from, t[0]);
                let u = dot(s, p) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let q = cross(s, e1);
                let v = dot(d, q) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let tt = dot(e2, q) * inv;
                if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b.0) {
                    let n = cross(e1, e2);
                    let l = dot(n, n).sqrt().max(1e-12);
                    best = Some((tt, [n[0] / l, n[1] / l, n[2] / l]));
                }
            }
        }
        best
    }

    /// `segment_hit` with the surface byte of the triangle hit (`Intersect_RayGeom` → `HITDATA+0x50`).
    /// One-sided [M Intersect_RayGeom 0x10a8c8:150-168]: the plane is the triangle's STORED normal (=
    /// +cross(v1−v0, v2−v0), docs/formats/collision.md whole-disc check) and a triangle whose
    /// `n·dir >= 0` is skipped — a ray only hits the front face. `no_water` additionally drops the
    /// water-surface material (0xE) triangles for the player's grounding rays (the cel scoping — see
    /// `segment_hit`).
    pub fn segment_surface(&self, from: V3, to: V3, no_water: bool) -> Option<(f32, V3, u8)> {
        self.segment_surface_impl(from, to, no_water, false)
    }

    /// The bullet-family `segment_surface`: pass-flagged triangles (the glist node's bit 0x40 or
    /// the surface byte's bit 0x40) are dropped the way `Collide_Intersect` 0x1ebaa8 drops them
    /// for the bit-0x8 queries (fraction 1e8, disasm 0x1ebff0-0x1ec010) — the walk's first hit is
    /// the first non-pass surface. Used by the homing LOS (`Bullet_homing` 0x12f358:92, flags 8).
    pub fn segment_surface_bullet(&self, from: V3, to: V3) -> Option<(f32, V3, u8)> {
        self.segment_surface_impl(from, to, false, true)
    }

    /// The flight-trace hit WITH the hit's node pass flag (`HITDATA+0x51` bit 1's node source):
    /// the flight trace keeps pass-flagged hits in its list (`Collide_Update` 0x1ea398 walks them,
    /// `Bullet_CollisionHandler` 0x12ce80 sets state 1 past them), so the caller's walk needs to
    /// know which hits to carry the round past. fix-foliage-bullets.
    pub fn segment_surface_flags(&self, from: V3, to: V3, no_water: bool) -> Option<(f32, V3, u8, bool)> {
        self.segment_surface_host(from, to, no_water).map(|(t, n, m, p, _)| (t, n, m, p))
    }

    /// `segment_surface_flags` with the hit's host (`HitHost`): the cel of a static hit (the
    /// cel-scope bucket that holds the hit run; `None` without a scope or for the missile cage)
    /// or the dynamic part and its matrix — what `Effect_Bullet` 0x1ce8a8 links a decal node to
    /// (`HITDATA+0x54` cel / `+0x58` object [M 0x1ce8a8:160-200]).
    pub fn segment_surface_host(&self, from: V3, to: V3, no_water: bool) -> Option<(f32, V3, u8, bool, HitHost)> {
        let d = sub(to, from);
        let mut best = None::<(f32, V3, u8, bool, HitHost)>;
        let base = self.stat.objects.as_ptr() as usize;
        for o in along(&self.stat, from, to) {
            let run = (o as *const Object as usize - base) / std::mem::size_of::<Object>();
            if let Some((tt, n, mat, pass)) = Self::tri_walk(&self.stat, o, from, d, no_water, best.map(|b| b.0)) {
                best = Some((tt, n, mat, pass, HitHost::Cel(Some(u32::MAX - run as u32))));
            }
        }
        for o in along(&self.missile, from, to) {
            if let Some((tt, n, mat, pass)) = Self::tri_walk(&self.missile, o, from, d, no_water, best.map(|b| b.0)) {
                best = Some((tt, n, mat, pass, HitHost::Cel(None)));
            }
        }
        self.dynamic_walk(from, to, no_water, &mut best);
        best.map(|b| self.resolve_run(b))
    }

    /// The static candidates carry `u32::MAX − run` until the walk ends; the winner's run is then
    /// looked up once.
    fn resolve_run(&self, b: (f32, V3, u8, bool, HitHost)) -> (f32, V3, u8, bool, HitHost) {
        match b.4 {
            HitHost::Cel(Some(k)) => (b.0, b.1, b.2, b.3, HitHost::Cel(self.run_cell((u32::MAX - k) as usize))),
            _ => b,
        }
    }

    /// One object's triangles against `from + t·d` (the one-sided ray test of
    /// `Intersect_RayGeom` 0x10a8c8 [M :150-168]): the nearest front-face hit closer than `best`.
    fn tri_walk(g: &Geo, o: &Object, from: V3, d: V3, no_water: bool, best: Option<f32>) -> Option<(f32, V3, u8, bool)> {
        let mut out = None::<(f32, V3, u8, bool)>;
        for k in o.tris.clone() {
            let node_pass = g.pass[k];
            let mat = g.mats[k];
            if no_water && mat & 0x3f == 0xE { continue; }
            let t = &g.tris[k];
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let n = cross(e1, e2);
            if dot(n, d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-12 { continue; }
            let inv = 1.0 / det;
            let s = sub(from, t[0]);
            let u = dot(s, p) * inv;
            if !(0.0..=1.0).contains(&u) { continue; }
            let q = cross(s, e1);
            let v = dot(d, q) * inv;
            if v < 0.0 || u + v > 1.0 { continue; }
            let tt = dot(e2, q) * inv;
            let lim = out.map(|b: (f32, V3, u8, bool)| b.0).or(best);
            if (0.0..=1.0).contains(&tt) && lim.is_none_or(|b| tt < b) {
                let l = dot(n, n).sqrt().max(1e-12);
                out = Some((tt, [n[0] / l, n[1] / l, n[2] / l], mat, node_pass));
            }
        }
        out
    }

    /// The dynamic set's half of the host queries: each moving part's triangles, the host being
    /// the part's id and its matrix this tick.
    fn dynamic_walk(&self, from: V3, to: V3, no_water: bool, best: &mut Option<(f32, V3, u8, bool, HitHost)>) {
        let d = sub(to, from);
        let dynamic = self.dynamic.read().unwrap();
        for (i, o) in dynamic.geo.objects.iter().enumerate() {
            if !seg_box(from, d, o.lo, o.hi) { continue; }
            if let Some((tt, n, mat, pass)) = Self::tri_walk(&dynamic.geo, o, from, d, no_water, best.map(|b| b.0)) {
                let host = dynamic.movers.get(i).map_or(HitHost::Cel(None), |&(id, _, m)| HitHost::Object(id, m));
                *best = Some((tt, n, mat, pass, host));
            }
        }
    }

    /// The cel-scope bucket that holds static run `run` (`None`: no scope, or the run is in the
    /// unattributed `always` set).
    fn run_cell(&self, run: usize) -> Option<u32> {
        let sc = self.scope.as_ref()?;
        sc.cells.iter().position(|v| v.contains(&(run as u32))).map(|c| c as u32)
    }

    /// A round's narrow phase on ONE dynamic part: `Collide_Intersect` 0x1ebaa8 moves the segment
    /// into the object's space by the inverse of obj+0x90 and `Intersect_RayGeom` 0x10a8c8 walks
    /// the glist's triangles, one-sided (n·dir ≥ 0 skipped, :168) with t in [0, 1] [M]. The part's
    /// world-space triangles from the last `set_dynamic` are those triangles through obj+0x90, so
    /// the same one-sided test the flight trace runs over them (`ray_tri_t`) gives the same
    /// fraction. Returns the nearest fraction along `from → to`; None for a part with no
    /// collision triangles (the pick never admits it [M Collide_PickObj 0x1eae80:88-90]).
    pub fn segment_dynamic_part(&self, id: u64, from: V3, to: V3) -> Option<f32> {
        let d = self.dynamic.read().unwrap();
        let k = d.last_objects.iter().position(|o| o.0 == id)?;
        let o = d.geo.objects.get(k)?;
        let dir = sub(to, from);
        let mut best = None::<f32>;
        for t in &d.geo.tris[o.tris.clone()] {
            if let Some(tt) = ray_tri_t(from, dir, t) {
                if best.is_none_or(|b| tt < b) { best = Some(tt); }
            }
        }
        best
    }

    /// The live matrix of dynamic part `id` (the last `set_dynamic`), shape or not.
    pub fn dynamic_matrix(&self, id: u64) -> Option<Mat4> {
        self.dynamic.read().unwrap().last.get(&id).copied()
    }

    /// The flush's re-query with the game's candidate set: `segment_surface_flags` MINUS every
    /// static triangle outside the straddle cells — `Collide_Pick` 0x1eb320:125 takes the flight
    /// trace's candidate nodes ONLY from `Collide_StraddleCels` 0x1eac98 (the BFS from the query's
    /// cel through the portals the segment crosses), and the flying bullet re-feeds that start cel
    /// every tick [M Bullet_update 0x12e7b0 disasm 0x12f0cc-0x12f0d8]. Pass faces are KEPT (both
    /// the glist-0x40 node flag and the surface byte ride in the result): the flight trace's
    /// HITTEST+0x98 = 0 [M 0x12f040] clears every fraction-1e8 drop in `Collide_Intersect`
    /// 0x1ebaa8 (the 0x40 byte drop needs +0x98 bit 0x800, the node-flag drop bit 0x8 — disasm
    /// 0x1ebff0-0x1ec010), so pass-flagged faces are HITDATA the handler's walk decides about
    /// [M Bullet_CollisionHandler 0x12ce80's pass rules, 0x12cee0..0x12cfb8]. The missile cage and
    /// the dynamic set stay in (the pick's per-cel object walk runs when HITTEST+0x98 bit 0x10 is
    /// clear — the bullet's is [M 0x12f040]). Falls back to the flat `segment_surface_flags` when
    /// there is no scope or the cell is unknown — the caller's safety net, same as the scoped
    /// bullet query. level-11-stairwell-bullet-holes-6.
    pub fn segment_surface_flags_scoped(&self, cell: Option<usize>, from: V3, to: V3) -> Option<(f32, V3, u8, bool)> {
        self.segment_surface_host_scoped(cell, from, to).map(|(t, n, m, p, _)| (t, n, m, p))
    }

    /// `segment_surface_flags_scoped` with the hit's host (see `segment_surface_host`).
    pub fn segment_surface_host_scoped(&self, cell: Option<usize>, from: V3, to: V3) -> Option<(f32, V3, u8, bool, HitHost)> {
        let Some(cell) = cell else { return self.segment_surface_host(from, to, false) };
        // An out-of-range cell is a caller bug: the flat answer is the conservative fallback (the
        // scoped actor queries instead test nothing — their callers keep a valid `bond.cel`).
        let in_range = self.scope.as_ref().is_some_and(|sc| cell < sc.graph.cells.len());
        if !in_range { return self.segment_surface_host(from, to, false); }
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(from, to)) else { return self.segment_surface_host(from, to, false); };
        let d = sub(to, from);
        let mut best = None::<(f32, V3, u8, bool, HitHost)>;
        for r in &runs {
            let o = &self.stat.objects[*r as usize];
            if let Some((tt, n, mat, pass)) = Self::tri_walk(&self.stat, o, from, d, false, best.map(|b| b.0)) {
                best = Some((tt, n, mat, pass, HitHost::Cel(Some(u32::MAX - *r))));
            }
        }
        for o in along(&self.missile, from, to) {
            if let Some((tt, n, mat, pass)) = Self::tri_walk(&self.missile, o, from, d, false, best.map(|b| b.0)) {
                best = Some((tt, n, mat, pass, HitHost::Cel(None)));
            }
        }
        self.dynamic_walk(from, to, false, &mut best);
        best.map(|b| self.resolve_run(b))
    }

    fn segment_surface_impl(&self, from: V3, to: V3, no_water: bool, drop_pass: bool) -> Option<(f32, V3, u8)> {
        let d = sub(to, from);
        let (mut best, mut lo, mut hi) = (None::<(f32, V3, u8)>, [0f32; 3], [0f32; 3]);
        for k in 0..3 { lo[k] = from[k].min(to[k]); hi[k] = from[k].max(to[k]); }
        let _ = (lo, hi); self.near_seg_drop_pass(from, to, drop_pass, |t, mat| {
            if no_water && mat & 0x3f == 0xE { return; } // the water planes never ground the player
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let n = cross(e1, e2);
            if dot(n, d) >= 0.0 { return; } // back face: the game's ray test skips it [M 0x10a8c8:168]
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det.abs() < 1e-12 { return; }
            let inv = 1.0 / det;
            let s = sub(from, t[0]);
            let u = dot(s, p) * inv;
            if !(0.0..=1.0).contains(&u) { return; }
            let q = cross(s, e1);
            let v = dot(d, q) * inv;
            if v < 0.0 || u + v > 1.0 { return; }
            let tt = dot(e2, q) * inv;
            if (0.0..=1.0).contains(&tt) && best.is_none_or(|b| tt < b.0) {
                let l = dot(n, n).sqrt().max(1e-12);
                best = Some((tt, [n[0] / l, n[1] / l, n[2] / l], mat));
            }
        });
        best
    }

    /// The bullet-probe sphere against the world (`Bullet_update`'s slow-move hittest form,
    /// version 0x101 [M 0x12e7b0:425-444 → `Collide_SphereIntersect` 0x1ec940 →
    /// `Intersect_PointGeom` 0x1e92d8]): the closest surface within `radius` of `centre`, as
    /// `(closest point on the triangle, stored plane normal, surface byte, distance)`.
    ///
    /// Per triangle (`Intersect_PointGeom` 0x1e92d8:183-249): the signed plane distance `sd` of
    /// the centre; faces in front by more than the radius are skipped (`radius < sd` → next tri);
    /// `Dist2Tri_PointGeom` 0x1dfac8 returns the closest point on the triangle and — for a centre BEHIND
    /// the face — a negative result, which the best gate skips (`fVar24 < fVar25` with the best
    /// initialised to 0.0 [M 0x1e92d8:103-109; the HITTEST flag word +0x9a bit 0x8 that would
    /// re-allow behind-faces is never set by Bullet_update's build — it writes only 0x20 at
    /// 0x12e7b0:391]) — so the probe is ONE-SIDED: it sees faces the centre is in front of or
    /// touching, never a face it has passed. The minimum-distance face wins; the hit point is
    /// Dist2Tri's closest point (HITDATA+0x40) and the normal the triangle's stored plane normal
    /// (HITDATA+0x10) — the same normal `segment_surface` computes.
    pub fn sphere_surface(&self, centre: V3, radius: f32, no_water: bool) -> Option<(V3, V3, u8, f32)> {
        let mut best: Option<(V3, V3, u8, f32)> = None;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = centre[k] - radius; hi[k] = centre[k] + radius; }
        self.near(lo, hi, |t, mat| {
            if no_water && mat & 0x3f == 0xE { return; }
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let n = cross(e1, e2);
            let nl = dot(n, n).sqrt();
            if nl < 1e-12 { return; }
            let n = [n[0] / nl, n[1] / nl, n[2] / nl];
            // Signed plane distance of the centre; one-sided like the game's best gate.
            let sd = dot(n, sub(centre, t[0]));
            if sd > radius || sd < 0.0 { return; }
            let (q, _on_edge) = closest_on_triangle(centre, t);
            let d = sub(centre, q);
            let dist = dot(d, d).sqrt();
            if dist > radius { return; }
            if best.is_none_or(|b| dist < b.3) {
                best = Some((q, n, mat, dist));
            }
        });
        best
    }

    /// The player's capsule against the static geometry (`Intersect_CylGeom` 0x109da0, docs/systems/player.md;
    /// the scalar triangle-collector form is `Intersect_CylTriGeom` 0x1e9a70 — the HITTEST version 0x2000
    /// arm of `Collide_Intersect` 0x1ebaa8:256, radius grown by +0.05, leaves via `RecurseBoxesBox` 0x1edc48,
    /// per-triangle gates HITTEST+0x98 bits 1/2 and the +0x9a bit masks [M]): the
    /// segment `a`–`b` with radius `r`, triangle by triangle, each push applied before the next triangle. Per triangle:
    /// the segment point where it meets the plane (clamped; the point nearest the centroid when parallel), the closest
    /// triangle point to it, and when that lies on an edge the segment point nearest it; closer than `r` → pushed out
    /// along the separation. Returns the summed push and whether a walkable face (normal y > 0.7) touched below `b`.
    /// One-sided head-on cull, the game's exact rule [M Intersect_CylGeom 0x109da0:302-322]:
    /// |n·d̂| > 0.999 on the NORMALIZED spine (the Vec_Normalise 0x1e3000 at 0x109f74 precedes the
    /// tri loop; the raw-dot reading is refuted by the stairwell — see capsule_tri_contact) with
    /// the crossing fraction f from A = param_1[2], skip on (n·d̂ > 0.999 ∧ f > 0.5) ∨ (n·d̂ <
    /// −0.999 ∧ f < 0.5). The port's `a`/`b` are the game's HITTEST+0x20/+0x30 in that order
    /// (walk: A = pos+up·0.275 top, B = pos+up·(0.55−cc) bottom [M 0x194df0 disasm
    /// 0x195444/0x195464; L ee_start_05 |d| = 0.7597198], climb: A = pos+up·0.55, B =
    /// pos+up·(0.275−cc) [M 0x194df0 case 0/6], |d| = 1.3097183), so f means the game's fraction
    /// from the top end. The cull lives for faces within ~2.6° of horizontal: the step
    /// behind/above (f = 0) is skipped — stairs descend; a face crossed in the spine's TOP half
    /// is jumped through from below; the BOTTOM half is solid. The old stand-in's wider
    /// 0.70-0.763 band (≈45-77° slopes above the capsule) is gone — those faces push, as the
    /// game's non-head-on path tests them.
    pub fn capsule_push(&self, a: V3, b: V3, r: f32, top_guard: bool, ref_v: V3) -> (V3, bool) {
        self.capsule_push_impl(a, b, r, top_guard, false, ref_v)
    }

    /// The walk pass's flat-world fallback (level-14-landing-float): the hold skip on — see
    /// `capsule_push_scoped_hold`.
    pub fn capsule_push_hold(&self, a: V3, b: V3, r: f32, top_guard: bool, hold: bool, ref_v: V3) -> (V3, bool) {
        self.capsule_push_impl(a, b, r, top_guard, hold, ref_v)
    }

    fn capsule_push_impl(&self, a: V3, b: V3, r: f32, top_guard: bool, walk_flat_hold: bool, ref_v: V3) -> (V3, bool) {
        let (mut a, mut b) = (a, b);
        let mut total = [0f32; 3];
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        self.near_actor_p(lo, hi, |t, mat, pl, nopush| {
                capsule_tri_contact_p(t, mat, &mut a, &mut b, r, grow, &mut total, &mut walkable, &mut pick, top_guard, walk_flat_hold, ref_v, Some(pl), nopush);
        });
        (total, walkable)
    }

    /// The move-clip walk query (`NF_WALK_CLIP=1` — see `capsule_tri_clip`): the actor capsule
    /// against the straddle cells' static geometry with the tick's move CLIPPED at the face
    /// contacts instead of the two-sided depenetration push. Returns the pos correction (the
    /// clipped move's remainder — what is LEFT of the tick's move) and the walkable signal.
    /// Scoped like `capsule_push_scoped`; falls back to the flat world. `move_v` is the tick's
    /// position delta (the move being clipped).
    pub fn capsule_clip_scoped(&self, cell: Option<usize>, a: V3, b: V3, r: f32, top_guard: bool, move_v: V3) -> (V3, bool) {
        let Some(cell) = cell else { return self.capsule_clip(a, b, r, top_guard, move_v) };
        let Some(runs) = self.scoped_runs(cell, &mut Self::capsule_portal_hit(a, b, r)) else { return self.capsule_clip(a, b, r, top_guard, move_v) };
        let dynamic = self.dynamic.read().unwrap();
        let a0 = a;
        let (mut a, mut b) = (a, b);
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        let stat = &self.stat;
        let rad = r;
        for run in runs {
            let o = &stat.objects[run as usize];
            if !(0..3).any(|k| o.hi[k] < lo[k] || o.lo[k] > hi[k]) {
                for k in o.tris.clone() { capsule_tri_clip(&stat.tris[k], stat.mats[k], &mut a, &mut b, rad, grow, move_v, &mut walkable, &mut pick, top_guard); }
            }
        }
        for g in [&dynamic.geo] {
            for o in overlapping(g, lo, hi) {
                for k in o.tris.clone() { capsule_tri_clip(&g.tris[k], g.mats[k], &mut a, &mut b, rad, grow, move_v, &mut walkable, &mut pick, top_guard); }
            }
        }
        // The correction: what is LEFT of the tick's move after the clips (the pulled-back a is
        // a_start + move_v·s_min; the caller's pos already integrated the full move, so the
        // correction is the clipped-back remainder, negative along the clipped axis).
        ([a[0] - a0[0], a[1] - a0[1], a[2] - a0[2]], walkable)
    }

    /// The flat-world `capsule_clip_scoped` (no cel scope).
    pub fn capsule_clip(&self, a: V3, b: V3, r: f32, top_guard: bool, move_v: V3) -> (V3, bool) {
        let a0 = a;
        let (mut a, mut b) = (a, b);
        let mut walkable = false;
        let mut pick = false;
        let grow = r + 0.1;
        let mut lo = [0f32; 3];
        let mut hi = [0f32; 3];
        for k in 0..3 { lo[k] = a[k].min(b[k]) - grow; hi[k] = a[k].max(b[k]) + grow; }
        self.near_actor(lo, hi, |t, mat| {
                capsule_tri_clip(t, mat, &mut a, &mut b, r, grow, move_v, &mut walkable, &mut pick, top_guard);
        });
        ([a[0] - a0[0], a[1] - a0[1], a[2] - a0[2]], walkable)
    }

    /// Clear line between two points — the game's `Collide_LineOfSight` 0x1edf50 →
    /// `Collide_RayIntersect` 0x1ec690 ray (type +0x94 = 0x201) with the CALLER's filter mask on
    /// HITTEST+0x98. The drop semantics live in `Collide_Intersect` 0x1ebaa8:300-319 (and
    /// `Collide_Pick` 0x1eb320:140-152): bit 0x800 drops hits whose per-triangle surface byte has
    /// bit 0x40; bit 0x1 drops surface classes 0xd/0xe; bit 0x2 drops class 0x10; bit 0x8 drops
    /// hits on NODE-flagged cels (cel+0x94 bit 0x40 → HITDATA+0x51 bit 2 via :93-99/:143-145);
    /// bit 0x20 skips the 0x1000-flagged nodes (the port's missile cage). `mask` already includes
    /// the wrapper's own `| 4` [M disasm 0x176fec/0x1770b0 — docs/systems/drone-armed-peer.md].
    /// Each caller passes the mask its game call site passes — see the `LOS_*` constants.
    pub fn line_of_sight(&self, a: V3, b: V3, mask: u32) -> bool {
        if !LOS_MASKS_ON { return !self.segment_blocked(a, b, true, false, None); }
        self.line_of_sight_masked(a, b, mask)
    }

    /// The port's guard and route step probe, a stand-in with no game query behind it: the game's
    /// guards are not ray-stopped, they walk and take the body query's push (`pane_push`). So a pane
    /// is no obstacle to this probe, or a guard would stop short of the glass he should press.
    pub fn move_probe_clear(&self, a: V3, b: V3) -> bool {
        if !LOS_MASKS_ON { return self.segment_clear(a, b); }
        self.los_walk_opts(a, b, LOS_PROBE_8, None, true)
    }

    /// The guard step probe scoped to the cels the body query tests. The game's guard takes the
    /// body capsule's push, and that query only meets the nodes `Collide_Pick` 0x1eb320 gathers
    /// from the guard's cel (`HITTEST+0x80` = obj+0x20) and the cels it straddles; geometry outside
    /// them never pushes [L PCSX2 07000011: the stairwell guard (HITTEST +0x94 0x800, +0x9a 0)
    /// crosses the 0x0A panel at z -4.05 (x 22.44..25.43) with HITTEST+0x10 = 0 every frame, and
    /// Bond walks through it both ways; the port's cel-scoped `capsule_push_scoped` from cel 128
    /// pushes 0 there too, while the unscoped probe ray hits it]. So a step the unscoped probe
    /// refuses is still clear when nothing in the scoped set blocks it. `None` keeps the unscoped
    /// probe. [S] the scoped test is the masked sight walk (panes in scope still block it).
    pub fn move_probe_clear_scoped(&self, cell: Option<usize>, a: V3, b: V3) -> bool {
        if self.move_probe_clear(a, b) { return true; }
        if cell.is_none() || !LOS_MASKS_ON { return false; }
        self.line_of_sight_scoped(cell, a, b, LOS_PROBE_8)
    }

    /// The guard-sight ray scoped the way the game scopes it [M DroneVision_CanSeeObjectFrom
    /// 0x176f18:60-77 — `Collide_LineOfSight(from, to, iStack_60, param_2, …)` with
    /// `iStack_60 = *(int *)(target + 0x20)`, the TARGET's cel, so `Collide_Pick` 0x1eb320's BFS
    /// admits only the cels that chain reaches through the portals the ray touches]. The port's
    /// unscoped `line_of_sight` walks the global grid and over-blocks: on 07000011 the d2
    /// idle-Bond stall's ray (chest (−0.388,48.028,25.819) → guard head (−2.337,48.379,22.223))
    /// grazes a 0.33×0.18 horizontal patch at y 48.232 (mat 0x06, t 0.581) that sits between the
    /// two corridor guards and the spawn — geometry the game's cel-scoped pick does not test,
    /// which held both guards `lost_sight` for 10000+ ticks at a visible Bond (the start_corridor
    /// d2 stall). The same masked drop semantics as `line_of_sight_masked`; `cell = None` falls
    /// back to the unscoped walk (the pre-scoping behaviour), and a portal-BFS miss keeps the
    /// unscoped walk too [S — the game's `AINetwork_TestRayCels` 0x15ab78 REFUSES sight when the
    /// cel chain fails (:63-67), but the port's graph is coarser and the conservative fallback
    /// keeps every walk that relies on cross-graph sight green].
    pub fn line_of_sight_scoped(&self, cell: Option<usize>, a: V3, b: V3, mask: u32) -> bool {
        let Some(cell) = cell else { return self.line_of_sight(a, b, mask) };
        if !LOS_MASKS_ON { let _ = mask; return self.segment_clear(a, b); }
        let d = sub(b, a);
        let dynamic = self.dynamic.read().unwrap();
        let skip_cage = mask & 0x20 != 0;
        let (drop_node, drop_surface, drop_de, drop_10) =
            (mask & 0x8 != 0, mask & 0x800 != 0, mask & 0x1 != 0, mask & 0x2 != 0);
        let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(a, b)) else {
            return self.line_of_sight_masked(a, b, mask);
        };
        let stat = &self.stat;
        for r in runs {
            let o = &stat.objects[r as usize];
            for k in o.tris.clone() {
                let m = stat.mats[k];
                let low = m & 0x3f;
                if drop_node && (stat.pass[k] || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                if drop_surface && m & 0x40 != 0 { continue; }
                if drop_de && (low == 0xd || low == 0xe) { continue; }
                if drop_10 && low == 0x10 { continue; }
                let t = &stat.tris[k];
                if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                if seg_tri_hit(a, b, t) { return false; }
            }
        }
        if !skip_cage {
            for o in along(&self.missile, a, b) {
                for k in o.tris.clone() {
                    let m = self.missile.mats[k];
                    let low = m & 0x3f;
                    if drop_node && (self.missile.pass[k] || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                    if drop_surface && m & 0x40 != 0 { continue; }
                    if drop_de && (low == 0xd || low == 0xe) { continue; }
                    if drop_10 && low == 0x10 { continue; }
                    let t = &self.missile.tris[k];
                    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) >= 0.0 { continue; }
                    if seg_tri_hit(a, b, t) { return false; }
                }
            }
        }
        {
            let g = &dynamic.geo;
            for o in along(g, a, b) {
                // The same object admission as `los_walk` (`Collide_PickObj` 0x1eae80:57-87).
                let (glist_obj, class_obj) = dynamic.obj_index(o).map(|n| dynamic.pick_pair(n)).unwrap_or((0, 0));
                if !pick_admits(mask, glist_obj) { continue; }
                if mask & 0x400 != 0 && (class_obj == 3 || class_obj == 0x12) { continue; }
                if mask & 0x100 != 0 && (class_obj == 2 || class_obj == 0x11) { continue; }
                if mask & 0x200 != 0 && class_obj == 5 { continue; }
                for k in o.tris.clone() {
                    let m = g.mats[k];
                    let low = m & 0x3f;
                    if drop_node && (glist_obj & 0x40 != 0 || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                    if drop_surface && m & 0x40 != 0 { continue; }
                    if drop_de && (low == 0xd || low == 0xe) { continue; }
                    if drop_10 && low == 0x10 { continue; }
                    let t = &g.tris[k];
                    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) >= 0.0 { continue; }
                    if seg_tri_hit(a, b, t) { return false; }
                }
            }
        }
        true
    }

    /// The masked `Collide_LineOfSight` 0x1edf50 body, applied unconditionally — the per-caller
    /// drop semantics of `Collide_Intersect` 0x1ebaa8:300-319 (and `Collide_Pick` 0x1eb320:140-152):
    /// mask 0x800 drops hits whose per-triangle surface byte has bit 0x40; mask 0x1 drops surface
    /// classes 0xd/0xe; mask 0x2 drops class 0x10 (glass); **mask 0x8 drops every hit whose
    /// HITDATA+0x51 bit 1 is set — the bit the NODE's 0x40 cel flag (:143-145) ORs in and the
    /// surface byte's 0x40/0x80 bits OR in (:305-309)** — so a 0xa-mask sensor ray (Check_AutoAim
    /// 0x1a73f8:164-165) passes the stairwell's 0x40-material well panes that a plain segment
    /// test blocks; mask 0x20 skips the 0x1000-flagged nodes (the port's missile cage).
    /// (`line_of_sight` keeps the global `LOS_MASKS_ON` gate — the masked semantics stay
    /// opt-in until the parked per-caller flip is safe.)
    pub fn line_of_sight_masked(&self, a: V3, b: V3, mask: u32) -> bool {
        self.los_walk(a, b, mask, None)
    }

    /// `Collide_SphereIntersect` 0x1ec940's push: the sum of every picked object's `DeltaP`.
    /// The query runs `Intersect_PointGeom` 0x1e92d8 per object (mode 0x101 [M 0x1ec940:94-96 →
    /// `Collide_Intersect` 0x1ebaa8:186-191]) and `Collide_Intersect` adds that object's DeltaP to
    /// the HITTEST push (+0x10), which the caller's centre receives [M 0x1ebaa8:353-373,
    /// 0x1ec940:178-183]. Per object [M 0x1e92d8:206-246]: the accumulator starts at zero and the
    /// test centre at the query centre; for each triangle whose plane distance of the CURRENT
    /// centre is in (0, r] (the behind-face floor is 0: HITTEST+0x9a bit 8 is not set by this
    /// query), the point-to-triangle distance d (one-sided, like `sphere_surface`) ≤ r adds
    /// n·(r − |d|) to the accumulator, and the centre moves by the whole accumulator (the game's
    /// `pos += accum`, :240-244). The object filters are `line_of_sight`'s (`pick_admits`, the
    /// class arms, the 0x8/0x1/0x2/0x800 surface drops). Triangle order is the port's stored
    /// order, not the game's box recursion [S]; it only matters where one object has two faces
    /// pushing the same sphere.
    pub fn sphere_push(&self, centre: V3, r: f32, mask: u32) -> V3 {
        self.sphere_pick(centre, r, mask, false).0
    }

    /// `Collide_SphereIntersect` 0x1ec940 as a HIT test: true when any triangle the masked mode-0x101
    /// pick admits lies within `r` of `centre` in front of its face — the per-triangle test
    /// `sphere_push` runs (`Intersect_PointGeom` 0x1e92d8:206-246, one-sided, the node's 1e8
    /// distance overwritten only on a triangle hit [M 0x1ebaa8:186-189]) and the same filter word
    /// drops (0x8/0x1/0x2/0x800 surfaces, 0x400/0x100/0x200 object classes, the 0x20 cage).
    /// Returns at the first admitted triangle (a hit list that is non-empty is all the callers
    /// read). The candidate set is not cel-scoped (the same [S] as `sphere_push`).
    pub fn sphere_hits(&self, centre: V3, r: f32, mask: u32) -> bool {
        self.sphere_pick(centre, r, mask, true).1
    }

    /// The shared mode-0x101 walk of `sphere_push`/`sphere_hits`: (the summed push, any hit).
    /// `first` returns at the first admitted triangle.
    fn sphere_pick(&self, centre: V3, r: f32, mask: u32, first: bool) -> (V3, bool) {
        let mut hit = false;
        let dynamic = self.dynamic.read().unwrap();
        let skip_cage = mask & 0x20 != 0;
        let (drop_node, drop_surface, drop_de, drop_10) =
            (mask & 0x8 != 0, mask & 0x800 != 0, mask & 0x1 != 0, mask & 0x2 != 0);
        let lo = [centre[0] - r, centre[1] - r, centre[2] - r];
        let hi = [centre[0] + r, centre[1] + r, centre[2] + r];
        let mut total = [0f32; 3];
        let sets: [Option<&Geo>; 3] = [Some(&self.stat), (!skip_cage).then_some(&self.missile), Some(&dynamic.geo)];
        for g in sets.into_iter().flatten() {
            let dyn_set = std::ptr::eq(g as *const Geo, &dynamic.geo as *const Geo);
            let missile_set = !dyn_set && std::ptr::eq(g as *const Geo, &self.missile as *const Geo);
            for o in overlapping(g, lo, hi) {
                let (glist_obj, class_obj) = if dyn_set {
                    dynamic.obj_index(o).map(|n| dynamic.pick_pair(n)).unwrap_or((0, 0))
                } else if missile_set { (0x1000, 0) } else { (0, 0) };
                if !pick_admits(mask, glist_obj) { continue; }
                if mask & 0x400 != 0 && (class_obj == 3 || class_obj == 0x12) { continue; }
                if mask & 0x100 != 0 && (class_obj == 2 || class_obj == 0x11) { continue; }
                if mask & 0x200 != 0 && class_obj == 5 { continue; }
                let mut acc = [0f32; 3];
                let mut p = centre;
                for k in o.tris.clone() {
                    let m = g.mats[k];
                    let low = m & 0x3f;
                    if drop_node && (glist_obj & 0x40 != 0 || (!dyn_set && g.pass[k]) || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                    if drop_surface && m & 0x40 != 0 { continue; }
                    if drop_de && (low == 0xd || low == 0xe) { continue; }
                    if drop_10 && low == 0x10 { continue; }
                    let t = &g.tris[k];
                    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                    let nl = dot(n, n).sqrt();
                    if nl < 1e-12 { continue; }
                    let n = [n[0] / nl, n[1] / nl, n[2] / nl];
                    let sd = dot(n, sub(p, t[0]));
                    if sd > r || sd <= 0.0 { continue; }
                    let (q, _) = closest_on_triangle(p, t);
                    let dv = sub(p, q);
                    let dist = dot(dv, dv).sqrt();
                    if dist > r { continue; }
                    hit = true;
                    if first { return (total, true); }
                    let s = r - dist;
                    for a in 0..3 { acc[a] += n[a] * s; }
                    for a in 0..3 { p[a] += acc[a]; }
                }
                for a in 0..3 { total[a] += acc[a]; }
            }
        }
        (total, hit)
    }

    /// The masked `Collide_LineOfSight` walk with the ray's SUBJECT shapes excluded from the
    /// DYNAMIC set — `Collide_LineOfSight` 0x1edf50's subject-argument rule (args 4/5 are the
    /// ray's subject objects and a subject's own collision nodes never block its ray; the
    /// copter's spot check passes the copter obj and Bond's obj [M Copter_Update 0x17dbb8:171-172,
    /// the same pair again at :228-229 in the case-2 keep gate]). The port's script entities (the
    /// copter's own SP body cluster among them) pose into the dynamic set (`script_parts` →
    /// `set_dynamic`), whose `last_objects` carry each part's shape hash index-aligned with
    /// `geo.objects` — `exclude_hashes` keys on those hashes. The static and missile sets never
    /// exclude: a wall between the copter and Bond still blocks the spot [M the subjects are
    /// objects, not the world].
    pub fn line_of_sight_excluding(&self, a: V3, b: V3, mask: u32, exclude_hashes: &[u32]) -> bool {
        self.los_walk(a, b, mask, Some(exclude_hashes))
    }

    /// The masked walk's body (the drop rules in the doc above). The dynamic set's per-object
    /// skip keys the object's `tris.start` against a `tris.start → hash` map built from
    /// `last_objects` (index-aligned with `geo.objects` by `set_dynamic`; `along` yields objects
    /// in order but skips non-overlapping ones, so the range start is the stable key).
    fn los_walk(&self, a: V3, b: V3, mask: u32, exclude_hashes: Option<&[u32]>) -> bool {
        self.los_walk_opts(a, b, mask, exclude_hashes, false)
    }

    /// `los_walk` with `skip_panes`: the port's step probe (`move_probe_clear`) leaves every
    /// pane part out — the guard presses the glass and the body push holds him (no game query
    /// behind the probe; `segment_clear_dynamic`'s same rule).
    fn los_walk_opts(&self, a: V3, b: V3, mask: u32, exclude_hashes: Option<&[u32]>, skip_panes: bool) -> bool {
        let d = sub(b, a);
        let dynamic = self.dynamic.read().unwrap();
        let skip_cage = mask & 0x20 != 0;
        let (drop_node, drop_surface, drop_de, drop_10) =
            (mask & 0x8 != 0, mask & 0x800 != 0, mask & 0x1 != 0, mask & 0x2 != 0);
        let exclude_starts: std::collections::HashSet<usize> = match exclude_hashes {
            Some(ex) if !ex.is_empty() => dynamic.geo.objects.iter().enumerate()
                .filter(|(i, _)| dynamic.last_objects.get(*i).is_some_and(|(_, h, _)| ex.contains(h)))
                .map(|(_, o)| o.tris.start)
                .collect(),
            _ => Default::default(),
        };
        let sets: [Option<&Geo>; 3] = [Some(&self.stat), (!skip_cage).then_some(&self.missile), Some(&dynamic.geo)];
        for g in sets.into_iter().flatten() {
            let dyn_set = std::ptr::eq(g as *const Geo, &dynamic.geo as *const Geo);
            let missile_set = !dyn_set && std::ptr::eq(g as *const Geo, &self.missile as *const Geo);
            for o in along(g, a, b) {
                // The object admission of `Collide_PickObj` 0x1eae80, the game's order: :57-59 the
                // ray's subject objects never block (the exclude_hashes above); :70-82 the obj+0xF0
                // skip word of EVERY picked object (the dynamic parts' pair from `pick_pair`; the
                // missile cage's 0x1000-flagged node word, skipped when mask 0x20 — the same rule
                // the set gate above applies; the static node walk carries no word); :83-87 the
                // type-byte arms.
                let (glist_obj, class_obj) = if dyn_set {
                    dynamic.obj_index(o).map(|n| dynamic.pick_pair(n)).unwrap_or((0, 0))
                } else if missile_set { (0x1000, 0) } else { (0, 0) };
                if dyn_set && exclude_starts.contains(&o.tris.start) { continue; }
                if skip_panes && dyn_set && dynamic.pane_flags(o).is_some() { continue; }
                if !pick_admits(mask, glist_obj) { continue; }
                if mask & 0x400 != 0 && (class_obj == 3 || class_obj == 0x12) { continue; }
                if mask & 0x100 != 0 && (class_obj == 2 || class_obj == 0x11) { continue; }
                if mask & 0x200 != 0 && class_obj == 5 { continue; }
                for k in o.tris.clone() {
                    let m = g.mats[k];
                    let low = m & 0x3f;
                    // `Collide_Intersect` 0x1ebaa8:300-319: the 0x8 arm's object word — the
                    // glist's bit 0x40 (:93-99 flags the hit, :317 discards it) — rides
                    // `glist_obj` for the dynamic parts; the static node walk keeps its
                    // per-triangle node-pass model. A pane part's baked `pass` bytes are the
                    // bullet walks' stand-in (PANE_PART's note), not its glist word: a masked
                    // ray reads the word, so a pane whose glist lacks 0x40 still blocks a
                    // mask-0x8 query (the sensor beam, the headroom, auto-aim) as it does in
                    // the game (0x1eae80:76-82 admits it, 0x1ebaa8:93-99 flags nothing).
                    if drop_node && (glist_obj & 0x40 != 0 || (!dyn_set && g.pass[k]) || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                    if drop_surface && m & 0x40 != 0 { continue; }
                    if drop_de && (low == 0xd || low == 0xe) { continue; }
                    if drop_10 && low == 0x10 { continue; }
                    let t = &g.tris[k];
                    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                    if seg_tri_hit(a, b, t) { return false; }
                }
            }
        }
        true
    }

    /// Height of the first collision surface straight below `p` within `depth` (starting 0.5 above it).
    pub fn floor_below(&self, p: V3, depth: f32) -> Option<f32> {
        let from = [p[0], p[1] + 0.5, p[2]];
        let to = [p[0], p[1] - depth, p[2]];
        self.segment(from, to).map(|t| from[1] + (to[1] - from[1]) * t)
    }

    /// The distance-returning `line_of_sight`: the same masked walk with the same drop filters
    /// (`Collide_RayIntersect` 0x1ec690 with the caller's mask on HITTEST+0x98, the drops in
    /// `Collide_Intersect` 0x1ebaa8:300-319), returning the closest hit's FRACTION of `a → b`
    /// (`Some` = blocked at that fraction, `None` = clear). `Sensor_SetBeam` 0x1af398:77-79
    /// stores the first hit's distance (HITDATA+0xC) into the lens object's obj+0xE8 — the beam
    /// stretch — for the same mask-8 ray the bool gate walks (LOS_PROBE_8, world.rs top).
    pub fn line_of_sight_hit(&self, a: V3, b: V3, mask: u32) -> Option<f32> {
        let d = sub(b, a);
        let dynamic = self.dynamic.read().unwrap();
        let skip_cage = mask & 0x20 != 0;
        let (drop_node, drop_surface, drop_de, drop_10) =
            (mask & 0x8 != 0, mask & 0x800 != 0, mask & 0x1 != 0, mask & 0x2 != 0);
        let sets: [Option<&Geo>; 3] = [Some(&self.stat), (!skip_cage).then_some(&self.missile), Some(&dynamic.geo)];
        let mut best = None::<f32>;
        for g in sets.into_iter().flatten() {
            let dyn_set = std::ptr::eq(g as *const Geo, &dynamic.geo as *const Geo);
            let missile_set = !dyn_set && std::ptr::eq(g as *const Geo, &self.missile as *const Geo);
            for o in along(g, a, b) {
                // The same object admission as `los_walk` (`Collide_PickObj` 0x1eae80:57-87).
                let (glist_obj, class_obj) = if dyn_set {
                    dynamic.obj_index(o).map(|n| dynamic.pick_pair(n)).unwrap_or((0, 0))
                } else if missile_set { (0x1000, 0) } else { (0, 0) };
                if !pick_admits(mask, glist_obj) { continue; }
                if mask & 0x400 != 0 && (class_obj == 3 || class_obj == 0x12) { continue; }
                if mask & 0x100 != 0 && (class_obj == 2 || class_obj == 0x11) { continue; }
                if mask & 0x200 != 0 && class_obj == 5 { continue; }
                for k in o.tris.clone() {
                    let m = g.mats[k];
                    let low = m & 0x3f;
                    if drop_node && (glist_obj & 0x40 != 0 || (!dyn_set && g.pass[k]) || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                    if drop_surface && m & 0x40 != 0 { continue; }
                    if drop_de && (low == 0xd || low == 0xe) { continue; }
                    if drop_10 && low == 0x10 { continue; }
                    let t = &g.tris[k];
                    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                    if dot(cross(e1, e2), d) >= 0.0 { continue; } // back face [M 0x10a8c8:168]
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if det.abs() < 1e-12 { continue; }
                    let inv = 1.0 / det;
                    let s = sub(a, t[0]);
                    let u = dot(s, p) * inv;
                    if !(0.0..=1.0).contains(&u) { continue; }
                    let q = cross(s, e1);
                    let v = dot(d, q) * inv;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let tt = dot(e2, q) * inv;
                    if (0.0..=1.0).contains(&tt) && best.is_none_or(|bb| tt < bb) { best = Some(tt); }
                }
            }
        }
        best
    }

    /// LOS-probe diagnostic (stream-batch-5, the blind-guard hunt): the closest blocking hit of
    /// the same masked walk `line_of_sight_masked` runs, with the blocking TRIANGLE and its
    /// material byte so a probe can say WHICH geometry blocks a guard's sight ray. Read-only;
    /// no behaviour rides it.
    pub fn los_debug_hit(&self, a: V3, b: V3, mask: u32) -> Option<(f32, [V3; 3], u8)> {
        self.los_debug_hit_scoped(None, a, b, mask)
    }

    /// The cel-scoped variant: the same masked drops over `scoped_runs(cell, ray_portal_hit)`
    /// (what `line_of_sight_scoped` tests), returning the blocking triangle + material. The
    /// dynamic/cage sets keep the unscoped bucket walk (the scoped runs cover the static set
    /// only, exactly as `line_of_sight_scoped` does).
    pub fn los_debug_hit_scoped(&self, cell: Option<usize>, a: V3, b: V3, mask: u32) -> Option<(f32, [V3; 3], u8)> {
        let d = sub(b, a);
        let dynamic = self.dynamic.read().unwrap();
        let skip_cage = mask & 0x20 != 0;
        let (drop_node, drop_surface, drop_de, drop_10) =
            (mask & 0x8 != 0, mask & 0x800 != 0, mask & 0x1 != 0, mask & 0x2 != 0);
        let mut best: Option<(f32, [V3; 3], u8)> = None;
        let mut consider = |tt: f32, tri: [V3; 3], m: u8, best: &mut Option<(f32, [V3; 3], u8)>| {
            if (0.0..=1.0).contains(&tt) && best.as_ref().is_none_or(|(bb, _, _)| tt < *bb) {
                *best = Some((tt, tri, m));
            }
        };
        match cell {
            Some(cell) => {
                let Some(runs) = self.scoped_runs(cell, &mut Self::ray_portal_hit(a, b)) else {
                    return self.los_debug_hit(a, b, mask);
                };
                let stat = &self.stat;
                for r in runs {
                    let o = &stat.objects[r as usize];
                    for k in o.tris.clone() {
                        let m = stat.mats[k];
                        let low = m & 0x3f;
                        if drop_node && (stat.pass[k] || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                        if drop_surface && m & 0x40 != 0 { continue; }
                        if drop_de && (low == 0xd || low == 0xe) { continue; }
                        if drop_10 && low == 0x10 { continue; }
                        let t = &stat.tris[k];
                        let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                        if dot(cross(e1, e2), d) >= 0.0 { continue; }
                        let p = cross(d, e2);
                        let det = dot(e1, p);
                        if det.abs() < 1e-12 { continue; }
                        let inv = 1.0 / det;
                        let s = sub(a, t[0]);
                        let u = dot(s, p) * inv;
                        if !(0.0..=1.0).contains(&u) { continue; }
                        let q = cross(s, e1);
                        let v = dot(d, q) * inv;
                        if v < 0.0 || u + v > 1.0 { continue; }
                        consider(dot(e2, q) * inv, *t, m, &mut best);
                    }
                }
            }
            None => {
                let sets: [Option<&Geo>; 3] = [Some(&self.stat), (!skip_cage).then_some(&self.missile), Some(&dynamic.geo)];
                for g in sets.into_iter().flatten() {
                    for o in along(g, a, b) {
                        for k in o.tris.clone() {
                            let m = g.mats[k];
                            let low = m & 0x3f;
                            if drop_node && (g.pass[k] || m & 0x40 != 0 || m & 0x80 != 0) { continue; }
                            if drop_surface && m & 0x40 != 0 { continue; }
                            if drop_de && (low == 0xd || low == 0xe) { continue; }
                            if drop_10 && low == 0x10 { continue; }
                            let t = &g.tris[k];
                            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
                            if dot(cross(e1, e2), d) >= 0.0 { continue; }
                            let p = cross(d, e2);
                            let det = dot(e1, p);
                            if det.abs() < 1e-12 { continue; }
                            let inv = 1.0 / det;
                            let s = sub(a, t[0]);
                            let u = dot(s, p) * inv;
                            if !(0.0..=1.0).contains(&u) { continue; }
                            let q = cross(s, e1);
                            let v = dot(d, q) * inv;
                            if v < 0.0 || u + v > 1.0 { continue; }
                            consider(dot(e2, q) * inv, *t, m, &mut best);
                        }
                    }
                }
            }
        }
        best
    }

    /// perf-240e measurement: the static set's sizes and its grid's shape, one line.
    pub fn grid_stats(&self) -> String {
        let g = &self.stat;
        match g.grid.as_ref() {
            Some(gr) => {
                let ncell = gr.dims[0] * gr.dims[1] * gr.dims[2];
                let filled = (0..ncell).filter(|&c| gr.start[c + 1] > gr.start[c]).count();
                format!("tris {} objects {} groups {} grid {:?} cell {:.2} items {} filled {} (avg {:.1}/filled) always {}",
                    g.tris.len(), g.objects.len(), g.groups.len(), gr.dims, gr.cell, gr.items.len(), filled,
                    gr.items.len() as f64 / filled.max(1) as f64, gr.always.len())
            }
            None => format!("tris {} objects {} groups {} no grid", g.tris.len(), g.objects.len(), g.groups.len()),
        }
    }

    /// walls-990 debug: the static objects whose bounds contain `p` (expanded 0.05), as
    /// `(min, max)` pairs — a probe hit's owner candidates, printed by the stairwell-walls test
    /// to name the invisible wall the guards stop against. Static set only (the moving set's
    /// matrices live in `last_objects`; the stairwell stalls are static hits).
    pub fn objects_with_bound(&self, p: V3) -> Vec<(V3, V3)> {
        self.stat.objects.iter().filter(|o| {
            (0..3).all(|k| p[k] >= o.lo[k] - 0.05 && p[k] <= o.hi[k] + 0.05)
        }).map(|o| (o.lo, o.hi)).collect()
    }

    /// Scratch dump (level-0a-office-hatch-9): every static triangle with its centroid inside
    /// `lo..hi`, in world space — the doorway-base/corner tri dumps the walk diagnosis runs.
    pub fn dump_tris_in(&self, lo: V3, hi: V3) -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        let inside = |c: V3| (0..3).all(|k| c[k] >= lo[k] && c[k] <= hi[k]);
        for o in overlapping(&self.stat, lo, hi) {
            for k in o.tris.clone() {
                let t = &self.stat.tris[k];
                let c = [0, 1, 2].map(|ax| (t[0][ax] + t[1][ax] + t[2][ax]) / 3.0);
                if inside(c) { out.push(*t); }
            }
        }
        out
    }
}

fn closest_on_segment(a: V3, b: V3, p: V3) -> V3 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 > 0.0 { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]
}

/// The closest point of a triangle to `p` (Ericson, Real-Time Collision Detection 5.1.5) and whether it lies on an edge
/// or vertex rather than inside the face.
/// The port's float point-to-triangle distance — the Ericson form of the game's `Dist2Tri`
/// family: `vecutil_Dist2Tri_PointGeom` 0x1dfac8 (the scalar one `Intersect_PointGeom`
/// 0x1e92d8:222 drives), `vecutil_Dist2Tri` 0x1dfca8 (the portal/cyl-tri one) and the VU0
/// fixed-point `ASH_vecutil_Dist2Tri` 0x109770 (`Intersect_CylGeom` 0x109da0:331,416's actor
/// push) [M — the same edge-bit mask (face / edge / vertex) and plane-projection shape].
fn closest_on_triangle(p: V3, t: &[V3; 3]) -> (V3, bool) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 { return (a, true); }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 { return (b, true); }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 { let v = d1 / (d1 - d3); return ([a[0] + ab[0] * v, a[1] + ab[1] * v, a[2] + ab[2] * v], true); }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 { return (c, true); }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 { let w = d2 / (d2 - d6); return ([a[0] + ac[0] * w, a[1] + ac[1] * w, a[2] + ac[2] * w], true); }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return ([b[0] + bc[0] * w, b[1] + bc[1] * w, b[2] + bc[2] * w], true);
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    ([a[0] + ab[0] * v + ac[0] * w, a[1] + ab[1] * v + ac[1] * w, a[2] + ab[2] * v + ac[2] * w], false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ASH_vecutil_Dist2Tri` 0x109770's region choice is not the exact closest point [M]: the edge
    /// tests run v2→v0, v0→v1, v1→v2 against `e × n`, and a point outside the first two edges gets
    /// flags 3 = vertex v0 outright (the `switch` case 3), whatever the angle there. With an
    /// obtuse v0 the true closest point lies on the v0-v2 edge; the game takes v0.
    #[test]
    fn dist2tri_takes_the_vertex_on_flags_3_like_the_game() {
        let t = [[0.0, 0.0, 0.0], [-2.0, 0.0, 0.5], [2.0, 0.0, 0.5]];
        let pl = winding_plane(&t);
        assert!(pl[1] > 0.99, "the triangle faces +y");
        let p = [1.0, 0.1, -0.5];
        let (d, q, flags) = game_dist2tri(p, &t, pl);
        assert_eq!(flags, 3, "outside the v2→v0 and v0→v1 edges");
        assert_eq!(q, t[0], "case 3 takes v0");
        assert!((d - (1.0f32 + 0.01 + 0.25).sqrt()).abs() < 1e-6);
        let (exact, _) = closest_on_triangle(p, &t);
        assert!(sub(exact, t[0]).iter().any(|c| c.abs() > 0.1), "the exact closest point is on the edge, not v0: {exact:?}");
        // Behind the stored plane: flags 99 and the signed plane distance.
        let (s, _, f) = game_dist2tri([0.0, -0.2, 0.3], &t, pl);
        assert_eq!(f, 99);
        assert!((s + 0.2).abs() < 1e-6);
    }

    /// The node's no-push bit [M Collide_Intersect 0x1ebaa8 disasm 0x1ebaec-0x1ebb04: cel+0x94 /
    /// obj+0xF0 bit 0x40 → HITDATA+0x51 |= 2; Intersect_CylGeom 0x10a530-0x10a538 `andi 6` → the
    /// hit is recorded past the push arm]: the same contact pushes without the bit and not with it.
    #[test]
    fn a_pass_flagged_node_never_pushes_the_cylinder() {
        let wall = [[-2.0, -1.0, 0.0], [2.0, -1.0, 0.0], [0.0, 3.0, 0.0]];
        let pl = winding_plane(&wall);
        let push = |nopush: bool| {
            let (mut a, mut b) = ([0.0, 0.275, 0.3], [0.0, -0.55, 0.3]);
            let (mut total, mut walkable, mut pick) = ([0f32; 3], false, false);
            cyl_game_contact(&wall, pl, &mut a, &mut b, 0.55, &mut total, &mut walkable, &mut pick, nopush);
            total
        };
        assert!((push(false)[2] - 0.25).abs() < 1e-5, "an ordinary node pushes out to r");
        assert_eq!(push(true), [0.0; 3], "a bit-0x40 node records the hit and pushes nothing");
    }

    /// The push reads the triangle's STORED plane, not its vertices' plane [L 07000006 post: the
    /// game rests Bond on the record plane + r, see collide_push_live]. A record 0.0043 in front
    /// of the vertices moves the rest point out by the same 0.0043.
    #[test]
    fn the_push_rests_on_the_stored_plane() {
        let wall = [[-2.0, -1.0, 0.0], [2.0, -1.0, 0.0], [0.0, 3.0, 0.0]];
        let rest = |pl: [f32; 4]| {
            let (mut a, mut b) = ([0.0, 0.275, 0.3], [0.0, -0.55, 0.3]);
            let (mut total, mut walkable, mut pick) = ([0f32; 3], false, false);
            cyl_game_contact(&wall, pl, &mut a, &mut b, 0.55, &mut total, &mut walkable, &mut pick, false);
            a[2]
        };
        assert!((rest([0.0, 0.0, 1.0, 0.0]) - 0.55).abs() < 1e-6);
        assert!((rest([0.0, 0.0, 1.0, -0.0043]) - 0.5543).abs() < 1e-6, "the record plane sits at z 0.0043");
    }

    /// The game's cylinder push is one-sided [M Intersect_CylGeom 0x109da0: Dist2Tri 0x109770
    /// flags 99 for a query point behind the plane → skip (0x10a33c / 0x10a528), and the push arm
    /// needs `dot(p − closest, n) > 0` (0x10a548-0x10a570) with the closest point the Dist2Tri
    /// out-argument at HITTEST+0x50 (0x10a2fc / 0x10a4f0 `addiu t2,s1,0x50`)]. A wall facing +z:
    /// the spine 0.3 in front is pushed out to r along +z; the same spine 0.3 BEHIND the face
    /// gets no push at all (the old port pushed it back through, two-sided).
    #[test]
    fn the_cylinder_push_is_one_sided_like_the_game() {
        let wall = [[-2.0, -1.0, 0.0], [2.0, -1.0, 0.0], [0.0, 3.0, 0.0]];
        assert!(dot(cross(sub(wall[1], wall[0]), sub(wall[2], wall[0])), [0.0, 0.0, 1.0]) > 0.0, "the wall faces +z");
        let push = |z: f32| {
            let (mut a, mut b) = ([0.0, 0.275, z], [0.0, -0.4847, z]);
            let (mut total, mut walkable, mut pick) = ([0f32; 3], false, false);
            capsule_tri_contact(&wall, 0, &mut a, &mut b, 0.55, 0.65, &mut total, &mut walkable, &mut pick, false, false, [0.0; 3]);
            total
        };
        let front = push(0.3);
        assert!((front[2] - 0.25).abs() < 1e-5 && front[0].abs() < 1e-6 && front[1].abs() < 1e-6, "front contact: out to r along +z, got {front:?}");
        let behind = push(-0.3);
        assert_eq!(behind, [0.0; 3], "a spine behind the face plane is never pushed [M flags 99]");
    }

    /// perf-240e: the grid's object sequence equals the linear scan's for every query — random
    /// triangles of mixed sizes (incl. one spanning the whole set → `always`), random segments of
    /// every length (vertical floor rays, long sight lines, zero-length, axis-parallel). The sister
    /// half proves the comparison can fail: a grid with one cell's list emptied drops an object.
    #[test]
    fn grid_candidates_equal_the_scan() {
        let mut s = 0x1234_5678u32;
        let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s as f32 / u32::MAX as f32) * 2.0 - 1.0 };
        let mut g = Geo::default();
        for i in 0..3000 {
            let c = [rnd() * 120.0, rnd() * 20.0, rnd() * 120.0];
            let r = if i % 97 == 0 { 30.0 } else { 0.2 + rnd().abs() * 3.0 };
            let tri = [c, [c[0] + rnd() * r, c[1] + rnd() * r, c[2] + rnd() * r], [c[0] + rnd() * r, c[1] + rnd() * r, c[2] + rnd() * r]];
            g.push(std::iter::once((tri, 0u8)));
        }
        g.push(std::iter::once(([[-500.0, 0.0, -500.0], [500.0, 0.0, -500.0], [0.0, 0.0, 500.0]], 0u8)));
        g.chunk(16);
        let grid = g.grid.as_ref().expect("grid built");
        assert!(!grid.always.is_empty(), "the map-wide triangle sits on the always list");
        let idx = |o: &Object| ((o as *const Object as usize - g.objects.as_ptr() as usize) / std::mem::size_of::<Object>()) as u32;
        let (mut nonempty, mut blocked) = (0, 0);
        for q in 0..20000 {
            let a = [rnd() * 130.0, rnd() * 25.0, rnd() * 130.0];
            let b = match q % 5 {
                0 => [a[0], a[1] - 1.6 - rnd().abs(), a[2]],
                1 => [a[0] + rnd() * 40.0, a[1] + rnd() * 5.0, a[2] + rnd() * 40.0],
                2 => a,
                3 => [a[0] + rnd() * 3.0, a[1], a[2]],
                _ => [rnd() * 130.0, rnd() * 25.0, rnd() * 130.0],
            };
            let fast: Vec<u32> = along(&g, a, b).map(idx).collect();
            let scan: Vec<u32> = along_scan(&g, a, b).map(idx).collect();
            assert_eq!(fast, scan, "query {q}: {a:?} -> {b:?}");
            if !scan.is_empty() { nonempty += 1; }
            // The lazy yes/no walk: the same answer as the scan, and the same object set.
            let d = sub(b, a);
            let any = g.any_hit(a, b, &mut |o| obj_blocks(&g, o, a, d, false)).expect("walkable");
            assert_eq!(any, along_scan(&g, a, b).any(|o| obj_blocks(&g, o, a, d, false)), "any-hit query {q}");
            let mut seen: Vec<u32> = Vec::new();
            assert!(!g.any_hit(a, b, &mut |o| { seen.push(idx(o)); false }).unwrap());
            seen.sort_unstable();
            let mut all_scan: Vec<u32> = along_scan(&g, a, b).map(idx).collect();
            all_scan.sort_unstable();
            assert_eq!(seen, all_scan, "any-hit object set, query {q}");
            if any { blocked += 1; }
        }
        assert!(nonempty > 5000, "the queries reach geometry ({nonempty})");
        assert!(blocked > 1000, "the yes/no queries see hits ({blocked})");
        // Sister: break one populated cell; some query through it must now differ from the scan.
        let grid = g.grid.as_mut().unwrap();
        let c = (0..grid.start.len() - 1).max_by_key(|&c| grid.start[c + 1] - grid.start[c]).unwrap();
        let (lo, hi) = (grid.start[c] as usize, grid.start[c + 1] as usize);
        let removed: Vec<u32> = grid.items[lo..hi].to_vec();
        for v in &mut grid.items[lo..hi] { *v = u32::MAX; }
        let (cell, origin, dims) = (grid.cell, grid.origin, grid.dims);
        let (x, y, z) = (c % dims[0], (c / dims[0]) % dims[1], c / (dims[0] * dims[1]));
        let centre = [origin[0] + (x as f32 + 0.5) * cell, origin[1] + (y as f32 + 0.5) * cell, origin[2] + (z as f32 + 0.5) * cell];
        let mut differs = false;
        for o in &removed {
            let ob = &g.objects[*o as usize];
            let (ilo, ihi) = ([0, 1, 2].map(|k| ob.lo[k].max(centre[k] - 0.4 * cell)), [0, 1, 2].map(|k| ob.hi[k].min(centre[k] + 0.4 * cell)));
            if (0..3).any(|k| ilo[k] > ihi[k]) { continue; }
            let m = [0, 1, 2].map(|k| (ilo[k] + ihi[k]) * 0.5);
            let (a, b) = ([m[0], m[1] + 0.01, m[2]], [m[0], m[1] - 0.01, m[2]]);
            let cand = g.grid.as_ref().unwrap().candidates(a, b).unwrap();
            let scan: Vec<u32> = along_scan(&g, a, b).map(idx).collect();
            if scan.iter().any(|s| !cand.contains(s)) { differs = true; break; }
        }
        assert!(differs, "a grid missing one cell's objects is caught by the comparison");
    }

    fn world(tris: Vec<[V3; 3]>) -> CollisionWorld {
        let n = tris.len();
        let stat = Geo { mats: vec![0; n], tris, objects: vec![Object { lo: [-10.0; 3], hi: [10.0; 3], tris: 0..n }], oneway: vec![false; n], planes: Vec::new(), groups: Vec::new(), owners: Vec::new(), grid: None,
            pass: vec![false; n] };
        CollisionWorld { stat, missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(), glist_flags: Default::default(), scope: None, aim_pick: Vec::new(), hurt_parts: Default::default(), stat_hurts: Default::default(), hurt_hits: Default::default() }
    }

    /// fix-safe08b: the straddle walk. A wall assigned to an exterior cell with NO portal from the
    /// query's cell is never tested by the scoped actor queries (`Collide_StraddleCels` 0x1eac98:
    /// the exterior cel is not portal-visible from the bedroom); the flat queries still hit it; a
    /// portal the capsule straddles brings the wall back; and the take ray skips the surface classes
    /// the 0x721 filter drops (`Collide_Intersect` 0x1ebaa8's tail: bit 0x1 → classes 0xd/0xe).
    #[test]
    fn scoped_actor_queries_keep_only_the_straddle_cels() {
        // A wall quad at x = 2 (bedroom side, 1.5 units from the capsule) — its collision object is
        // assigned to cell 1 (the "exterior"): its world sphere centre (2, 1, 0) lies in cell 1's box.
        // Wound with the stored normal facing −x (west, at the capsule) — the disc's convention for
        // a wall that stops rays/capsules from the west side (0x10a8c8 one-sided).
        let wall = [
            [[2.0, 0.0, -2.0], [2.0, 2.0, 2.0], [2.0, 2.0, -2.0]],
            [[2.0, 0.0, -2.0], [2.0, 0.0, 2.0], [2.0, 2.0, 2.0]],
        ];
        let mut stat = Geo::default();
        for t in wall { stat.push(std::iter::once((t, 0u8))); }
        stat.chunk(16);
        let cell_centre = |lo: V3, hi: V3| [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
        let mut graph = ScopeGraph {
            cells: vec![([-8.0, -8.0, -8.0], [1.9, 8.0, 8.0]), ([1.95, -8.0, -8.0], [8.0, 8.0, 8.0])],
            portals: Vec::new(),
            room: vec![true, true],
        };
        // The wall's centre (2, 1, 0) → cell 1. Bucket by the same rule build_scoped uses.
        let mut scope_cells = vec![Vec::new(); graph.cells.len()];
        let mut always = Vec::new();
        for (run, _) in stat.owners.iter().enumerate() {
            let lo = stat.objects[run].lo; let hi = stat.objects[run].hi;
            let c = cell_centre(lo, hi);
            match graph.cells.iter().position(|(lo, hi)| (0..3).all(|k| lo[k] <= c[k] && c[k] <= hi[k])) {
                Some(i) => scope_cells[i].push(run as u32),
                None => always.push(run as u32),
            }
        }
        let mk = |graph: ScopeGraph, cells: Vec<Vec<u32>>| CollisionWorld {
            stat: Geo { tris: stat.tris.clone(), mats: stat.mats.clone(), oneway: stat.oneway.clone(), planes: stat.planes.clone(), objects: stat.objects.clone(), groups: Vec::new(), owners: Vec::new(), grid: None, pass: stat.pass.clone() },
            missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(),
            scope: Some(ScopeData { graph, cells, always: always.clone() }),
            aim_pick: Vec::new(),
            hurt_parts: Default::default(),
            stat_hurts: Default::default(),
            hurt_hits: Default::default(),
            glist_flags: Default::default(),
        };
        let w = mk(graph.clone(), scope_cells.clone());
        // The capsule stands in cell 0, 1 unit west of the wall: the flat world pushes it out; the
        // scoped one does not (cell 1 is portal-unreachable).
        let (flat, _) = w.capsule_push([1.6, 1.0, 0.0], [1.6, 1.2, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(flat[0] < -0.1, "flat: pushed west of the wall {flat:?}");
        let (scoped, _) = w.capsule_push_scoped(Some(0), [1.6, 1.0, 0.0], [1.6, 1.2, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert_eq!(scoped, [0.0; 3], "scoped: the portal-unreachable wall is not tested");
        // The floor ray behaves the same way: a ray THROUGH the wall plane.
        assert!(w.segment_hit([1.5, 1.0, 0.0], [2.5, 1.0, 0.0]).is_some(), "flat segment_hit still sees the wall");
        assert!(w.segment_hit_scoped(Some(0), [1.5, 1.0, 0.0], [2.5, 1.0, 0.0]).is_none(), "the scoped floor ray skips the unreachable wall");
        // Sister: with a portal the capsule straddles (a quad across its path), the wall is back.
        graph.portals.push(ScopePortal { tris: [[[1.8, 0.0, -4.0], [1.8, 4.0, -4.0], [1.8, 4.0, 4.0]], [[1.8, 0.0, -4.0], [1.8, 4.0, 4.0], [1.8, 0.0, 4.0]]], a: 0, b: 1, centre: [1.8, 2.0, 0.0] });
        scope_cells[1].push(0);
        let w2 = mk(graph, scope_cells);
        let (scoped2, _) = w2.capsule_push_scoped(Some(0), [1.6, 1.0, 0.0], [1.6, 1.2, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(scoped2[0] < -0.1, "with the straddled portal the wall blocks again {scoped2:?}");
        // The take ray's surface filter: a mat-0xd triangle in the START cell is skipped by
        // segment_take_scoped (the 0x721 bit 0x1) while the flat segment_actor still hits it.
        let mut stat2 = Geo::default();
        let tri: [[V3; 3]; 1] = [[[-1.0, 0.0, 2.0], [0.0, 1.5, 2.0], [1.0, 0.0, 2.0]]];
        for t in tri { stat2.push(std::iter::once((t, 0xd))); }
        stat2.chunk(16);
        let w3 = CollisionWorld {
            stat: stat2, missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(),
            scope: Some(ScopeData { graph: ScopeGraph { cells: vec![([-8.0; 3], [8.0; 3])], portals: Vec::new(), room: vec![true] }, cells: vec![vec![0]], always: Vec::new() }),
            aim_pick: Vec::new(),
            hurt_parts: Default::default(),
            stat_hurts: Default::default(),
            hurt_hits: Default::default(),
            glist_flags: Default::default(),
        };
        assert!(w3.segment_actor([0.0, 0.5, 0.0], [0.0, 0.5, 4.0]).is_some(), "flat: the mat-0xd tri blocks");
        assert!(w3.segment_take_scoped(Some(0), [0.0, 0.5, 0.0], [0.0, 0.5, 4.0]).is_none(), "the take's 0x721 filter skips the mat-0xd tri");
        assert!(w3.segment_take_scoped(None, [0.0, 0.5, 0.0], [0.0, 0.5, 4.0]).is_some(), "unmapped cell: the flat fallback keeps the old behaviour");
    }

    /// level-11-stairwell-bullet-wall-4: the bullet flight's cel-scoped pick. [M Collide_Pick
    /// 0x1eb320:125 — the candidate nodes come ONLY from Collide_StraddleCels' BFS; the flying
    /// bullet re-feeds its start cel per tick, disasm 0x12f0cc-0x12f0d8] — a wall in a
    /// portal-unreachable cel stops the flat trace but not the scoped one; a straddled portal
    /// brings it back; the 0x40 pass drop rides the scoped walk like the flat one
    /// [M 0x1ebff0-0x1ec010]; an unmapped cell falls back to the flat answer.
    #[test]
    fn the_bullets_scoped_pick_skies_the_portal_unreachable_walls() {
        let wall = [
            [[2.0, 0.0, -2.0], [2.0, 2.0, 2.0], [2.0, 2.0, -2.0]],
            [[2.0, 0.0, -2.0], [2.0, 0.0, 2.0], [2.0, 2.0, 2.0]],
        ];
        let mut stat = Geo::default();
        for t in wall { stat.push(std::iter::once((t, 0x0au8))); }
        stat.chunk(16);
        let cell_centre = |lo: V3, hi: V3| [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
        let mut graph = ScopeGraph {
            cells: vec![([-8.0, -8.0, -8.0], [1.9, 8.0, 8.0]), ([1.95, -8.0, -8.0], [8.0, 8.0, 8.0])],
            portals: Vec::new(),
            room: vec![true, true],
        };
        let mut scope_cells = vec![Vec::new(); graph.cells.len()];
        let mut always = Vec::new();
        for (run, _) in stat.owners.iter().enumerate() {
            let c = cell_centre(stat.objects[run].lo, stat.objects[run].hi);
            match graph.cells.iter().position(|(lo, hi)| (0..3).all(|k| lo[k] <= c[k] && c[k] <= hi[k])) {
                Some(i) => scope_cells[i].push(run as u32),
                None => always.push(run as u32),
            }
        }
        let mk = |graph: ScopeGraph, cells: Vec<Vec<u32>>| CollisionWorld {
            stat: Geo { tris: stat.tris.clone(), mats: stat.mats.clone(), oneway: stat.oneway.clone(), planes: stat.planes.clone(), objects: stat.objects.clone(), groups: Vec::new(), owners: Vec::new(), grid: None, pass: stat.pass.clone() },
            missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(),
            scope: Some(ScopeData { graph, cells, always: always.clone() }),
            aim_pick: Vec::new(),
            hurt_parts: Default::default(),
            stat_hurts: Default::default(),
            hurt_hits: Default::default(),
            glist_flags: Default::default(),
        };
        let ray = ([1.5, 1.0, 0.0], [3.5, 1.0, 0.0]);
        let w = mk(graph.clone(), scope_cells.clone());
        assert!(w.segment_bullet(ray.0, ray.1).is_some(), "flat: the wall stops the round");
        assert!(w.segment_bullet_scoped(Some(0), ray.0, ray.1).is_none(),
            "scoped from cell 0: the wall's cell 1 is portal-unreachable — the round flies on [M 0x1eb320:125]");
        // Sister: a straddled portal brings the wall back into the pick.
        graph.portals.push(ScopePortal { tris: [[[1.8, 0.0, -4.0], [1.8, 4.0, -4.0], [1.8, 4.0, 4.0]], [[1.8, 0.0, -4.0], [1.8, 4.0, 4.0], [1.8, 0.0, 4.0]]], a: 0, b: 1, centre: [1.8, 2.0, 0.0] });
        scope_cells[1].push(0);
        let w2 = mk(graph, scope_cells);
        assert_eq!(w2.segment_bullet_scoped(Some(0), ray.0, ray.1), w2.segment_bullet(ray.0, ray.1),
            "with the straddled portal the scoped pick stops on the wall like the flat one");
        // The 0x40 pass drop inside the straddled cells: a pass-flagged plane in cell 0 in front of
        // a solid card in cell 0 — the scoped walk skips the plane and stops on the card behind.
        let mut stat3 = Geo::default();
        let fudge = [[[0.0, 0.0, -2.0], [0.0, 2.0, 2.0], [0.0, 2.0, -2.0]]];
        let card = [[[1.0, 0.0, -2.0], [1.0, 2.0, 2.0], [1.0, 2.0, -2.0]]];
        for t in fudge { stat3.push(std::iter::once((t, 0x40u8))); } // the surface byte's pass bit [M 0x1ebf78-80]
        for t in card { stat3.push(std::iter::once((t, 0x0au8))); }
        stat3.chunk(16);
        let w3 = CollisionWorld {
            stat: stat3, missile: Geo::default(), dynamic: Default::default(), shapes: Default::default(), shape_mats: Default::default(), shape_planes: Default::default(), gravity_y: -9.8, shape_flags: Default::default(),
            scope: Some(ScopeData { graph: ScopeGraph { cells: vec![([-8.0; 3], [8.0; 3])], portals: Vec::new(), room: vec![true] }, cells: vec![vec![0, 1]], always: Vec::new() }),
            aim_pick: Vec::new(),
            hurt_parts: Default::default(),
            stat_hurts: Default::default(),
            hurt_hits: Default::default(),
            glist_flags: Default::default(),
        };
        assert_eq!(w3.segment_bullet_scoped(Some(0), [-1.0, 1.0, 0.0], [2.0, 1.0, 0.0]), w3.segment_bullet([-1.0, 1.0, 0.0], [2.0, 1.0, 0.0]),
            "the scoped walk keeps the flat walk's 0x40 drop: the fudge plane passes, the card stops");
        assert!(w3.segment_bullet_scoped(Some(0), [-1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap() > 0.3,
            "the stop is the card at x=1, not the fudge at x=0");
        // Unmapped cell → the flat fallback (the safety net the other scoped queries share).
        assert_eq!(w.segment_bullet_scoped(None, ray.0, ray.1), w.segment_bullet(ray.0, ray.1), "unmapped cell: flat fallback");
        assert_eq!(w.segment_bullet_scoped(Some(9), ray.0, ray.1), w.segment_bullet(ray.0, ray.1), "out-of-range cell: flat fallback");
    }

    /// fix-foliage-bullets: the bullet-family queries (`segment_bullet`, `segment_surface_bullet`)
    /// drop every hit whose hit-data would carry the pass flag — the glist node's flags bit 0x40
    /// (`cel+0x94` [M parsemap_block_map_data_static 0x1d1998:103]) or the surface byte's bit 0x40
    /// (`Collide_Intersect` 0x1ebaa8 disasm 0x1ebf78-0x1ebf80 sets `HITDATA+0x51` bit 1 from
    /// either; bit 0x8 of the query's flags — the aim trace 0x20a/0x208, `Bullet_homing`'s LOS 8 —
    /// then drops the hit at disasm 0x1ebff0-0x1ec010) — while the flat queries still report them.
    /// The surface byte's bit 0x80 does NOT drop: its trace-side OR is gated on HITTEST+0x98
    /// bit 0x1 (disasm 0x1ebf8c-0x1ebf94), which the bullet flags clear — its 50/50 stays in the
    /// walk's roll (`Collide_Update` 0x1ea398:217-220).
    #[test]
    fn bullet_queries_drop_the_pass_flagged_hits() {
        // Rays fly +x. Three cards before a solid class-10 (0x0a) wall at x = 5:
        // x = 1 a node-flagged leaf card (class 0), x = 2 a mat-0x40 card (no node flag),
        // x = 3 a mat-0x80 card, all facing −x; the wall at x = 5 faces −x.
        let face = |x: f32, m: u8, pass: bool| -> ([[f32; 3]; 3], u8, bool) { ([[x, 0.0, -1.0], [x, 2.0, 1.0], [x, 2.0, -1.0]], m, pass) };
        let w = CollisionWorld::from_triangles_flags(vec![
            face(1.0, 0x00, true),   // the 07000005 tree nodes: glist flags 0x41 [D]
            face(2.0, 0x40, false),  // the leaf cards' material-level pass bit
            face(3.0, 0x80, false),  // the random-pass material: NOT dropped by the trace
            face(5.0, 0x0a, false),  // solid terrain
        ]);
        let from = [0.0f32, 1.0, 0.0];
        let to = [8.0f32, 1.0, 0.0];
        // The flat queries still see everything (sight, AI, the cage rays).
        assert!((w.segment(from, to).unwrap() - 1.0 / 8.0).abs() < 1e-6, "flat: the node-flagged leaf blocks");
        // The bullet trace reports only the mat-0x80 card at x = 3 (3/8 of the ray).
        let tb = w.segment_bullet(from, to).unwrap();
        assert!((tb - 3.0 / 8.0).abs() < 1e-6, "bullet: the node flag and the 0x40 byte drop, the 0x80 card is the first report (got t={tb})");
        let (_, n, m) = w.segment_surface_bullet(from, to).unwrap();
        assert_eq!(m, 0x80, "bullet surface: the first report is the 0x80 card");
        assert!(n[0] < 0.0, "the normal faces the ray");
        // Sister: remove the 0x80 card — the bullet trace reports the WALL behind the foliage.
        let w2 = CollisionWorld::from_triangles_flags(vec![face(1.0, 0x00, true), face(2.0, 0x40, false), face(5.0, 0x0a, false)]);
        let t2 = w2.segment_bullet(from, to).unwrap();
        assert!((t2 - 5.0 / 8.0).abs() < 1e-6, "bullet: only the wall remains (got t={t2})");
        let (_, _, m2) = w2.segment_surface_bullet(from, to).unwrap();
        assert_eq!(m2, 0x0a, "the hit surface is the class-10 wall behind the tree");
        // And the flat query still hits the leaf first there (the game's sight keeps the foliage).
        assert!((w2.segment(from, to).unwrap() - 1.0 / 8.0).abs() < 1e-6, "flat: the leaf still blocks sight");
    }

    /// los-mask-join: a breakable pane under the masked rays. The game picks a pane like any
    /// object (`Collide_PickObj` 0x1eae80:72-82 admits it while its glist word misses the
    /// mask's skip set) and a mask-0x8 query drops the hit only through the glist's 0x40 or the
    /// surface's 0x40/0x80 [M `Collide_Intersect` 0x1ebaa8:93-99, :305-310, :317-319]. So a pane
    /// with glist word 0 stops the 0xc beam reach whatever its material; the 0xe sensor/auto-aim
    /// ray and guard vision 0xa27 both carry bit 0x2, so they drop class-0x10 glass [M :314-316]
    /// and stop on a plain 0x0F pane. The port's step probe (`move_probe_clear`) never sees a
    /// pane (no game query; the body push holds the guard at the glass).
    #[test]
    fn masked_rays_read_a_panes_glist_word_not_its_baked_pass() {
        let face = vec![[[0.0, 0.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, 1.0]]];
        let at = |x: f32| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 0.0, 0.0, 1.0]];
        let (a, b) = ([0.0, 0.0, 0.3], [10.0, 0.0, 0.3]);
        for (mat, glass) in [(0x0fu8, false), (0x10, true)] {
            let mut w = world(Vec::new());
            w.shapes.insert(7, face.clone());
            w.shape_mats.insert(7, vec![mat]);
            w.set_dynamic(&[(PANE_PART | 3, 7, at(5.0))]);
            // Mask 0x8 (the beam reach 0xc): the pane's word carries no 0x40 — the hit stays.
            assert!(w.line_of_sight_hit(a, b, LOS_PROBE_8).is_some_and(|t| (t - 0.5).abs() < 1e-5),
                "mat {mat:#x}: the 0xc beam stops on the pane");
            assert!(!w.line_of_sight_masked(a, b, LOS_PROBE_8), "mat {mat:#x}: 0xc blocked");
            // 0xe (sensor cone, auto-aim) carries 0x2: glass drops, the plain pane blocks.
            assert_eq!(w.line_of_sight_masked(a, b, LOS_SENSOR), glass, "mat {mat:#x}: 0xe");
            // Guard vision 0xa27: the same 0x2 drop.
            assert_eq!(w.line_of_sight_masked(a, b, LOS_GUARD_VISION), glass, "mat {mat:#x}: 0xa27");
            // The step probe leaves the pane out.
            assert!(w.move_probe_clear(a, b), "mat {mat:#x}: the guard step probe skips panes");
            // Sister: the same part as a non-pane object blocks the step probe.
            w.set_dynamic(&[(0x100_0000_0003, 7, at(5.0))]);
            assert!(!w.move_probe_clear(a, b), "mat {mat:#x}: a door part blocks the step probe");
        }
    }

    #[test]
    fn moving_objects_collide_where_they_are() {
        // One unit triangle in object space as glist 7, placed at x = 5 by the matrix (wound so its
        // plane normal faces −x, the way the disc winds a wall that stops +x rays — 0x10a8c8).
        let mut w = world(Vec::new());
        w.shapes.insert(7, vec![[[0.0, 0.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, 1.0]]]);
        let at = |x: f32| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 0.0, 0.0, 1.0]];
        w.set_dynamic(&[(1, 7, at(5.0))]);
        assert!((w.segment([0.0, 0.0, 0.3], [10.0, 0.0, 0.3]).unwrap() - 0.5).abs() < 1e-5);
        // The ground moved 0.5 along x since the last call.
        w.set_dynamic(&[(1, 7, at(5.5))]);
        let g = w.ground_motion([0.0, 0.0, 0.3], [10.0, 0.0, 0.3]).unwrap();
        assert!((g.delta[0] - 0.5).abs() < 1e-6 && g.turn.abs() < 1e-6, "{g:?}");
        // Sister: moved away, the same segment is clear; an unknown glist adds nothing.
        w.set_dynamic(&[(1, 7, at(50.0)), (2, 8, at(5.0))]);
        assert!(w.segment([0.0, 0.0, 0.3], [10.0, 0.0, 0.3]).is_none());
        assert!(w.ground_motion([0.0, 0.0, 0.3], [10.0, 0.0, 0.3]).is_none());
    }

    /// The host of a hit (`HITDATA+0x54` cel / `+0x58` object [M Effect_Create 0x1ce688:64-66]):
    /// a moving part reports its id and live matrix; a static face in front of it reports a cel
    /// host. Sister: `segment_surface_flags` keeps its answer.
    #[test]
    fn a_hit_names_its_host() {
        let mut w = world(vec![[[2.0, 0.0, -1.0], [2.0, -1.0, 1.0], [2.0, 1.0, 1.0]]]);
        w.shapes.insert(7, vec![[[0.0, 0.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, 1.0]]]);
        let at = |x: f32| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 0.0, 0.0, 1.0]];
        w.set_dynamic(&[(0x100_0000_0003, 7, at(1.0))]);
        let (t, _, _, _, host) = w.segment_surface_host([0.0, 0.0, 0.3], [10.0, 0.0, 0.3], false).unwrap();
        assert!((t - 0.1).abs() < 1e-5);
        assert_eq!(host, HitHost::Object(0x100_0000_0003, at(1.0)), "the door part in front");
        assert_eq!(w.dynamic_matrix(0x100_0000_0003), Some(at(1.0)));
        // Moved behind the static face: the static face is the host.
        w.set_dynamic(&[(0x100_0000_0003, 7, at(3.0))]);
        let (t, _, _, _, host) = w.segment_surface_host([0.0, 0.0, 0.3], [10.0, 0.0, 0.3], false).unwrap();
        assert!((t - 0.2).abs() < 1e-5);
        assert_eq!(host, HitHost::Cel(None), "a static face (no scope: the cel is unknown)");
        let (t2, _, _, _) = w.segment_surface_flags([0.0, 0.0, 0.3], [10.0, 0.0, 0.3], false).unwrap();
        assert_eq!(t2, t, "the flags query is the host query minus the host");
    }

    #[test]
    fn segments_hit_floors_and_walls() {
        // A floor quad at y = 0 and a wall at z = 5.
        // Disc winding: the stored plane normal = +cross(v1−v0, v2−v0) faces UP on every real floor
        // (probe on the disc: 7,246 up / 0 down), and `Intersect_RayGeom` 0x10a8c8 skips a triangle
        // when dot(plane_normal, ray_dir) >= 0 — so a down-ray only hits an up-wound floor.
        let w = world(vec![
            [[-5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [5.0, 0.0, -5.0]], [[-5.0, 0.0, -5.0], [-5.0, 0.0, 5.0], [5.0, 0.0, 5.0]],
            [[-5.0, 0.0, 5.0], [5.0, 3.0, 5.0], [5.0, 0.0, 5.0]], [[-5.0, 0.0, 5.0], [-5.0, 3.0, 5.0], [5.0, 3.0, 5.0]],
        ]);
        assert_eq!(w.floor_below([1.0, 1.1, 1.0], 3.0), Some(0.0));
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [0.0, 1.0, 4.9], LOS_PROBE_8));
        assert!(!w.line_of_sight([0.0, 1.0, 0.0], [0.0, 1.0, 6.0], LOS_PROBE_8));
        assert!(w.line_of_sight([0.0, 4.0, 0.0], [0.0, 4.0, 6.0], LOS_PROBE_8), "over the wall");
    }

    /// The sight-class mask 0xa27 (`DroneVision_CanSeeObjectFrom` 0x176f18 ORs it into every
    /// `Collide_LineOfSight` — immediates 0x176fec/0x1770b0): the masked ray drops the hits the
    /// game's `Collide_Intersect` 0x1ebaa8 tail drops for it (0x40-flagged material byte
    /// [0x1ebaa8:301], materials 0xD/0xE [:311], material 0x10 [:314]) and skips the 0x1000-flagged
    /// nodes (mask bit 0x20, `Collide_Pick` 0x1eb320:149-152 — the port's missile cage), while the
    /// flat `segment` still reports them. A plain wall (any other material) blocks BOTH.
    #[test]
    fn sight_mask_drops_the_0xa27_classes_but_not_walls() {
        // Rays fly +x. Cards facing −x at x = 1..4, a solid class-10 (0x0a) wall at x = 6.
        let face = |x: f32, m: u8| -> ([[f32; 3]; 3], u8, bool) { ([[x, 0.0, -1.0], [x, 2.0, 1.0], [x, 2.0, -1.0]], m, false) };
        let from = [0.0f32, 1.0, 0.0];
        let to = [8.0f32, 1.0, 0.0];
        // Each class alone: the flat ray reports it at x/8, the sight ray reports the wall behind.
        for (x, m, why) in [
            (1.0f32, 0x40u8, "the 0x40 material byte [M 0x1ebaa8:301]"),
            (2.0, 0x0d, "material 0xD [M 0x1ebaa8:311]"),
            (3.0, 0x0e, "material 0xE [M 0x1ebaa8:311]"),
            (4.0, 0x10, "material 0x10 [M 0x1ebaa8:314]"),
        ] {
            let w = CollisionWorld::from_triangles_flags(vec![face(x, m), face(6.0, 0x0a)]);
            let traw = w.segment(from, to).unwrap();
            assert!((traw - x / 8.0).abs() < 1e-6, "flat segment reports the {why} card (t={traw})");
            let tm = w.segment_masked(from, to).unwrap();
            assert!((tm - 6.0 / 8.0).abs() < 1e-6, "sight ray skips the {why} card, first report is the wall (t={tm})");
        }
        // Sister (the sister that can fail): a plain wall is NOT a masked class — the sight ray
        // hits it exactly where the flat ray does.
        let w = CollisionWorld::from_triangles_flags(vec![face(2.0, 0x04), face(6.0, 0x0a)]);
        let t1 = w.segment(from, to).unwrap();
        let t2 = w.segment_masked(from, to).unwrap();
        assert!((t1 - 2.0 / 8.0).abs() < 1e-6 && (t2 - 2.0 / 8.0).abs() < 1e-6, "mat-4 geometry blocks both rays (t={t1}/{t2})");
        // The 0x1000-flagged nodes (the missile cage) are skipped by the sight ray (mask bit 0x20
        // [M 0x1eb320:149-152]) but stay solid to the flat segment — the same split segment_actor
        // already pins.
        let mut w = CollisionWorld::from_triangles_flags(vec![face(6.0, 0x0a)]);
        w.missile = Geo::default();
        w.missile.push(std::iter::once(([[3.0, 0.0, -1.0], [3.0, 2.0, 1.0], [3.0, 2.0, -1.0]], 0x0a)));
        w.missile.chunk(16);
        assert!(w.segment(from, to).unwrap() < 0.5, "flat: the cage card blocks");
        let tm = w.segment_masked(from, to).unwrap();
        assert!((tm - 6.0 / 8.0).abs() < 1e-6, "sight ray: the cage card is behind the mask bit 0x20 (t={tm})");
    }

    /// capsule-headon-cull-redo: the head-on cull is the game's exact rule [M Intersect_CylGeom
    /// 0x109da0:302-322] — |n·d̂| > 0.999 on the NORMALIZED spine [M the Vec_Normalise at
    /// 0x109f74 before the tri loop; the raw-dot reading is refuted by the stairwell
    /// (exit_aim_01_live) — see the capsule_tri_contact note], skip on the crossing-fraction
    /// half. This test feeds the 1.31-long CLIMB spine directly. A spine crossing an up-facing
    /// floor near its TOP end (f < 0.5) passes through — the jump-through case the old
    /// top-end-side rule also passed; the same face crossed near the BOTTOM end (f > 0.5) is
    /// solid. The old stand-in keyed the cull on |n·y| > 0.7, one band WIDER (0.70-0.763) and
    /// side-keyed on the top end's position: a ~43° slope face (n·y = 0.73) above the capsule was
    /// skipped outright; the game's |n·d̂| = 0.73 < 0.999 does not cull it — the capsule pushes.
    #[test]
    #[ignore = "HEAD_ON_CULL_ON is off until the cull keeps the real-path walks green"]
    fn head_on_cull_uses_the_raw_spine_dot_and_the_crossing_half() {
        // Up-facing floor at y = 0 (wound so cross(e1,e2) = +y), 20×20.
        let floor = vec![
            [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
            [[-10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]],
        ];
        let w = world(floor);
        // The climb spine: 1.31 long, vertical. Crossing at f = a_y / 1.31.
        // f = 0.4 (crossing near the top): the game's cull skips — pass-through from below.
        let (push, _) = w.capsule_push([0.0, 0.524, 0.0], [0.0, 0.524 - 1.31, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert_eq!(push, [0.0; 3], "f=0.4: the up-floor is jumped through from below (push {push:?})");
        // Sister (can fail): f = 0.6 (crossing near the bottom end): solid — pushed up onto the floor.
        let (push, _) = w.capsule_push([0.0, 0.786, 0.0], [0.0, 0.786 - 1.31, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(push[1] > 0.3, "f=0.6: the up-floor is solid underfoot (push {push:?})");
        // The 0.70-0.763 band the old stand-in over-culled: an UP-facing face with n_y = +0.73
        // (≈43°) hanging above the capsule. The game's raw dot 0.73·1.31 = 0.956 < 0.999 does not
        // cull it — the capsule below (on the face's back side) is pushed down off the underside.
        // The old |n·y| > 0.7 + top-end-side rule skipped it outright (push 0).
        // Verts: e1 = [−4,0,0], e2 = [0,−3.745,4] → n = [0, 16, 14.98], n̂ = [0, 0.73, 0.684];
        // the face's y at (0,0) is 1.6275, the spine top a_y = 1.2 sits 0.31 below the plane.
        let slope = vec![[
            [2.0, 3.5, -2.0],
            [-2.0, 3.5, -2.0],
            [2.0, 3.5 - 3.745, 2.0],
        ]];
        let w = world(slope);
        let (push, _) = w.capsule_push([0.0, 1.2, 0.0], [0.0, 1.2 - 1.31, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(push[1] < -0.05, "n·y=0.73 (in the old 0.7-0.763 over-cull band): the game's cull \
            does not skip it — the capsule is pushed off the underside (push {push:?})");
    }

    /// capsule-headon-cull-redo: the walk spine (0.7597 [L ee_start_05 BL 0x16cf0f0]) culls ONLY
    /// within the ~2.6° horizontal cone (|n·ŷ| > 0.999 on the normalized spine) — a 43° slope
    /// face above the capsule (n·y = 0.73, the old stand-in's 0.70-0.763 over-cull band) is
    /// TESTED and pushes; a FLAT floor crossed in the spine's TOP half (f < 0.5) IS culled — the
    /// game's jump-through, which the old top-end-side rule refused (a above the plane → push).
    #[test]
    #[ignore = "HEAD_ON_CULL_ON is off until the cull keeps the real-path walks green"]
    fn walk_spine_culls_only_near_flat_faces() {
        // Flat floor crossed at f = 0.4 of the walk spine: culled — pass-through from below.
        let floor = vec![
            [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
            [[-10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]],
        ];
        let w = world(floor);
        let (push, _) = w.capsule_push([0.0, 0.30388, 0.0], [0.0, 0.30388 - 0.7597, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert_eq!(push, [0.0; 3], "walk spine, flat floor at f=0.4: the game's cull skips it (push {push:?})");
        // Sister (can fail): the same floor crossed in the BOTTOM half (f = 0.6): solid.
        let (push, _) = w.capsule_push([0.0, 0.4558, 0.0], [0.0, 0.4558 - 0.7597, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(push[1] > 0.3, "walk spine, flat floor at f=0.6: solid underfoot (push {push:?})");
        // The 43° slope above the capsule: n·d̂ = 0.73 < 0.999 — NOT culled (the old |n·y| > 0.7
        // rule skipped it outright); the capsule below is pushed off the underside.
        let slope = vec![[
            [2.0, 3.5, -2.0],
            [-2.0, 3.5, -2.0],
            [2.0, 3.5 - 3.745, 2.0],
        ]];
        let w = world(slope);
        let (push, _) = w.capsule_push([0.0, 1.2, 0.0], [0.0, 1.2 - 0.7597, 0.0], 0.55, false, [1.0e9, 1.0e9, 1.0e9]);
        assert!(push[1] < -0.05, "n·y=0.73 on the walk spine: no cull — pushed off the underside (push {push:?})");
    }

    /// capsule-headon-cull-redo: `line_of_sight` applies the CALLER's game mask — the drops
    /// differ per mask [M Collide_Intersect 0x1ebaa8:300-319, Collide_Pick 0x1eb320:140-152]:
    /// guard vision 0xa27 drops surface-0x40 (bit 0x800) and the classes but NOT node-flagged
    /// cels and NOT the 0x1000 cage... (0xa27 DOES carry bit 0x20 — the cage is skipped); the
    /// crouch/jump headroom 0xd (9|4) carries bit 0x8, so it drops node-flagged cels AND the
    /// surface-0x40/0x80 hits ([M 0x1ebaa8:305-307 sets HITDATA+0x51 |= 2 for surf & 0x40/0x80;
    /// :317-319 drops the hit when the mask's bit 0x8 sees that bit] — the earlier "but NOT
    /// surface-0x40" here was the TEST's misread, fixed 2026-11-08 markers-world-objects).
    #[test]
    fn line_of_sight_applies_the_callers_game_mask() {
        let face = |m: u8| [[2.0, 0.0, -1.0], [2.0, 2.0, 1.0], [2.0, 2.0, -1.0]];
        // A surface-0x40 card between the endpoints: BOTH caller masks see through it — guard
        // vision by its 0x800 bit [M 0x1ebaa8:300-302], the headroom by its 0x8 bit against the
        // HITDATA+0x51 |= 2 the surf-&0x40 hit carries [M 0x1ebaa8:305-307 + :317-319].
        let w = CollisionWorld::from_triangles_flags(vec![(face(0x04), 0x44, false)]);
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_GUARD_VISION),
            "guard vision drops the surface-0x40 card [M 0x1ebaa8:300-302]");
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_PLAYER_HEADROOM),
            "the headroom mask's bit 0x8 drops the surface-0x40 card [M 0x1ebaa8:305-307+317-319]");
        // A NODE-flagged card (the placement glist bit 0x40): the headroom mask's bit 0x8 drops
        // it; guard vision (0xa27 has NO bit 0x8) does NOT — the card blocks.
        let w = CollisionWorld::from_triangles_flags(vec![(face(0x04), 0x04, true)]);
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_PLAYER_HEADROOM),
            "the headroom mask drops node-flagged cels [M 0x1ebaa8:317-319]");
        assert!(!w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_GUARD_VISION),
            "0xa27 has no bit 0x8 — the node-flagged card blocks guard vision");
        // A class-0x10 card: both masks drop it (0xa27 bit 0x2, 0xd bit 0x1 covers 0xd/0xe only —
        // class 0x10 is dropped by bit 0x2, which 0xd lacks). So: guard vision drops, headroom blocks.
        let w = CollisionWorld::from_triangles_flags(vec![(face(0x04), 0x10, false)]);
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_GUARD_VISION),
            "guard vision drops class 0x10 [M 0x1ebaa8:314-316]");
        assert!(!w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_PLAYER_HEADROOM),
            "the headroom mask (9|4) has no 0x2 bit — class 0x10 blocks");
        // The 0x1000 cage (the port's missile set): guard vision's bit 0x20 skips it; the
        // headroom mask (no 0x20) still tests it.
        let mut w = CollisionWorld::from_triangles_flags(vec![]);
        w.missile.push(std::iter::once((face(0x0a), 0x0a)));
        w.missile.chunk(16);
        assert!(w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_GUARD_VISION),
            "guard vision skips the 0x1000 cage [M 0x1eb320:145-152]");
        assert!(!w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], LOS_PLAYER_HEADROOM),
            "the headroom mask has no 0x20 bit — the cage blocks");
        // Sister (can fail): an unflagged plain card blocks every mask.
        let w = CollisionWorld::from_triangles_flags(vec![(face(0x04), 0x04, false)]);
        for (name, m) in [("guard", LOS_GUARD_VISION), ("headroom", LOS_PLAYER_HEADROOM)] {
            assert!(!w.line_of_sight([0.0, 1.0, 0.0], [4.0, 1.0, 0.0], m), "{name}: plain geometry blocks");
        }
    }

    /// bullet-pass-water: the flying round's trace on the real 07000002 shallows. The water
    /// surface planes are the game's PASS contacts (the placements' glist flags 0x241 — cel+0x94
    /// bit 0x40 [M parsemap 0x1d1998 → Collide_Intersect 0x1ebaec-fc; D the entity-params words]
    /// — and the raw byte 0x0E carries no pass bits), so a round fired down into the shallows
    /// SPLASHES at the surface (the handler's Effect_Create burst) and stops at the submerged
    /// floor — the contacts the flight used to swallow silently [M Bullet_CollisionHandler
    /// 0x12ce80 disasm 0x12cff0: the pass skips the state-2 store]. The intersect-class bullet
    /// queries (the homing LOS, mask 0x8 [M Bullet_homing 0x12f358:92]) still drop the plane:
    /// their game masks carry bit 0x8 and the water cel IS pass-flagged.
    #[test]
    fn flight_into_the_02_shallows_splashes_the_surface_and_stops_at_the_floor() {
        use nf_formats::iso9660::IsoImage;
        let iso = std::env::var("NF_ISO").expect("NF_ISO");
        let img = IsoImage::open(&iso).expect("open iso");
        let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
        let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case("07000002.bin")).expect("archive");
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let level = Level::parse(&data).expect("parse 07000002");
        let instances = level.instances(true).0;
        let w = CollisionWorld::build(&level, &instances);
        // The PCSX2-measured shallows spot [L wade_real_live]: the water plane (southwater1,
        // glist 0x241, byte 0x0E) sits at y ≈ 3.765, the submerged floor (mat 7) 0.15 under it (y 3.615).
        let from = [-79.0, 6.0, 28.0];
        let to = [-79.0, 0.68, 28.0];
        let cell = w.find_cel(from);
        // The homing-class query (intersect mask 0x8) drops the pass-flagged water plane: the
        // first hit is the FLOOR (the old behavior the port already had).
        let homing_t = w.segment_bullet(from, to).expect("the floor stops a mask-0x8 ray");
        assert!(homing_t > 0.43, "the mask-0x8 ray reaches past the water plane: {homing_t}");
        // The flight trace keeps the plane as a PASS contact and stops at the floor.
        let (stop, pass) = w.segment_flight_contacts_scoped(cell, from, to, false);
        let stop_t = stop.expect("the submerged floor stops the round");
        assert!((stop_t - homing_t).abs() < 1e-4, "the flight stops at the same floor: {stop_t} vs {homing_t}");
        assert_eq!(pass.len(), 1, "exactly the water plane passes: {pass:?}");
        assert_eq!(pass[0].mat & 0x3f, 0xE, "the pass contact is the water surface");
        assert!(pass[0].t < stop_t, "the splash is nearer than the stop: {} < {}", pass[0].t, stop_t);
        let splash_y = from[1] + (to[1] - from[1]) * pass[0].t;
        assert!((splash_y - 3.765).abs() < 0.05, "the splash sits on the water plane, y {splash_y}");
        // Through Bullet::update: the World event carries the splash site before the stop.
        let mut b = crate::bullet::Bullet {
            pos: from, dir: [0.0, -1.0, 0.0], speed: 300.0, range: 300.0, damage: 1.0,
            owner: 0, state: 0, weapon: 0x02, flyby: false, bounces: 0, ..crate::bullet::Bullet::TAIL };
        let mut rng = crate::drone::Rng::new(3);
        let vol = crate::bullet::PlayerVolume { feet: [1e4, 0.0, 1e4], height: 1.0, radius: 0.1 };
        let mut saw_splash = false;
        for _ in 0..20 {
            match b.update(&w, &vol, [1e4, 0.0, 1e4], &mut rng) {
                Some(crate::bullet::BulletEvent::World { at, pass }) => {
                    assert!(!pass.is_empty(), "the round splashes through the water before the floor");
                    let (pp, _, pm, _) = pass[0];
                    assert_eq!(pm & 0x3f, 0xE, "the splash is the water surface");
                    assert!(pp[1] > 3.5 && pp[1] < 4.0, "the splash sits on the plane: {pp:?}");
                    assert!(at[1] < 3.7, "the stop is the submerged floor (y 3.615 at this spot): {at:?}");
                    saw_splash = true;
                    break;
                }
                Some(_) => {}
                None if b.state >= 2 => break,
                None => {}
            }
        }
        assert!(saw_splash, "the round never splashed (the old flight swallowed the water contact)");
    }

    /// level-11-stairwell-bullet-wall: the assertion-free bullet-path census. From each reported

    /// Bond spot toward the rope guards [D the reported spot], list EVERY triangle the port's collision
    /// sets hold on the ray (static / missile cage / dynamic), with the owner's identity (map,
    /// object, name, glist flags), the material byte and the pass flags — the candidate invisible
    /// wall the game's bullet passes. Run with --ignored --nocapture.
    #[test]
    #[ignore = "assertion-free census; run with --ignored --nocapture"]
    fn stairwell_bullet_census_07000011() {
        use nf_formats::iso9660::IsoImage;
        let iso = std::env::var("NF_ISO").expect("NF_ISO");
        let img = IsoImage::open(&iso).expect("open iso");
        let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
        let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case("07000011.bin")).expect("archive");
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let level = Level::parse(&data).expect("parse 07000011");
        let instances = level.instances(true).0;
        let w = CollisionWorld::build(&level, &instances);
        // The pushed static instances in push order (build_scoped's filter: collision present,
        // not the 0x20 shadow flag, not the 0x1000 cage) — the identity table for stat.owners.
        let mut stat_src: Vec<(usize, usize)> = Vec::new();
        for inst in &instances {
            let obj = &level.maps[inst.map].objects[inst.object];
            if obj.collision.is_none() { continue; }
            if obj.flags & 0x20 != 0 || obj.flags & 0x1000 != 0 { continue; }
            stat_src.push((inst.map, inst.object));
        }
        let spots: [[f32; 3]; 3] = [[15.91, 24.01, -2.45], [20.35, 24.01, -2.44], [15.33, 26.69, 1.33]];
        let guards: [[f32; 3]; 2] = [[18.895, 46.516, 1.434], [19.745, 46.580, 0.363]];
        for (si, s) in spots.iter().enumerate() {
            for (gi, g) in guards.iter().enumerate() {
                let d0 = [g[0] - s[0], g[1] - s[1], g[2] - s[2]];
                let len = (d0[0] * d0[0] + d0[1] * d0[1] + d0[2] * d0[2]).sqrt();
                let dir = [d0[0] / len, d0[1] / len, d0[2] / len];
                let far = 40.0f32;
                let to = [s[0] + dir[0] * (len + far), s[1] + dir[1] * (len + far), s[2] + dir[2] * (len + far)];
                eprintln!("\n[spot {} -> guard {}] from ({:.2},{:.2},{:.2}) guard ({:.2},{:.2},{:.2}) guard-dist {:.2} far-end ({:.2},{:.2},{:.2})",
                    si, gi, s[0], s[1], s[2], g[0], g[1], g[2], len, to[0], to[1], to[2]);
                let dd = sub(to, *s);
                let mut hits: Vec<(f32, &'static str, String, u8, bool, [f32; 3])> = Vec::new();
                let dynamic = w.dynamic.read().unwrap();
                let sets: [(&'static str, &Geo); 3] = [("stat", &w.stat), ("missile", &w.missile), ("dyn", &dynamic.geo)];
                for (set, geo) in sets {
                    for (ri, o) in geo.objects.iter().enumerate() {
                        let id = if set == "stat" {
                            let src = geo.owners.get(ri).copied().unwrap_or(u32::MAX) as usize;
                            match stat_src.get(src) {
                                Some((m, oi)) => {
                                    let ob = &level.maps[*m].objects[*oi];
                                    format!("map{}#{} '{}' glist {:#x}", m, oi, ob.name, ob.flags)
                                }
                                None => format!("run{ri}?"),
                            }
                        } else {
                            format!("run{ri}")
                        };
                        for k in o.tris.clone() {
                            let t3 = &geo.tris[k];
                            let e1 = sub(t3[1], t3[0]);
                            let e2 = sub(t3[2], t3[0]);
                            if dot(cross(e1, e2), dd) >= 0.0 { continue; } // back face
                            let pv = cross(dd, e2);
                            let det = dot(e1, pv);
                            if det.abs() < 1e-12 { continue; }
                            let inv = 1.0 / det;
                            let sv = sub(*s, t3[0]);
                            let u = dot(sv, pv) * inv;
                            if !(0.0..=1.0).contains(&u) { continue; }
                            let qv = cross(sv, e1);
                            let v = dot(dd, qv) * inv;
                            if v < 0.0 || u + v > 1.0 { continue; }
                            let tt = dot(e2, qv) * inv;
                            if (0.0..=1.0).contains(&tt) {
                                let pt = [s[0] + dd[0] * tt, s[1] + dd[1] * tt, s[2] + dd[2] * tt];
                                hits.push((tt, set, id.clone(), geo.mats[k], geo.bullet_pass(k), pt));
                            }
                        }
                    }
                }
                hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                for (tt, set, id, mat, pass, pt) in hits.iter().take(14) {
                    eprintln!("  t={:.4} {:>7} mat={:#04x} pass={} at ({:.2},{:.2},{:.2}) owner {}",
                        tt, set, mat, pass, pt[0], pt[1], pt[2], id);
                }
                eprintln!("  port segment={:?} segment_bullet={:?}",
                    w.segment(*s, to), w.segment_bullet(*s, to));
            }
        }
    }

    /// level-11-stairwell-bullet-wall-4: the assertion-free census for the second reported spot.
    /// Bond (22.40, 30.09, 1.42, yaw -1.505, pitch -0.035) frame 2944 fires into the well and the
    /// decals hang mid-air on two flat planes (one diagonal under the stair flight, one upright
    /// across the middle of the well). From that spot a fan of rays crosses the well; EVERY hit is
    /// listed with the owner's identity (map, object, name, glist flags — bit 0x10 = not drawn
    /// [M View_AddCels 0x1e6ba0]), the surface byte, its low-6-bit class, the port's pass flag and
    /// whether the owner has any DRAWN geometry [D the parsed gfx leaves]. Run --ignored --nocapture.
    #[test]
    #[ignore = "assertion-free census; run with --ignored --nocapture"]
    fn stairwell_walls4_census_07000011() {
        use nf_formats::iso9660::IsoImage;
        let iso = std::env::var("NF_ISO").expect("NF_ISO");
        let img = IsoImage::open(&iso).expect("open iso");
        let (entries, bin) = nf_formats::disc::files_bin_entries(&img).expect("FILES.BIN");
        let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case("07000011.bin")).expect("archive");
        let data = img.read_bytes(bin.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).expect("read");
        let level = Level::parse(&data).expect("parse 07000011");
        let instances = level.instances(true).0;
        let w = CollisionWorld::build(&level, &instances);
        let mut stat_src: Vec<(usize, usize)> = Vec::new();
        let mut stat_src_plc: Vec<u32> = Vec::new();
        for inst in &instances {
            let obj = &level.maps[inst.map].objects[inst.object];
            if obj.collision.is_none() { continue; }
            if obj.flags & 0x20 != 0 || obj.flags & 0x1000 != 0 { continue; }
            stat_src.push((inst.map, inst.object));
            stat_src_plc.push(inst.placement.flags);
        }
        // The reported spot and aim [D the reported spot]: yaw -1.505, pitch -0.035 → the port's look()
        // lanes [M crates/nf-game/src/player.rs Bond::look]: p = pitch·π/2, dir = [cp·sy, sp, cp·cy].
        let s = [22.40f32, 30.09, 1.42];
        let p = (-0.035f32) * (std::f32::consts::PI / 2.0);
        let (sp, cp) = (p.sin(), p.cos());
        let (sy, cy) = ((-1.505f32).sin(), (-1.505f32).cos());
        let base = [cp * sy, sp, cp * cy];
        eprintln!("[walls4] spot ({:.2},{:.2},{:.2}) base dir [{:.4},{:.4},{:.4}] stat tris {} objects {}", s[0], s[1], s[2], base[0], base[1], base[2], w.stat.tris.len(), w.stat.objects.len());
        // The decal planes: fire across the well. A fan over yaw ±0.45 and pitch ±0.22.
        let mut planes: std::collections::BTreeMap<(String, u8, bool), (usize, f32, f32, [f32;3], bool)> = Default::default();
        let dynamic = w.dynamic.read().unwrap();
        for yaw_off in [-0.45f32, -0.3, -0.15, -0.075, 0.0, 0.075, 0.15, 0.3, 0.45] {
            for pitch_off in [-0.22f32, -0.11, 0.0, 0.11, 0.22] {
                let a = yaw_off + (-1.505f32);
                let q = (pitch_off * (std::f32::consts::PI / 2.0)) + p;
                let (sq, cq) = (q.sin(), q.cos());
                let (sa, ca) = (a.sin(), a.cos());
                let dir = [cq * sa, sq, cq * ca];
                let far = 70.0f32;
                let to = [s[0] + dir[0] * far, s[1] + dir[1] * far, s[2] + dir[2] * far];
                let dd = sub(to, s);
                let sets: [(&str, &Geo); 3] = [("stat", &w.stat), ("missile", &w.missile), ("dyn", &dynamic.geo)];
                for (set, geo) in sets {
                    for (ri, o) in geo.objects.iter().enumerate() {
                        for k in o.tris.clone() {
                            let t3 = &geo.tris[k];
                            let e1 = sub(t3[1], t3[0]);
                            let e2 = sub(t3[2], t3[0]);
                            if dot(cross(e1, e2), dd) >= 0.0 { continue; }
                            let pv = cross(dd, e2);
                            let det = dot(e1, pv);
                            if det.abs() < 1e-12 { continue; }
                            let inv = 1.0 / det;
                            let sv = sub(s, t3[0]);
                            let u = dot(sv, pv) * inv;
                            if !(0.0..=1.0).contains(&u) { continue; }
                            let qv = cross(sv, e1);
                            let v = dot(dd, qv) * inv;
                            if v < 0.0 || u + v > 1.0 { continue; }
                            let tt = dot(e2, qv) * inv;
                            if !(0.0..=1.0).contains(&tt) { continue; }
                            let pt = [s[0] + dd[0] * tt, s[1] + dd[1] * tt, s[2] + dd[2] * tt];
                            let (id, drawn) = if set == "stat" {
                                let src = geo.owners.get(ri).copied().unwrap_or(u32::MAX) as usize;
                                match stat_src.get(src) {
                                    Some((m, oi)) => {
                                        let ob = &level.maps[*m].objects[*oi];
                                        let drawn = !ob.gfx.leaves.is_empty();
                                        (format!("map{}#{} '{}' glist {:#x}", m, oi, ob.name, ob.flags), drawn)
                                    }
                                    None => (format!("run{ri}?"), false),
                                }
                            } else { (format!("{set} run{ri}"), false) };
                            let mat = geo.mats[k];
                            let key = (id.clone(), mat, geo.bullet_pass(k));
                            let e = planes.entry(key).or_insert((0, tt, tt, pt, drawn));
                            e.0 += 1;
                            e.1 = e.1.min(tt);
                            e.2 = e.2.max(tt);
                        }
                    }
                }
            }
        }
        eprintln!("[walls4] distinct hit planes (owner, mat, port-pass) — rays 45, far 70: map {} entries", planes.len());
        for ((id, mat, pass), (n, t0, t1, pt, drawn)) in &planes {
            eprintln!("  {:>3} hits t {:.3}..{:.3} at ({:.2},{:.2},{:.2}) mat={:#04x} class={:#x} port_pass={} drawn={} | {}",
                n, t0, t1, pt[0], pt[1], pt[2], mat, mat & 0x3f, pass, drawn, id);
        }
        // The one-segment view: what the flight sees on the centre ray, plus 4 near-centre rays —
        // every hit in order with the owner's placement flags and the triangle's vertices (the
        // diagonal-vs-upright read).
        let mut rays: Vec<(&str, [f32; 3])> = vec![("centre", base)];
        for (nm, yo, po) in [("yaw-0.075", -0.075f32, 0.0), ("yaw+0.075", 0.075, 0.0), ("pitch-0.11", 0.0, -0.11), ("pitch+0.11", 0.0, 0.11)] {
            let a = yo + (-1.505f32);
            let q = (po * (std::f32::consts::PI / 2.0)) + p;
            let (sq, cq) = (q.sin(), q.cos());
            let (sa, ca) = (a.sin(), a.cos());
            rays.push((nm, [cq * sa, sq, cq * ca]));
        }
        for (nm, dir) in &rays {
            let far = 70.0f32;
            let to = [s[0] + dir[0] * far, s[1] + dir[1] * far, s[2] + dir[2] * far];
            let dd = sub(to, s);
            eprintln!("[walls4] ray {nm} dir [{:.4},{:.4},{:.4}]:", dir[0], dir[1], dir[2]);
            let mut hits: Vec<(f32, String, u8, bool, [[f32; 3]; 3])> = Vec::new();
            let sets: [(&str, &Geo); 3] = [("stat", &w.stat), ("missile", &w.missile), ("dyn", &dynamic.geo)];
            for (set, geo) in sets {
                for (ri, o) in geo.objects.iter().enumerate() {
                    for k in o.tris.clone() {
                        let t3 = &geo.tris[k];
                        let e1 = sub(t3[1], t3[0]);
                        let e2 = sub(t3[2], t3[0]);
                        if dot(cross(e1, e2), dd) >= 0.0 { continue; }
                        let pv = cross(dd, e2);
                        let det = dot(e1, pv);
                        if det.abs() < 1e-12 { continue; }
                        let inv = 1.0 / det;
                        let sv = sub(s, t3[0]);
                        let u = dot(sv, pv) * inv;
                        if !(0.0..=1.0).contains(&u) { continue; }
                        let qv = cross(sv, e1);
                        let v = dot(dd, qv) * inv;
                        if v < 0.0 || u + v > 1.0 { continue; }
                        let tt = dot(e2, qv) * inv;
                        if !(0.0..=1.0).contains(&tt) { continue; }
                        let (id, drawn) = if set == "stat" {
                            let src = geo.owners.get(ri).copied().unwrap_or(u32::MAX) as usize;
                            match stat_src.get(src) {
                                Some((m, oi)) => {
                                    let ob = &level.maps[*m].objects[*oi];
                                    let drawn = !ob.gfx.leaves.is_empty();
                                    (format!("map{}#{} '{}' glist {:#x} plcflags {:#x} drawn {}", m, oi, ob.name, ob.flags, stat_src_plc.get(src).copied().unwrap_or(0), drawn), drawn)
                                }
                                None => (format!("run{ri}?"), false),
                            }
                        } else { (format!("{set} run{ri}"), false) };
                        hits.push((tt, format!("{id} mat={:#04x} port_pass={}", geo.mats[k], geo.bullet_pass(k)), geo.mats[k], geo.bullet_pass(k), *t3));
                    }
                }
            }
            hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for (tt, id, _, _, tri) in hits.iter().take(10) {
                eprintln!("  t={:.4} {} at ({:.2},{:.2},{:.2}) tri [({:.1},{:.1},{:.1})({:.1},{:.1},{:.1})({:.1},{:.1},{:.1})]",
                    tt, id, s[0] + dd[0] * tt, s[1] + dd[1] * tt, s[2] + dd[2] * tt,
                    tri[0][0], tri[0][1], tri[0][2], tri[1][0], tri[1][1], tri[1][2], tri[2][0], tri[2][1], tri[2][2]);
            }
        }
        let to = [s[0] + base[0] * 70.0, s[1] + base[1] * 70.0, s[2] + base[2] * 70.0];
        eprintln!("[walls4] centre segment={:?} segment_bullet={:?}", w.segment(s, to), w.segment_bullet(s, to));
    }
}
