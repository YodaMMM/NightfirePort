//! The photograph targets and the breakable doors: placement 0xFD (`CamSubject_Create` 0x1bc5d8,
//! `CamSubject_Update` 0x1bc668) and 0xE1 (`Destroy_Create` 0x12c318, `Destroy_CollisionHandler`
//! 0x12bd48, `Destroy_Update` 0x12c4f8).
//!
//! The game's contact model: the collision pass registers every object overlapping the prop's glist
//! into its contact list (obj+0xD0); the per-tick update walks that list:
//! - `CamSubject_Update` 0x1bc668 writes `switch_channels[obj+0xF6] = 1` (obj+0xF6 = placement
//!   param 0 [M 0x1bc5d8:26]) for every contacting object of class 5 (a bullet, obj+0xFF == 5)
//!   whose weapon byte reads 0x54 — the camera gadget ([M 0x1bc668:14-24: the bullet's BU datum's
//!   weapon_data+2 == 0x54]). The 0700000c jetpack display (#414/#454) writes ch 0x1c and the
//!   0700000d laser display (#494/#495) ch 0x1e [D placements].
//! - `Destroy_CollisionHandler` 0x12bd48 subtracts each contacting bullet's damage from the tag's
//!   health (+0x04 = placement param 3 [M 0x12c318:36]); at health < 0 it writes
//!   `switch_channels[tag+0x12] = 1` (tag+0x12 = placement param 0 [M 0x12c318:35]) and smashes.
//!   The 0700000d "C5" doors (#93/#96 `bigdoor01/02`) carry ch 0x1f and health 1000/10000
//!   [D placements; p6 = 0 there]. `Destroy_Update` 0x12c4f8's p6 countdown is `Destroy::countdown`:
//!   only 07000014 carries non-zero p6 (17 leaves [D the all-level census]).
//!   The second arm IS ported (`Destroy::kill_channel`, `Props::channel_kills`): every tick a live
//!   destroyable whose +0x10 word (placement param 1 [M 0x12c318:36 — `piVar1+4 = tag+0x30`]) names
//!   an ON channel smashes (the word then clears [M 0x12c4f8:32]). It is inert on 0700000d (no
//!   writer for the tag+0x10 channel exists on that disc's placements [D]) but NOT on 07000008:
//!   the GuardRoom SmallExplosionBox #234 carries +0x10 = 137 [D the census p1 = 0x89] and the
//!   FUSEBOX_GuardRoomDoorLock #219 writes ch 137 [D the census] — cutting the fusebox smashes the
//!   box (996-level-08-decomp-audit; the old "out ch 137" reading of #234 in
//!   docs/levels/07000008.md had the direction reversed: +0x12/param 0 = 0 is its death write).
//!
//! The port checks the bullet's flight segment against each prop's bounds box (the glist bounds
//! the collision pass would register) in `Drones::update_player_bullets` — one check per tick per
//! bullet, the channel latching on the first overlap, as the game's contact list does.

use crate::triggers::Channels;
use crate::world::V3;
use nf_formats::level::Level;
use nf_formats::placement::{object_matrix_for_class, transform};

#[derive(Clone, Debug)]
pub struct CamSubject {
    pub placement: usize,
    pub lo: V3,
    pub hi: V3,
    /// `obj+0xF6` — the channel the photograph writes [M 0x1bc5d8:26].
    pub channel: u8,
    pub hit: bool,
}

/// `Destroy_Smash` 0x12bb60:42-55's named-glist hash [M 0x12bc2c-0x12bc48: `lw $v0, 0xd8($s7)` /
/// `jal hashtable_getitem` with `lui $a0, 0x200 / ori $a0, 0x1d9` → the compare
/// `obj+0xD8 == hashtable_getitem(0x020001d9)`; the map parser registers hashcode → celglist
/// pointer 0x1d1508:28-29]. On 07000002 it resolves to the "Computer2" map object [D map 51
/// object 12] — the glist SIBLING (+0x50) of the destroy placement's own target "Computer1"
/// [D pl[14] hash 0x020001d8; the sibling chain in `Destroy::smashed_hash`]. The smash swaps
/// obj+0xD8 to that sibling before the compare [M 0x12bbb8-0x12bbc4], so the arm fires exactly
/// on the leaf whose smashed-model hash is this one. The port carries the sibling hash on the
/// leaf (one field — no level-wide name table) and compares it here.
pub const SMASH_STAT_HASH: u32 = 0x0200_01d9;

/// One `Destroy_Smash` 0x12bb60 blast, `Explode_Create`'s three floats as the call loads them
/// [M 0x12bcdc-0x12bd0c]: first obj+0x8C × the type multiplier (`scale`, SCRIPTINFO+0x94 — the
/// script's size only), then tag+8 (`radius`), then the signed type byte × 10.0 (`damage`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smash {
    pub pos: V3,
    pub radius: f32,
    pub damage: f32,
    pub kind: u8,
    pub scale: f32,
}

impl Smash {
    /// The blast script by the type byte [M 0x12bc50-0x12bc98].
    pub fn script(&self) -> u32 { match self.kind { 1 => 0x0600_0027, 2 => 0x0600_004f, _ => 0x0600_0052 } }
}

#[derive(Clone, Debug)]
pub struct Destroy {
    pub placement: usize,
    /// The placement's translation — the object's obj+0x30, where `Destroy_Smash` 0x12bb60 sets
    /// off its blast. A leaf with no collision bounds (0700000d's bigdoor01) blasts here.
    pub pos: V3,
    /// The object's glist sphere radius (the level object's `radius`, the same value the doors'
    /// sphere fields carry) — the blast's size base. 0 when the object has none (the box
    /// half-diagonal stands in then).
    pub sphere: f32,
    /// obj+0x80, the world sphere centre: the glist's local sphere centre (+0x10) through the
    /// object matrix [M Control_BuildWorldSph 0x133070:19-29]. With `sphere` (obj+0x8C = glist
    /// +0x1C × |obj+0xE8|, the scale 1.0 at create [M 0x133070:31, docs/atlas/object.md +0xE8])
    /// it is the volume `Explode_Propagate` 0x17c518 reaches and measures the falloff from
    /// [M :78-81 `Vec_Dist3D(obj+0x80, pos) − obj+0x8C`], and the point `Destroy_Smash` sets
    /// its own blast off at [M 0x12bb60:76 `Explode_Create(…, obj+0x80, …)`].
    pub sph_c: V3,
    pub lo: V3,
    pub hi: V3,
    /// `tag+0x12` — the channel the death writes [M 0x12c318:35].
    pub channel: u8,
    /// `tag+0x04` — the bullet-damage pool [M 0x12c318:36, 0x12bd48:44-48].
    pub health: f32,
    pub dead: bool,
    /// `tag+0x16` — the smash type byte (placement param 2's low byte [M 0x12c3c8 disasm
    /// `lbu v1,52(s0)` → `sb v1,22(a0)`]): `Destroy_Smash` 0x12bc50-0x12bd20 routes the blast
    /// script on it — 1 → 0x6000027 (radius ×4), 2 → 0x600004f (×2), other non-zero → 0x6000052
    /// (×3); a type-0 tag plays NO script (`if (cVar4 != 0)` [M 0x12bc50]).
    pub kind: u8,
    /// `tag+0x08` — the smash blast's RADIUS float (placement param 5 ×0.01 [M 0x12c45c-0x12c470:
    /// `mul.s` by 0.01, `swc1` to tag+8, no truncate]). `Destroy_Smash` loads it as f13
    /// [M 0x12bd04 `lwc1 f13,8(s1)`], `Explode_Create`'s radius slot — the falloff divisor
    /// `EXPLODEINFO+0x2C`, the `Camera_Shake` amount and the `< 0.5` damage gate [M 0x17cbd0:60-65,
    /// the same slot the monitor's r and the grenade's weapon+0x08 fill].
    pub blast_radius: f32,
    /// `tag+0x10` — the external-kill channel (placement param 1 [M 0x12c318:36]): the second arm
    /// of `Destroy_Update` 0x12c4f8:30-35 smashes the tag when the channel is ON and clears the
    /// word. 0 = inert. #234 on 07000008 carries 137 (the fusebox's channel) [D the census].
    pub kill_channel: u16,
    /// `tag+0x14` — the bullet category mask [M 0x12c318:47-52 `*(param+0x3c) == 0 ? 0 : ~*(u16*)`]:
    /// `Collide_FilterBullets` 0x1ece30:26-33 drops every class-5 contact whose
    /// `weapon_data+0x10` word ANDs non-zero against it, and `Explode_Propagate` 0x17c518's case
    /// 0x21 smashes on a blast only when `& 0x20 == 0`. The 0700000d C5 doors carry p4 0x10 →
    /// 0xFFEF [D #93/#96]: handheld gunfire (0x08/0x0020 words) drops, the mounted guns 0x61/0x67/
    /// 0x70 (0x0010) pass [D weapon_data], and no blast reaches the smash.
    pub mask: u16,
    /// `obj+0x104`/`obj+0x105` — the hit-flash colour pair [M Destroy_CollisionHandler
    /// 0x12bd48:61-95]: a weapon-0x67 contact tick drops both by 5 (clamped at 0), every other
    /// handler tick recovers both by 1 (clamped at 255); the death return skips the step so the
    /// pair freezes. [L PCSX2 2026-10-27: 00ff0000 under the beam, ~3/frame recovery once it
    /// leaves — the port steps per handler call, one per tick.] The draw reads it for the hit tint.
    pub colour: [u8; 2],
    /// Tick scratch: a class-5 contact whose weapon is 0x67 reached this leaf this tick (the
    /// colour step's drop half [M 0x12bd48:32-34]). Cleared by `destroy_colour_tick`.
    pub hit67: bool,
    /// The hashcode of the glist the smash swaps into obj+0xD8 — the glist SIBLING (+0x50) of the
    /// placement's target object [M 0x1d1b68:63 computes `pCelList + idx·0x50 + 0x50` and :96
    /// passes it; the dispatcher's `move $t0, $t1` 0x1d04fc hands it to `Destroy_Create`'s 5th
    /// arg; 0x12c318:25-30 stores it into the tag's +0x00 when the target glist's +0x40 is 0 —
    /// 0 on every placement glist [L ee_snapshot.bin: 4/4 walked read 0]; the smash's
    /// `Control_SetGList(obj, BL[0])` 0x12bbb8-bc4 then swaps it in]. 0xffffffff (an unnamed
    /// object) or 0 when the target is the map's last object. On 07000002 the computer pair
    /// pl[14] (target "Computer1" 0x020001d8) carries **0x020001d9** ("Computer2") [D map 51
    /// objects 11/12] — the hash `Destroy_Smash` compares against (see `SMASH_STAT_HASH`).
    pub smashed_hash: u32,
    /// tag+0x0C, the post-smash countdown in ticks: −30 per p6 at create (FRAME_RATE reads 30 while the level builds, `door::CREATE_FRAME_RATE`) [L 
    /// −300/−90/−60/−30 on p6 10/3/2/1 at rest on 07000014; M 0x12c474-0x12c4c0], negative until
    /// the smash negates it [M 0x12bbd4-dc].
    /// While it runs positive `Destroy_Update` counts it down and only at zero writes the output
    /// channel [M 0x12c518-40]; the smash itself writes nothing [M 0x12bbe8]. 0 = the immediate
    /// write. 07000014's generator hall runs on this: each stage of 0x51 → … → 0x85 waits out its
    /// own p6.
    pub countdown: i32,
    /// tag+0x17, `Destroy_Smash`'s one-shot latch [M 0x12bb60:17-20]: the first smash sets it and
    /// every later call returns at once. A timed leaf latches WITHOUT dying: the class byte stays
    /// 0x21 until the countdown writes [M 0x12bb60:39-41, 0x12c4f8:26], so its handler and update
    /// keep running. The wreck swap rides this flag, the swap being the smash's own
    /// [M 0x12bb60:26-28].
    pub latched: bool,
}

impl Destroy {
    /// The blast target volume (obj+0x80, obj+0x8C — see `sph_c`). A leaf without a glist
    /// sphere (radius 0) keeps the port's bounds stand-in: the box centre and half-diagonal.
    pub fn world_sphere(&self) -> (V3, f32) {
        if self.sphere > 0.0 { return (self.sph_c, self.sphere); }
        let ext = [(self.hi[0] - self.lo[0]) / 2.0, (self.hi[1] - self.lo[1]) / 2.0, (self.hi[2] - self.lo[2]) / 2.0];
        ([(self.lo[0] + self.hi[0]) / 2.0, (self.lo[1] + self.hi[1]) / 2.0, (self.lo[2] + self.hi[2]) / 2.0],
         (ext[0] * ext[0] + ext[1] * ext[1] + ext[2] * ext[2]).sqrt())
    }

    /// `Explode_Create`'s damage for this leaf: the signed type byte × 10.0 [M 0x12bcd8-0x12bd0c:
    /// `sll/sra` 24, `cvt.s.w`, `mul.s` by 10.0], zeroed under radius 0.5 [M 0x17cbd0:60-61].
    pub fn blast_damage(&self) -> f32 {
        if self.blast_radius < 0.5 { 0.0 } else { self.kind as i8 as f32 * 10.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Props {
    pub subjects: Vec<CamSubject>,
    pub destroy: Vec<Destroy>,
    /// The mounted-gun implementations (`GunImp_Create` 0x131f20, placement 0x34).
    pub gunimps: Vec<crate::gunimp::GunImp>,
    /// `Destroy_Smash` 0x12bb60:42-55's stat arm scratch: a smash of a leaf whose smashed-model
    /// hash is the named one set this; the sim readers (drone.rs `smash_stat_check`) consume and
    /// clear it — the level gate and the tally call live there, where the sim's level id and the
    /// mission status live. Cleared-on-read, so a set without a reader is lost (no such path:
    /// every smash caller checks).
    pub stat_hit: bool,
    /// The destroyables a SCRIPT made (`Script_CreateEntity` 0x1d8968's obj_type-0xE1 arm), one
    /// per live entity object (see [`ScriptDestroy`]).
    pub script_destroy: Vec<ScriptDestroy>,
}

/// A destroyable a script made: `Script_CreateEntity` 0x1d8968's obj_type-0xE1 arm calls
/// `Destroy_Create(0x2d6200, 0x2d6200, 0x349948, glist, 0)` [M 0x1d8968:112-117] with the entity's
/// own parameters (`Script_EntityStart` 0x1d8d78 copies them to `0x349948+0x2C`), so the object is
/// the placement class (0x21) with the same tag layout: +0x12 = p0 (death channel), +0x10 = p1
/// (the external-kill channel), +0x16 = p2 (the blast type), +0x08 = p5 · 0.01 [M 0x12c318:34-52].
/// The script poses it (`Script_Interp` keys the stream object), so its world sphere rides the
/// entity matrix. `Destroy_Update` 0x12c4f8:30-35 smashes it once the kill channel is on, and
/// `Destroy_Smash` 0x12bb60 sets off the type script's blast at obj+0x80 [M :58-76].
///
/// 0700001b's solar panels, missile disarms and the station's final blasts all run through it:
/// sub-scripts 0x06000960 (DESTROY_BoxSmall, kill ch 0x49, type 3), 0x0600096e
/// (DESTROY_BoxMissile, kill 0x4a, type 4) and 0x06000971 (DESTROY_BoxSatellite, kill 0x4b, type 3)
/// each create the entity at t0 and raise its kill channel at t2 [D]. Not modelled: the bullet and
/// blast contacts (no shipped script destroy glist carries collision data, and every one has
/// p5 = 0xa, a 0.1 blast with no damage [D]), and the p0 death channel's countdown (p6 is stale
/// scratch for the six-parameter entities, `Script_EntityStart` writes only the entity's own
/// count [M 0x1d8d78:68-75]; every shipped script destroy has p0 = 0 [D]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptDestroy {
    /// The script object index (`nis::Objects::list`).
    pub obj: usize,
    pub hash: u32,
    pub params: Vec<u32>,
    /// tag+0x12, p0: the death channel.
    pub channel: u16,
    /// tag+0x10, p1: the external-kill channel; cleared when it fires [M 0x12c4f8:32].
    pub kill_channel: u16,
    /// tag+0x16, p2: the blast type byte.
    pub kind: u8,
    /// tag+0x08, p5 · 0.01.
    pub blast_radius: f32,
    /// tag+0x17, `Destroy_Smash`'s one-shot latch [M 0x12bb60:17-20].
    pub latched: bool,
}

impl ScriptDestroy {
    pub fn new(obj: usize, hash: u32, params: &[u32]) -> ScriptDestroy {
        let g = |k: usize| params.get(k).copied().unwrap_or(0);
        ScriptDestroy { obj, hash, params: params.to_vec(), channel: g(0) as u16, kill_channel: g(1) as u16,
            kind: g(2) as u8, blast_radius: g(5) as f32 * 0.01, latched: false }
    }
}

/// One placement's target object's bounds placed by the placement transform (the game's contact
/// is against the placed glist), in placement order. Objects whose gfx bounds are unset (anim-only
/// meshes: min/max stay at the parser's ±1e7 sentinel) fall back to their collision triangles.
/// The placement object's glist sphere radius (0 when it has no object).
pub(crate) fn object_radius(level: &Level, m: usize, p: &nf_formats::placement::Placement) -> f32 {
    let obj = if p.by_hash() { level.by_hash.get(&p.hashcode).map(|&(map, object)| &level.maps[map].objects[object]) }
        else { level.maps[m].objects.get(p.index as usize) };
    obj.map_or(0.0, |o| if o.radius.is_finite() && o.radius > 0.0 { o.radius } else { 0.0 })
}

/// The placement object's glist sphere centre through the object matrix — obj+0x80
/// [M Control_BuildWorldSph 0x133070:19-29]; the same matrix `bounds` places the box with.
pub(crate) fn object_centre(level: &Level, m: usize, p: &nf_formats::placement::Placement) -> V3 {
    let obj = if p.by_hash() { level.by_hash.get(&p.hashcode).map(|&(map, object)| &level.maps[map].objects[object]) }
        else { level.maps[m].objects.get(p.index as usize) };
    let Some(o) = obj else { return p.translation };
    let mx = object_matrix_for_class(p.flags & 0xff, p.creates_cel(), p.rotation, p.translation, p.quaternion());
    transform(&mx, o.centre)
}

pub fn bounds(level: &Level, m: usize, p: &nf_formats::placement::Placement) -> (V3, V3) {
    let obj = if p.by_hash() { level.by_hash.get(&p.hashcode).map(|&(map, object)| &level.maps[map].objects[object]) }
        else { level.maps[m].objects.get(p.index as usize) };
    let Some(o) = obj else { return ([0.0; 3], [0.0; 3]) };
    // Per-class builder: bounds() is reached from breakable placements (0x20, CCO(0) →
    // View_RotTransMatrix [M 0x12c230:12]); the class predicate keeps any other caller on the
    // game's own builder for its class [M placement::object_matrix_for_class].
    let mx = object_matrix_for_class(p.flags & 0xff, p.creates_cel(), p.rotation, p.translation, p.quaternion());
    let mut corners = Vec::new();
    let sane = [o.min, o.max].iter().all(|b| b.iter().all(|v| v.abs() < 1.0e6));
    if sane {
        for x in [o.min[0], o.max[0]] { for y in [o.min[1], o.max[1]] { for z in [o.min[2], o.max[2]] {
            corners.push([x, y, z]);
        } } }
    } else if let Some(c) = o.collision.as_ref() {
        for t in c.triangles() { for v in t { corners.push(v); } }
    }
    if corners.is_empty() { return ([0.0; 3], [0.0; 3]); }
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in corners {
        let v = transform(&mx, v);
        for k in 0..3 { lo[k] = lo[k].min(v[k]); hi[k] = hi[k].max(v[k]); }
    }
    (lo, hi)
}

impl Props {
    /// `GunImp_PlayerHasDied` 0x133008 (100 B, called from `Player_CheckForDeath` 0x190810:3-10
    /// right after the death marker): walk the objects for the class-0x47 ('G') gun implant whose
    /// linked player is the dead one and `GunImp_Deactivate` it [M 0x133008:4-17; the class byte
    /// at obj+0xff from `GunImp_Create` 0x131f20, the linked player at obj+0xe0 -> +4]. The port
    /// is single-player (the SP-only laser mount), so every active imp is Bond's: drop the mount —
    /// the same `active` flag the use-key dismount clears (drone.rs `gunimp_tick`).
    /// `GunImp_Deactivate`'s bond-side restore (cam mode, the saved substate, the velocity zeroes
    /// [M 0x132c18:33-47]) rides the death flow's own takeover of the view.
    pub fn gunimp_player_has_died(&mut self) {
        for g in self.gunimps.iter_mut() {
            g.active = false;
        }
    }

    /// `GunImp_PlayerHasDied` 0x133008's MP form: only the mount whose linked player is the dead
    /// slot deactivates [M 0x133008:13 — the `ext+4 == player` match]; another slot's mount
    /// keeps running. Returns whether one was dropped. The view-side restore is the caller's.
    pub fn gunimp_slot_has_died(&mut self, slot: usize) -> bool {
        let mut hit = false;
        for g in self.gunimps.iter_mut() {
            if g.active && g.owner as usize == slot {
                g.active = false;
                g.beam = None;
                hit = true;
            }
        }
        hit
    }

    /// `CamSubject_Create` / `Destroy_Create` over the main map's placements (placement order, like
    /// the game's `parsemap_create_dynamic_objects`).
    pub fn create(level: &Level) -> Props {
        let Some(m) = level.main_map() else { return Props::default() };
        let mut props = Props::default();
        for (i, p) in level.maps[m].placements.iter().enumerate() {
            let param = |k: u32| p.params.iter().find(|(j, _)| *j == k).map_or(0, |&(_, v)| v);
            let (lo, hi) = bounds(level, m, p);
            match p.flags & 0xff {
                // `CamSubject_Create` 0x1bc5d8: class 0x48, obj+0xF6 = placement +0x2C (param 0).
                0xfd => props.subjects.push(CamSubject { placement: i, lo, hi, channel: param(0) as u8, hit: false }),
                // `Destroy_Create` 0x12c318: tag+0x12 = param 0, tag+0x04 (health) = param 3
                // (as f32; the tag holds a float the handler subtracts into), tag+0x16 (kind) =
                // param 2's low byte, tag+0x08 (smash blast damage) = param 5, tag+0x14 (the
                // bullet mask) = ~param 4 with 0 staying 0 [M 0x12c318:47-52 disasm]. The colour
                // pair starts white (recovery clamps at 255 [M 0x12bd48:62-68]).
                0xe1 => {
                    // The smashed-model hash: the target object's glist SIBLING (+0x50 in the cel
                    // array = the next map object in parse order) — the create stores it into the
                    // tag's +0x00 (the target glist's +0x40 is 0 on every placement glist [L
                    // ee_snapshot.bin]) and the smash swaps it into obj+0xD8 [M 0x1d1b68:63,96 →
                    // 0x1d04fc → 0x12c318:25-30 → 0x12bbb8-bc4; `Destroy::smashed_hash`].
                    let smashed_hash = {
                        let target = if p.by_hash() { level.by_hash.get(&p.hashcode).copied() } else { Some((m, p.index as usize)) };
                        target.and_then(|(mm, oo)| level.maps[mm].objects.get(oo + 1)).map_or(0, |o| o.hashcode)
                    };
                    props.destroy.push(Destroy { placement: i, pos: p.translation, sphere: object_radius(level, m, p), sph_c: object_centre(level, m, p), lo, hi, channel: param(0) as u8, health: param(3) as f32, dead: false, kind: (param(2) & 0xff) as u8, blast_radius: param(5) as f32 * 0.01,
                        kill_channel: param(1) as u16,
                        mask: (param(4) == 0).then_some(0).unwrap_or(!(param(4) as u16)),
                        colour: [0xff, 0xff], hit67: false,
                        smashed_hash,
                        countdown: -(param(6) as i32 * 30),
                        latched: false,
                    });
                }
                // `GunImp_Create` 0x131f20 (placement 0x34, class 0x47): the SP arm mounts the
                // TurretGuns[0xb] hardware (the laser) [M 0x131f20:52-63]; the base transform is
                // `Quat_QuatToMat` on the placement's +0x24 quaternion with `Mat_SetTrans` writing
                // the position into the translation row [M 0x131f20:66-67] — that prebuilt matrix
                // then overwrites the created object's at `Control_CreateObjEx` 0x1343c8:18-23
                // (the class's matrix builder runs the same quat path, see
                // placement::object_matrix_for_class). The port's runtime keeps the yaw-only base
                // model (gunimp.rs): every 0x34 disc row is yaw-only with a consistent pure-yaw
                // quat (identity or a π yaw — max |quat − euler| 4.8e-7 over all 37 rows
                // [D placement_rot_census]), so `yaw_base = rotation[1]` equals the quat's yaw on
                // all disc data — pinned per row by the census test.
                0x34 => {
                    // The seat offset's source word: the glist's +0x28 float = the object record's
                    // min.z (the bounds block copies at the +8 shift; see gunimp.rs's seat doc)
                    // [M GunImp_Create 0x131f20:77-81; D #225 min.z = -1.4362069]. The by-hash
                    // map alone is not enough: the load's session mesh merge re-points shared
                    // hashes at foreign objects with sentinel-scale bounds, so the candidates are
                    // scanned for the sane-bounds art (the placement's own box [D]: |min.z| < 2).
                    // `ext+0x68 = glist+0x28 · 0.75` is an EE mul.s [M GunImp_Create 0x131f20:81] (G-046).
                    let seat = {
                        let by_ref = if p.by_hash() { level.by_hash.get(&p.hashcode).copied() } else { None };
                        let mut seat = 0.0f32;
                        if let Some(o) = if p.by_hash() { None } else { level.maps[m].objects.get(p.index as usize) } {
                            seat = nf_formats::ps2float::mul(o.min[2], 0.75);
                        } else {
                            for mp in &level.maps {
                                for o in &mp.objects {
                                    if o.hashcode == p.hashcode && o.min.iter().all(|v| v.abs() < 100.0) {
                                        seat = nf_formats::ps2float::mul(o.min[2], 0.75);
                                        break;
                                    }
                                }
                                if seat != 0.0 { break; }
                            }
                            if seat == 0.0 {
                                if let Some((mm, oo)) = by_ref {
                                    seat = nf_formats::ps2float::mul(level.maps[mm].objects[oo].min[2], 0.75);
                                }
                            }
                        }
                        seat
                    };
                    props.gunimps.push(crate::gunimp::GunImp {
                    beam: None,
                    fire_handle: 0, owner: 0,
                        placement: i, pos: p.translation, yaw_base: p.rotation[1],
                        pitch: 0.0, yaw: 0.0, pitch_s: 0.0, yaw_s: 0.0,
                        active: false, heat: 0.0, cooldown: 0.0, hot: false,
                        turret: crate::gunimp::SP_TURRET as u8,
                        seat,
                        // The use-key pick's candidate radius: the placement object's gfx sphere
                        // (the same resolution the seat's sane-bounds scan uses) [M 0x1eae80:219-228].
                        radius: { let mut r = 0.0f32;
                            if let Some(o) = if p.by_hash() { None } else { level.maps[m].objects.get(p.index as usize) } { r = o.radius; }
                            else { for mp in &level.maps { for o in &mp.objects {
                                if o.hashcode == p.hashcode && o.min.iter().all(|v| v.abs() < 100.0) { r = o.radius; break; } }
                                if r != 0.0 { break; } } }
                            r },
                    });
                }
                _ => {}
            }
        }
        props
    }

    fn seg_box(a: V3, b: V3, lo: V3, hi: V3) -> bool {
        // The segment's AABB against the prop's bounds grown by 0.1 — the game's contact registers
        // on the bullet's sphere touching the glist bounds, and the world surface often coincides
        // with the box's near face (the flight dies there first).
        let (g, mut mn, mut mx) = (0.1, [0.0; 3], [0.0; 3]);
        for k in 0..3 {
            mn[k] = a[k].min(b[k]);
            mx[k] = a[k].max(b[k]);
            if mx[k] < lo[k] - g || mn[k] > hi[k] + g { return false; }
        }
        true
    }

    /// The bullet's flight this tick against the props ([M CamSubject_Update 0x1bc668 — class-5
    /// contacts with weapon 0x54 write the channel; Destroy_CollisionHandler 0x12bd48 — every
    /// class-5 contact subtracts its damage, death writes the channel]). Returns the tick's
    /// destroyable smashes that carry a blast (`Destroy_Smash` 0x12bb60's `Explode_Create` for a
    /// non-zero type byte): `(smash position, radius, damage, kind)` — the caller queues the blast
    /// (the game's blast runs inside the smash, on the bullet's owner as the attacker).

    /// The 0x54 camera-subject arm of `bullet_hit`, split out so the SP bullet pass can run it
    /// beside the merged nearest-solid contact rule (the subjects are a shot DETECTOR, not a
    /// solid contact — the round is not consumed by them).
    pub fn camera_shot_hit(&mut self, a: V3, b: V3, weapon: u16, ch: &mut Channels, frame: u32) {
        for s in self.subjects.iter_mut().filter(|s| !s.hit) {
            if weapon == 0x54 && Self::seg_box(a, b, s.lo, s.hi) {
                s.hit = true;
                ch.set(s.channel as u32, 1, frame);
            }
        }
    }

    /// `Destroy_Smash` 0x12bb60's death half for leaf `i`: the one-shot latch, the dead mark
    /// (obj+0xff = 1 [M :33/:41]), the channel write `switch_channels[+0x12] = 1` [M :40 — the
    /// same write `Destroy_CollisionHandler` 0x12bd48:42 reaches through the bullet-contact path]
    /// and the type-script blast [M :58-76: kind 1 → 0x6000027 ×4, kind 2 → 0x600004f ×2, other
    /// non-zero → 0x6000052 ×3 — the multiplier scales the script, see `Smash`]. Returns the blast
    /// the caller queues.
    pub fn smash(&mut self, i: usize, ch: &mut Channels, frame: u32) -> Option<Smash> {
        let d = self.destroy.get_mut(i)?;
        if d.latched { return None; }
        d.latched = true;
        d.countdown = -d.countdown;
        // The channel-0 arm [M 0x12bb60:34-37]: a tag whose channel word is 0 only flips
        // obj+0xff (the class byte) — no switch_channels write. The write is the else arm's
        // (0x12bb60:40), for a non-zero channel with no countdown running [M 0x12bbe8]; a running
        // one leaves the write to `channel_kills`.
        let write = d.channel != 0 && d.countdown == 0;
        if write { ch.set(d.channel as u32, 1, frame); }
        // obj+0xff = 1 on the two arms that end the leaf [M 0x12bb60:33, :41]; a running countdown
        // keeps class 0x21 until `channel_kills` writes.
        if d.channel == 0 || write { d.dead = true; }
        // The 07000002-only stat arm's identity half [M 0x12bb60:42-55]: AFTER the channel write
        // the game compares the smashed glist (obj+0xD8, swapped to the sibling at 0x12bbb8-bc4)
        // with `hashtable_getitem(0x020001d9)` and calls `PlrStat_LogShotHitScenery(0)`
        // [M 0x12bc44-48]. The port carries the sibling hash on the leaf; the LEVEL gate and the
        // tally call are the sim readers' (drone.rs `smash_stat_check` — the level id and the
        // mission status live there).
        if write && d.smashed_hash == SMASH_STAT_HASH { self.stat_hit = true; }
        if d.kind == 0 { return None; }
        // The box centre stands in for the object's position; a leaf without bounds (the C5
        // pair's bigdoor01) has none, so it blasts at its placement — at the box's (0,0,0) its
        // fireball was set off at the world origin.
        // The blast sits at obj+0x80, the world sphere centre [M 0x12bb60:76 — `iVar6 + 0x80`]
        // (`world_sphere`); a leaf with no glist sphere keeps the box centre stand-in.
        let c = if d.sphere > 0.0 { d.sph_c } else if d.lo == d.hi { d.pos } else { [(d.lo[0] + d.hi[0]) / 2.0, (d.lo[1] + d.hi[1]) / 2.0, (d.lo[2] + d.hi[2]) / 2.0] };
        let ext = [(d.hi[0] - d.lo[0]) / 2.0, (d.hi[1] - d.lo[1]) / 2.0, (d.hi[2] - d.lo[2]) / 2.0];
        let sphere = if d.sphere > 0.0 { d.sphere } else { (ext[0] * ext[0] + ext[1] * ext[1] + ext[2] * ext[2]).sqrt() };
        // The game's only gate is the type byte itself [M 0x12bb60:LAB_0012bc50 — `if (cVar4 !=
        // 0)` around the whole Explode_Create]; a (near-)zero +0x8c just plays the script at
        // scale ~0 (Explode_Create 0x17cbd0:40 skips the Camera_Shake below 0.5). The old
        // `< 0.05 → None` guard was a draw workaround from the one-slot era — the draw now
        // holds BLAST_COPIES slot sets per script (concurrent_blasts_draw_live), so a same-tick
        // twin no longer hides the C5 fireball, and the game's twin-door smash (bigdoor01's
        // leaf carries the sentinel object bounds [D #93 obj 91 min/max ±1e7]) spawns too.
        let mult = match d.kind { 1 => 4.0f32, 2 => 2.0, _ => 3.0 };
        Some(Smash { pos: c, radius: d.blast_radius, damage: d.blast_damage(), kind: d.kind, scale: sphere * mult })
    }

    /// `weapon_word` is the round's `weapon_data+0x10` category word [M 0x1ece30:26] — the
    /// caller reads it off the same record the game's hitdata carries. Per leaf the game first
    /// filters (`Collide_FilterBullets(list, tag+0x14)`: a class-5 contact whose word ANDs
    /// non-zero is dropped — set to the 1e8 dead distance and removed from the list [M
    /// 0x1ece30:30, the 0x4cbebc20 store]), so a dropped contact deals NOTHING and never
    /// reaches the handler's walk or the colour arms.
    pub fn bullet_hit(&mut self, a: V3, b: V3, weapon: u16, weapon_word: u16, damage: f32, ch: &mut Channels, frame: u32) -> Vec<Smash> {
        let mut smashes = Vec::new();
        self.camera_shot_hit(a, b, weapon, ch, frame);
        for i in 0..self.destroy.len() {
            if self.destroy[i].dead { continue; }
            // The filter [M 0x1ece30:26-33]: the contact dies before the handler's walk.
            if weapon_word & self.destroy[i].mask != 0 { continue; }
            let (hit, health) = {
                let d = &self.destroy[i];
                (Self::seg_box(a, b, d.lo, d.hi), d.health - damage)
            };
            if hit {
                // The colour arm's weapon read [M 0x12bd48:32 — the contact's weapon id word ==
                // 0x67 sets the drop step]: this tick's flash decision, applied once per tick.
                if weapon == 0x67 { self.destroy[i].hit67 = true; }
                self.destroy[i].health = health;
                if health < 0.0 {
                    // `Destroy_CollisionHandler` 0x12bd48:31-49 drains HITDATA+8 per class-5
                    // contact and reaches the death through `Destroy_Smash` — the channel write
                    // and the blast are the smash's [M 0x12bb60:40,:58-76]. The handler RETURNS
                    // here, so the death tick skips the colour step (the freeze at death). A
                    // countdown is negated here AND in the smash [M 0x12bde4-e00, 0x12bbd4-dc], so
                    // the killing round leaves a timed leaf uncounted. The leaf stays class 0x21,
                    // so the next round's flip stands alone (the latch returns the smash early)
                    // and starts the count.
                    if self.destroy[i].channel != 0 { self.destroy[i].countdown = -self.destroy[i].countdown; }
                    if let Some(s) = self.smash(i, ch, frame) { smashes.push(s); }
                }
            }
        }
        smashes
    }

    /// The colour pair's once-per-tick step, the tail of every non-death
    /// `Destroy_CollisionHandler` call [M 0x12bd48:61-95]: a weapon-0x67 contact this tick
    /// (kind-5, past the filter) drops both bytes 5 (clamped 0), any other tick recovers both
    /// 1 (clamped 255 — the run's `if (iVar6 == 0)` recover arm covers the no-contact ticks
    /// too, and kind-5 contacts of other weapons damage WITHOUT stopping the recovery). Dead
    /// leaves freeze: the death return skips the step and the smashed object's handler never
    /// runs again (class byte 0x01 [M 0x12bb60] has no collision handler).
    pub fn destroy_colour_tick(&mut self) {
        for d in self.destroy.iter_mut().filter(|d| !d.dead) {
            for k in 0..2 {
                d.colour[k] = if d.hit67 { d.colour[k].saturating_sub(5) } else { d.colour[k].saturating_add(1) };
            }
            d.hit67 = false;
        }
    }

    /// `Destroy_Update` 0x12c4f8's second arm (30-35): every tick a live destroyable whose +0x10
    /// word names an ON channel smashes and the word clears. The smash is the game's full
    /// `Destroy_Smash` 0x12bb60 [M 0x12c4f8:35], so it WRITES the tag's death channel
    /// `switch_channels[+0x12] = 1` for a non-zero channel [M 0x12bb60:40] — the same write the
    /// bullet path's smash makes. On 07000014 the generator-hall cascade runs through exactly
    /// those writes: box #726 (kill ch 0x51, death 0x52 [D the census]) → GENERATORS_Intact #1113
    /// (kill 0x52, death 0x4e) → box #727 (kill 0x4e, death 0x53) → generator #1152 (0x5c) → box
    /// #728 (0xaf) → generator #1154 (0x5a) → box #730 (0xc9) → generator #1153 (0x5b) → box #729
    /// (kill 0x5b, death **0x85** — Door_Slide_11A/B's lock channel [D placements; M 0x1363c8
    /// reads +0x68]). The walk order is the control walk's newest-first object order [M
    /// 0x1336f8:54-68, the order drone.rs' dispatch sorts by], so one cascade link propagates
    /// per tick. Returns the same blast tuples as `bullet_hit`.
    /// The script destroyables' tick: `live` holds every live script entity of obj_type 0xE1 as
    /// (object index, glist hash, params, world sphere centre, world sphere radius). A leaf whose
    /// object is gone or re-pointed is dropped (`Script_KillStream` deletes the object); a new
    /// object gets a fresh leaf. Then `Destroy_Update` 0x12c4f8's kill arm, newest object first
    /// (the control walk's order [M 0x1336f8:54-68]): an ON kill channel clears the word and
    /// smashes [M :30-35]. The smash [M 0x12bb60]: the latch; p0 = 0 → the class byte only (:33);
    /// p0 ≠ 0 → `switch_channels[p0] = 1` (:40); a non-zero type sets off the type script at
    /// obj+0x80, scaled by obj+0x8C × (4 / 2 / 3) [M :58-76] — the same `Smash` the placed leaves
    /// return. The smashed glist is the entity glist's +0x40, which `Destroy_Create` takes with a
    /// 0 fallback here [M 0x1d8968:115 passes 0] — 0 on the glists read [L ee_snapshot.bin, the
    /// `smashed_hash` note], so the entity keeps drawing its glist until its stream ends.
    pub fn script_destroy_tick(&mut self, live: &[(usize, u32, Vec<u32>, V3, f32)], ch: &mut Channels, frame: u32) -> Vec<Smash> {
        self.script_destroy.retain(|l| live.iter().any(|(o, h, p, _, _)| *o == l.obj && *h == l.hash && *p == l.params));
        for (o, h, p, _, _) in live {
            if !self.script_destroy.iter().any(|l| l.obj == *o) {
                self.script_destroy.push(ScriptDestroy::new(*o, *h, p));
            }
        }
        let mut order: Vec<usize> = (0..self.script_destroy.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(self.script_destroy[i].obj));
        let mut smashes = Vec::new();
        for i in order {
            let l = &mut self.script_destroy[i];
            if l.latched || l.kill_channel == 0 || !ch.on(l.kill_channel as u32) { continue; }
            l.kill_channel = 0;
            l.latched = true;
            if l.channel != 0 { ch.set(l.channel as u32, 1, frame); }
            if l.kind == 0 { continue; }
            let Some(&(_, _, _, c, r)) = live.iter().find(|x| x.0 == l.obj) else { continue };
            let mult = match l.kind { 1 => 4.0f32, 2 => 2.0, _ => 3.0 };
            let damage = if l.blast_radius < 0.5 { 0.0 } else { l.kind as i8 as f32 * 10.0 };
            smashes.push(Smash { pos: c, radius: l.blast_radius, damage, kind: l.kind, scale: r * mult });
        }
        smashes
    }

    pub fn channel_kills(&mut self, ch: &mut Channels, frame: u32) -> Vec<Smash> {
        let mut smashes = Vec::new();
        for i in (0..self.destroy.len()).rev() {
            // The countdown arm runs first and ends the leaf's tick [M 0x12c518-48].
            let d = &mut self.destroy[i];
            if d.channel != 0 && d.countdown > 0 {
                d.countdown -= 1;
                if d.countdown == 0 {
                    ch.set(d.channel as u32, 1, frame);
                    d.dead = true; // obj+0xff = 1 [M 0x12c4f8:26]
                }
                continue;
            }
            if self.destroy[i].dead || self.destroy[i].kill_channel == 0 { continue; }
            if !ch.on(self.destroy[i].kill_channel as u32) { continue; }
            self.destroy[i].kill_channel = 0; // the game clears the word [M 0x12c4f8:32]
            if let Some(s) = self.smash(i, ch, frame) { smashes.push(s); }
        }
        smashes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_props() -> Props {
        Props {
            subjects: vec![CamSubject { placement: 0, lo: [4.0, 7.0, -111.0], hi: [6.0, 9.0, -109.0], channel: 0x1c, hit: false }],
            destroy: vec![Destroy { placement: 1, pos: [0.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [133.0, 4.0, -270.0], hi: [137.0, 7.0, -268.0], channel: 0x1f, health: 100.0, dead: false,
            kind: 1, blast_radius: 100.0, kill_channel: 0, mask: 0xffef, colour: [0xff, 0xff], hit67: false, smashed_hash: 0, countdown: 0, latched: false }],
            gunimps: Vec::new(),
            stat_hit: false,
            script_destroy: Vec::new(),
        }
    }

    #[test]
    fn gunimp_player_has_died_drops_the_mount() {
        // `GunImp_PlayerHasDied` 0x133008: the dead player's active mount deactivates.
        let mut p = box_props();
        p.gunimps.push(crate::gunimp::GunImp {
            placement: 0, pos: [0.0; 3], yaw_base: 0.0, pitch: 0.0, yaw: 0.0, pitch_s: 0.0, yaw_s: 0.0,
            active: true, heat: 0.0, cooldown: 0.0, hot: false, turret: 0xb, seat: 0.0, radius: 0.0,
            beam: None,
            fire_handle: 0, owner: 0,
        });
        p.gunimp_player_has_died();
        assert!(!p.gunimps[0].active);
        // Sister: an idle mount stays idle and an empty list does not panic.
        p.gunimp_player_has_died();
        assert!(!p.gunimps[0].active);
        let mut empty = box_props();
        empty.gunimp_player_has_died();
    }

    #[test]
    fn camera_bullet_writes_the_subject_channel() {
        let mut p = box_props();
        let mut ch = Channels::default();
        // The camera's (weapon 0x54) shot through the 0700000c jetpack display's box.
        p.bullet_hit([5.0, 8.0, -112.0], [5.0, 8.0, -108.0], 0x54, 0x0100, 1.0, &mut ch, 10);
        assert!(ch.on(0x1c), "the photograph writes ch 0x1c [M 0x1bc668:20-22]");
        // A sister: the same shot with a gun does nothing (the weapon byte gates the subject).
        let mut p = box_props();
        let mut ch = Channels::default();
        p.bullet_hit([5.0, 8.0, -112.0], [5.0, 8.0, -108.0], 0x1e, 0x0020, 1.0, &mut ch, 10);
        assert!(!ch.on(0x1c), "a non-camera bullet never photographs the subject");
    }

    #[test]
    fn bullets_whittle_the_door_until_it_writes_its_channel() {
        let mut p = box_props();
        p.destroy[0].mask = 0; // the generic p4-0 door: the filter passes everything [M 0x12c318:49-51]
        let mut ch = Channels::default();
        // 9 hits of 10 damage leave the 100-health door standing; the 10th lands exactly on 0.0,
        // which the game's `fVar9 < 0.0` does NOT count [M 0x12bd48:46].
        for f in 0..10 {
            p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x1e, 0x0020, 10.0, &mut ch, f);
            assert!(!ch.on(0x1f), "hit {f}: the door stands");
            assert!(!p.destroy[0].dead);
        }
        // The 11th crosses below zero → the death channel.
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x1e, 0x0020, 10.0, &mut ch, 10);
        assert!(ch.on(0x1f), "the death writes ch 0x1f [M 0x12bd48:51-57]");
        assert!(p.destroy[0].dead);
        // A sister: a shot that misses the box does nothing.
        let mut p = box_props();
        let mut ch = Channels::default();
        p.bullet_hit([20.0, 5.5, -270.5], [20.0, 5.5, -267.5], 0x1e, 0x0020, 10.0, &mut ch, 1);
        assert!(!ch.on(0x1f) && !p.destroy[0].dead, "a miss never damages the door");
    }

    /// `Collide_FilterBullets` 0x1ece30:26-33 with the C5 doors' tag+0x14 = 0xFFEF [D #93/#96
    /// p4 0x10; M 0x12c318:47-52]: handheld gunfire's category word (0x0008 [D weapon_data
    /// 0x08], 0x0020 [D 0x2e]) ANDs non-zero → the contact is dropped and the door takes
    /// nothing; the mounted guns 0x61/0x67/0x70 carry 0x0010 [D] → they pass.
    #[test]
    fn the_c5_mask_drops_handheld_rounds_and_passes_the_mounted_guns() {
        let mut ch = Channels::default();
        // A handheld gun's round straight through the door: no drain, no colour mark.
        let mut p = box_props();
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x08, 0x0008, 7.0, &mut ch, 1);
        assert_eq!(p.destroy[0].health, 100.0, "the 0x08 word meets 0xFFEF — the contact is dropped [M 0x1ece30:26-33]");
        p.destroy_colour_tick();
        assert_eq!(p.destroy[0].colour, [0xff, 0xff], "a dropped contact is no contact — the recovery arm runs [M 0x12bd48:61-68]");
        // The mounted gun's word passes: the same round drains.
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x67, 0x0010, 50.0, &mut ch, 2);
        assert_eq!(p.destroy[0].health, 50.0, "the 0x0010 word passes the 0xFFEF mask [D]");
        assert!(p.destroy[0].hit67, "a 0x67 contact sets the flash drop");
        // An unmasked door (p4 0 → tag+0x14 = 0 [M 0x12c318:49-51]) takes everything.
        let mut p = box_props();
        p.destroy[0].mask = 0;
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x08, 0x0008, 7.0, &mut ch, 3);
        assert_eq!(p.destroy[0].health, 93.0, "mask 0 filters nothing [M 0x1ece30 with param_2 = 0]");
    }

    /// The colour pair's per-tick step [M Destroy_CollisionHandler 0x12bd48:61-95]: a 0x67
    /// contact tick drops both bytes 5, other ticks recover 1 (clamped both ends), and the
    /// death freeze leaves the pair where the smash caught it. [L PCSX2 2026-10-27: 00ff0000
    /// under the beam, ~3/frame recovery measured on display frames.]
    #[test]
    fn the_colour_pair_drops_under_the_beam_and_recovers_after() {
        let mut ch = Channels::default();
        let mut p = box_props();
        // 51 contact ticks take the pair 0xff → 0 (255 = 51·5 − 0: saturating at 0).
        for f in 0..51 {
            p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x67, 0x0010, 0.5, &mut ch, f);
            p.destroy_colour_tick();
        }
        assert_eq!(p.destroy[0].colour, [0x00, 0x00], "51 drops of 5 saturate the pair at 0 [M 0x12bd48:71-95]");
        // The beam leaves: recovery +1 a tick.
        for _ in 0..59 { p.destroy_colour_tick(); }
        assert_eq!(p.destroy[0].colour, [0x3b, 0x3b], "59 recoveries of 1 [L 00ff3b3b]");
        for _ in 0..196 { p.destroy_colour_tick(); }
        assert_eq!(p.destroy[0].colour, [0xff, 0xff], "recovery clamps at 255 [M 0x12bd48:62-68]");
        // Death freezes the pair: the smash tick skips the step.
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x67, 0x0010, 200.0, &mut ch, 52);
        assert!(p.destroy[0].dead);
        p.destroy_colour_tick();
        assert_eq!(p.destroy[0].colour, [0xff, 0xff], "a dead leaf never steps again [M 0x12bd48:49 return]");
        // A non-0x67 contact damages WITHOUT stopping the recovery (iVar6 stays 0).
        let mut p = box_props();
        p.bullet_hit([135.0, 5.5, -270.5], [135.0, 5.5, -267.5], 0x33, 0x0010, 5.0, &mut ch, 1);
        p.destroy_colour_tick();
        assert_eq!(p.destroy[0].health, 95.0, "the 0x33 round (word 0x0010, [D]) drains");
        assert_eq!(p.destroy[0].colour, [0xff, 0xff], "no 0x67 contact — the recover arm [M 0x12bd48:61]");
    }

    /// `Destroy_Update` 0x12c4f8's second arm (30-35): a live destroyable whose +0x10 word
    /// (placement param 1 [M 0x12c318:36 `piVar1+4 = tag+0x30`]) names an ON channel smashes and
    /// the word clears. The smash is `Destroy_Smash` [M 0x12c4f8:35], which writes the death
    /// channel for a non-zero +0x12 [M 0x12bb60:40]. 07000008's GuardRoom SmallExplosionBox #234
    /// carries +0x10 = 137 [D the census p1 = 0x89] — the FUSEBOX_GuardRoomDoorLock's channel
    /// [D the census] — and a zero death channel (nothing to write); 07000014's cascade boxes
    /// carry non-zero deaths, so the write is pinned here too.
    #[test]
    fn the_external_kill_channel_smashes_the_tag_and_clears() {
        let mut p = box_props();
        p.destroy[0].kill_channel = 137;
        let mut ch = Channels::default();
        // The channel off: the tag stands (the arm reads the channel every tick).
        let s = p.channel_kills(&mut ch, 10);
        assert!(s.is_empty() && !p.destroy[0].dead, "the channel off — the tag stands [M 0x12c4f8:30-31's ON read]");
        // The channel on: the smash, with the type-1 blast (the same routing the bullet smash uses).
        ch.set(137, 1, 10);
        let s = p.channel_kills(&mut ch, 10);
        assert_eq!(s.len(), 1, "the channel kill smashes [M 0x12c4f8:32-35 → Destroy_Smash]");
        assert_eq!(s[0].script(), 0x0600_0027, "the type-1 script [M 0x12bc70-0x12bc98]");
        assert!(p.destroy[0].dead, "the tag is dead");
        assert!(ch.on(0x1f), "the death channel rides the remote smash [M 0x12c4f8:35 → 0x12bb60:40]");
        // The word cleared: a second pass never re-smashes [M 0x12c4f8:32's `+0x10 = 0`].
        let s = p.channel_kills(&mut ch, 11);
        assert!(s.is_empty(), "the word cleared — no re-smash [M 0x12c4f8:32]");
        // A zero word is inert (every disc box without the listener).
        let mut p = box_props();
        let s = p.channel_kills(&mut ch, 12);
        assert!(s.is_empty() && !p.destroy[0].dead, "kill_channel 0 is inert");
    }

    /// The remote kills run in the control walk's newest-first order [M 0x1336f8:54-68], so a
    /// chain of kill→death links propagates one link per tick even when the next tag's kill
    /// channel is written by an earlier-in-the-list tag this same tick.
    #[test]
    fn the_remote_kill_cascade_propagates_one_link_per_tick_newest_first() {
        let mut p = Props::default();
        // Two tags: placement 0 kills on ch 5 and dies writing ch 6; placement 1 (newer) kills on
        // ch 6 and dies writing ch 7. A single pass after ch 5 rises smashes only the OLDER tag.
        p.destroy.push(Destroy { placement: 0, pos: [0.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [0.0; 3], hi: [1.0; 3], channel: 6, health: 1.0, dead: false, kind: 0, blast_radius: 0.0, kill_channel: 5, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: 0, countdown: 0, latched: false });
        p.destroy.push(Destroy { placement: 1, pos: [0.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [2.0; 3], hi: [3.0; 3], channel: 7, health: 1.0, dead: false, kind: 0, blast_radius: 0.0, kill_channel: 6, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: 0, countdown: 0, latched: false });
        let mut ch = Channels::default();
        ch.set(5, 1, 1);
        let s = p.channel_kills(&mut ch, 1);
        assert!(s.is_empty(), "a kind-0 smash returns no blast [M 0x12bc50's kind gate]");
        assert!(p.destroy[0].dead && ch.on(6), "the older tag dies and writes its death ch [M 0x12bb60:40]");
        assert!(!p.destroy[1].dead, "the newer tag (checked first, newest-first) waits a tick [M 0x1336f8:54-68]");
        p.channel_kills(&mut ch, 2);
        assert!(p.destroy[1].dead && ch.on(7), "the cascade links one tick later");
    }

    /// `Destroy_Smash`'s three floats [M 0x12bcdc-0x12bd0c]: the sphere scales the script, tag+8 is
    /// the radius, the type byte × 10 the damage; `Explode_Create` zeroes the damage under radius
    /// 0.5 [M 0x17cbd0:60-61]. Type 0x32 with p5 1000 is 07000014's wrong-wire blast [D #713/#714].
    #[test]
    fn the_smash_hands_explode_create_radius_tag8_and_damage_type_times_ten() {
        let leaf = |kind, blast_radius| Destroy { placement: 0, pos: [0.0; 3], sphere: 2.0, sph_c: [0.0; 3], lo: [0.0; 3], hi: [1.0; 3], channel: 0, health: 1.0, dead: false,
            kind, blast_radius, kill_channel: 0, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: 0, countdown: 0, latched: false };
        let mut p = Props::default();
        p.destroy.push(leaf(0x32, 10.0));
        p.destroy.push(leaf(1, 0.4));
        let mut ch = Channels::default();
        let s = p.smash(0, &mut ch, 1).expect("a blast");
        assert_eq!((s.radius, s.damage, s.scale, s.script()), (10.0, 500.0, 6.0, 0x0600_0052));
        let s = p.smash(1, &mut ch, 1).expect("a blast");
        assert_eq!((s.radius, s.damage, s.scale, s.script()), (0.4, 0.0, 8.0, 0x0600_0027), "under 0.5 the blast only shows");
    }

    /// `Destroy_Update` 0x12c4f8's countdown arm: a timed leaf's smash writes nothing, the channel
    /// rises on the tick the countdown reaches zero [M 0x12c518-40], and the next leaf in a chain
    /// smashes off that write. A shot-out timed leaf never counts: the handler and the smash both
    /// negate [M 0x12bde4-e00, 0x12bbd4-dc].
    #[test]
    fn a_timed_leaf_writes_its_channel_when_the_countdown_ends() {
        let leaf = |placement, kill_channel, channel, countdown| Destroy { placement, pos: [0.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [0.0; 3], hi: [1.0; 3],
            channel, health: 1.0, dead: false, kind: 0, blast_radius: 0.0, kill_channel, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: 0, countdown, latched: false };
        let mut p = Props::default();
        p.destroy.push(leaf(0, 0x52, 0x4e, -120));
        p.destroy.push(leaf(1, 0x51, 0x52, -60));
        let mut ch = Channels::default();
        ch.set(0x51, 1, 0);
        p.channel_kills(&mut ch, 0);
        assert!(p.destroy[1].latched && !p.destroy[1].dead && !ch.on(0x52), "the smash lands now, the write and the reclass wait");
        for f in 1..60 { p.channel_kills(&mut ch, f); }
        assert!(!ch.on(0x52), "59 ticks on the channel is still down");
        p.channel_kills(&mut ch, 60);
        assert!(ch.on(0x52) && p.destroy[1].dead, "the 60th tick writes it and reclasses the leaf");
        for f in 61..180 { p.channel_kills(&mut ch, f); assert!(!ch.on(0x4e), "tick {f}"); }
        p.channel_kills(&mut ch, 180);
        assert!(ch.on(0x4e), "the second stage waits out its own 120 ticks after its smash");

        let mut q = Props::default();
        q.destroy.push(leaf(0, 0, 0x52, -60));
        let mut ch = Channels::default();
        q.bullet_hit([0.5, -1.0, 0.5], [0.5, 2.0, 0.5], 1, 0, 50.0, &mut ch, 1);
        assert!(q.destroy[0].latched && !q.destroy[0].dead);
        for f in 2..200 { q.channel_kills(&mut ch, f); }
        assert!(!ch.on(0x52), "the double negate leaves the shot-out leaf uncounted");
        // Still class 0x21: the next round flips alone and the count runs [M 0x12bd48:41-49].
        q.bullet_hit([0.5, -1.0, 0.5], [0.5, 2.0, 0.5], 1, 0, 50.0, &mut ch, 200);
        assert_eq!(q.destroy[0].countdown, 60, "the second round starts the count");
        for f in 201..260 { q.channel_kills(&mut ch, f); }
        assert!(!ch.on(0x52), "59 ticks on it still counts");
        q.channel_kills(&mut ch, 260);
        assert!(ch.on(0x52) && q.destroy[0].dead, "the 60th writes the channel");
    }

    /// `Destroy_Smash` 0x12bb60:42-55's identity half: the scratch rises only on the leaf whose
    /// smashed-model hash is the named one, and never on a sibling-hash miss [M 0x12bc3c-48's
    /// compare; the port carries the sibling hash on the leaf]. The level gate and the log are
    /// the sim readers' (drone.rs `smash_stat_check`).
    #[test]
    fn the_stat_scratch_rises_only_on_the_named_smashed_hash() {
        let mut p = Props::default();
        // The named leaf (Mayhew's computer's smashed model) and an unnamed sibling (the cable
        // light's 0xffffffff [D pl[394] → "cable light1b"]).
        p.destroy.push(Destroy { placement: 0, pos: [0.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [0.0; 3], hi: [1.0; 3], channel: 0x48, health: 0.0, dead: false, kind: 1, blast_radius: 1.0, kill_channel: 0, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: SMASH_STAT_HASH, countdown: 0, latched: false });
        p.destroy.push(Destroy { placement: 1, pos: [2.0; 3], sphere: 0.0, sph_c: [0.0; 3], lo: [2.0; 3], hi: [3.0; 3], channel: 0, health: 0.0, dead: false, kind: 1, blast_radius: 1.0, kill_channel: 0, mask: 0, colour: [0xff, 0xff], hit67: false, smashed_hash: 0xffff_ffff, countdown: 0, latched: false });
        let mut ch = Channels::default();
        p.smash(1, &mut ch, 1);
        assert!(p.destroy[1].dead && !p.stat_hit, "the unnamed sibling's smash sets nothing [M 0x12bc3c-40's miss]");
        p.smash(0, &mut ch, 2);
        assert!(p.destroy[0].dead && p.stat_hit, "the named leaf's smash sets the scratch [M 0x12bc44-48's match]");
    }

    #[test]
    fn a_script_destroy_smashes_on_its_kill_channel() {
        // 0x06000960's DESTROY_BoxSmall entity [D 0700001b]: params [0, 0x49, 3, 0, 0, 0xa] —
        // death ch 0, kill ch 0x49, type 3, p5 0xa. `Destroy_Update` 0x12c4f8:30-35 smashes it
        // once ch 0x49 is on; `Destroy_Smash` 0x12bb60:58-76 sets off 0x6000052 at obj+0x80 at
        // scale obj+0x8C × 3, damage 0 (radius 0.1 < 0.5 [M 0x17cbd0:60-61]).
        let mut p = Props::default();
        let mut ch = Channels::default();
        let live = vec![(7usize, 0x0200_098au32, vec![0, 0x49, 3, 0, 0, 0xa], [1.0, 2.0, 3.0], 0.25f32)];
        assert!(p.script_destroy_tick(&live, &mut ch, 1).is_empty(), "no smash while the kill channel is off");
        assert_eq!(p.script_destroy.len(), 1, "the live entity has a leaf");
        ch.set(0x49, 1, 2);
        let s = p.script_destroy_tick(&live, &mut ch, 3);
        assert_eq!(s.len(), 1, "the kill channel smashes it [M 0x12c4f8:30-35]");
        assert_eq!(s[0].pos, [1.0, 2.0, 3.0]);
        assert_eq!(s[0].scale, 0.75);
        assert_eq!(s[0].damage, 0.0);
        assert_eq!(s[0].script(), 0x0600_0052);
        assert!(p.script_destroy_tick(&live, &mut ch, 4).is_empty(), "one smash: the word clears [M 0x12c4f8:32]");
        // A type-0 leaf (the missile scripts' RotatingLightCone, [0, k, 0, 10000, 0x20, 0xa, 0])
        // smashes without a blast [M 0x12bb60:LAB_0012bc50].
        let live0 = vec![(9usize, 0x0200_0affu32, vec![0, 1, 0, 0x2710, 0x20, 0xa, 0], [0.0; 3], 1.6f32)];
        ch.set(1, 1, 5);
        assert!(p.script_destroy_tick(&live0, &mut ch, 6).is_empty());
        assert_eq!(p.script_destroy.len(), 1, "the gone entity's leaf is dropped");
        assert!(p.script_destroy[0].latched);
    }
}
