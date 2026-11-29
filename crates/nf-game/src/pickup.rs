//! Pickups: guns dropped by drones (`DroneWeap_DropWeapon` 0x17a2a0, `DroneFunc_DropGrenade`), their fall and lifetime
//! (`Pickup_Update` 0x18e148), Bond taking them (`Pickup_Handler` 0x18e650) into his inventory (`Player_EquipWeapon`
//! 0x1a8a58, `Player_EquipAmmo` 0x1a8d18). Spec: docs/systems/pickups.md.

use crate::world::{CollisionWorld, V3};
use nf_formats::anim::Mat4;
use nf_formats::weapon::WeaponData;

/// The sound `Pickup_CreateSimple` gives a pickup (`Sound_Play3D` when taken).
pub const SOUND: u32 = 0xf5;
/// `FRAME_RATE_INT · 120` (single player) with FRAME_RATE_INT = 60 [L]: a dropped gun lasts two minutes.
pub const DROP_LIFETIME: u16 = 60 * 120;
/// `FRAME_RATE_INT · 30` with `MPSettings+0x184` set (an MP match): `Pickup_CreateSimple`'s
/// lifetime argument is `FRAME_RATE_INT · (MPSettings+0x184 != 0 ? 30 : 120)` [M disasm
/// 0x18f440 `lw a0,0x4924(v0)` (0x2a4924 = MPSettings+0x184, the master copy `MP_Start` writes),
/// 0x18f464 `addiu v1,zero,0x1e` / 0x18f470 `addiu v1,zero,0x78`, 0x18f474 the multiply by
/// FRAME_RATE_INT, 0x18f47c `sw v0,0x18(sp)` → `Pickup_Create` param 12 → `+0x2E`]. A gun a
/// dead player drops in a match lasts 30 s.
pub const MP_DROP_LIFETIME: u16 = 60 * 30;
/// `Pickup_CreateFromSet` 0x18f1b0's respawn argument: 3 (×10 s) [M disasm 0x18f21c `addiu s6,zero,3`
/// → 0x18f25c `sw s6,16(sp)`, `Pickup_Create`'s param 11 → +0x2C].
pub const SET_RESPAWN: u16 = 3;
/// `REC_FRAME_RATE²`: `WldGravity` times this is the fall per tick² [M 0x18e148:47-55].
const REC_SQ: f32 = (1.0 / 60.0) * (1.0 / 60.0);

/// `BestWeapon` (0x2bede0, 36 bytes in the symtab): the auto-switch ranking, best first. An entry is
/// a weapon id; the ranking compares `weapon_data[entry].base` [M Player_IsBetterWeapon 0x1a6eb0.
/// Live values [L ee_start_05.bin 0x2bede0]. A pickup whose base is not in the table (the rockets
/// 0x2C/0x2E, the AR's 0x1B, the gadgets) never auto-switches — the game keeps the held gun.
/// The Phoenix Ronin's records (`crate::gt::RONIN_DEPLOY` / `RONIN_CONTROL`): 0x52 the case, 0x53 the remote.
const RONIN_CASE: u16 = 0x52;
const RONIN_REMOTE: u8 = 0x53;

pub const BEST_WEAPON: [u16; 18] = [0x42, 0x32, 0x1a, 0x18, 0x1c, 0x16, 0x15, 0x08, 0x10, 0x0e, 0x0d, 0x0c, 0x12, 0x06, 0x04, 0x02, 0x0a, 0x01];

/// `PickupMatrix` (0x2b9100, 110 bytes) row 0 — the MP weapon-set table `Pickup_CreateFromSet`
/// (0x18f1b0) reads for kinds 7–11: `PickupMatrix + (kind-7)·2 + set·10` in BYTES — 11 rows of
/// 5 s16, row = the u16 at `MPSettings+0x1B4` (0 in SP) [M 0x18f1b0:56; the 110-byte symbol and
/// `Pickup_MakeRandomWeaponSet` 0x18f098's row-10 fill at +100 agree]. Row 0: set 7 → 6, 8 → 0x1c,
/// 9 → 0x1e, 10 → 0x18, 11 → 0x2c [D the ELF bytes]. (mp-lobby-settings: this read the table as
/// rows of 10 s16 and took every other entry — [6, 0x1e, 0x2c, 6, 0x10] — so kinds 8..11 made the
/// wrong guns.) The full table is `crate::mp::equip::PICKUP_MATRIX`.
pub const PICKUP_MATRIX_ROW0: [u16; 5] = crate::mp::equip::PICKUP_MATRIX[0];

/// A model's glist bounds (`celglist+0x20`: centre, radius).
#[derive(Clone, Copy, Debug)]
pub struct Model { pub centre: V3, pub radius: f32 }

/// The glist bounds of every model of the level, by hashcode (first wins).
pub fn models(level: &nf_formats::level::Level) -> std::collections::HashMap<u32, Model> {
    let mut out = std::collections::HashMap::new();
    for m in &level.maps {
        for o in &m.objects { out.entry(o.hashcode).or_insert(Model { centre: o.centre, radius: o.radius }); }
    }
    out
}

/// PICKUPINFO `+0x22`.
pub mod kind {
    pub const WEAPON: u16 = 0;
    pub const AMMO: u16 = 1;
    pub const KEY: u16 = 2;
    pub const ARMOUR: u16 = 3;
    /// `Pickup_Handler` 0x18e650's case 4: consumed, no take effect; binds `PICKUPINFO+0x34`'s label text
    /// when non-zero [M]. Examples: 0700000b's `OBJECT_Parachute` (#280, the channel at +0x28) and 07000008's
    /// `oBriefcase_closed` (#290, the guidance chip, ch 0x4A; label 0, so no message) [D]. Two names from two
    /// merged tasks (map-tower: TEXT, fix-objects2: LABEL); the same kind.
    pub const TEXT: u16 = 4;
    pub const LABEL: u16 = TEXT;
    pub const BOND_BONUS: u16 = 6;
    /// `Pickup_Handler` case 5 [M 0x18e650:229-233]: clears the taker's `BLData+0x888` and shows
    /// message 0x2000013; consumed like every other kind. No existing constant (the old
    /// two-name TEXT/LABEL pair is the same kind 4).
    pub const MESSAGE: u16 = 5;
}

/// One pickup object (`control_create_object(0x40)` + PICKUPINFO at `obj+0xE0`).
#[derive(Clone, Debug)]
pub struct Pickup {
    pub kind: u16,
    pub weapon: u16,
    pub rounds: i16,
    /// The model (`weapon_data+0x80`) and its bounds.
    pub model: u32,
    pub bounds: Model,
    /// `obj+0x90`: rows 0–2 the axes, row 3 the translation.
    pub m: Mat4,
    /// `obj+0x40`: where the fall ray starts.
    pub start: V3,
    pub vel: V3,
    /// `+0x20`: 0 falling, 1 resting.
    pub state: u8,
    /// `+0x2E`: ticks left (0 = forever).
    pub lifetime: u16,
    /// `+0x28`: the switch channel set to 1 when taken (`Pickup_Handler` 0x18e650:330-333). 0 = none.
    pub switch_channel: u16,
    /// `+0x2A`: the sound when taken.
    pub sound: Option<u32>,
    /// `obj+0xF0 & 0x10` (U-036).
    pub hidden: bool,
    /// Deleted (`obj+0xFE |= 1`).
    pub gone: bool,
    /// The drone that dropped it (index into `Drones::list`), for drawing.
    pub from: Option<usize>,
    /// The object the renderer draws (`obj+0xD8` = the celglist handed to `Pickup_Create`, [M]
    /// 0x1d04f0:459-462 passes the placement's object; `Pickup_CreateSimple` 0x18f348:45 the
    /// `weapon_data[id]+0x80` glist): (map, object) into the level archive for placed pickups,
    /// `None` for drops (the renderer falls back to the `model` hashcode). The game draws the glist
    /// pointer, not a hashcode re-lookup — an object with hashcode 0xFFFFFFFF (07000005's
    /// `oOBJECT_AmmoPickUp_9mm` [D]) has no by-hash entry and would never be drawn.
    pub obj: Option<(usize, usize)>,
    /// `+0x2C`: 0 = delete when taken; 0xFFFF = stays takeable forever; else hidden for
    /// `FRAME_RATE_INT · respawn · 10` ticks [M 0x18e650:338-348, 0x18e148:183-189].
    pub respawn: u16,
    /// The state-2 wait counter (the game reads the take stamp `obj+0xEC` against the clock; the
    /// port counts the ticks down directly).
    pub respawn_ticks: u32,
    /// `+0x38` spin: 1 = rotate about +Y by REC_FRAME_RATE rad per tick (`RotMatrix((0,1/60,0))`
    /// into `obj+0x90` every tick) [M 0x18dda0:138-144, 0x18e148:193-201]. Set for kind 6 or MP.
    pub spin: bool,
    /// `+0x34`: the kind-4 label the placement's param 6 carries (`Pickup_Create`'s param_13);
    /// `Pickup_Handler` case 4 binds and shows it when non-zero [M 0x18e650 case 4]. 0 = no message.
    /// Set by the level loaders (the placements' param 6); drops and script fallbacks carry 0.
    pub label: u32,
}

/// What Bond took.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taken {
    Weapon { weapon: u16 },
    Ammo { weapon: u16, rounds: i16 },
    /// Kind 2 (`Player_EquipKey` 0x1a97a0: `BLData+0x70C+id = 1`; message 0x2000010) [M].
    Key { id: u16 },
    /// Kind 3: `BLData+0x8B0 = 50.0`, `+0x8BC = 1.0`; message 0x200000F, sound 0x141 [M 0x18e650:220-225].
    Armour,
    /// Kind 6 (Bond bonus): `PlrStat_LogBondBonus()` only in the take-effect switch [M 0x18e650:234-236];
    /// the shared tail still runs — message 0x200004A, and `+0x2A` is overwritten with sound 0x14C at take
    /// time (`Pickup_Handler` :319-321 writes the per-kind sounds 0xF5/0x141/0x14C before `Sound_Play3D`).
    /// fix-objects: the port consumed the bonus silently — no sound, no log (the 0x200004A HUD message
    /// has no port path yet).
    Bonus,
    /// Kind 4, the label/item pickup: consumed, no per-kind sound override, and when the pickup's
    /// `+0x34` label is non-zero the bound label text is the message [M 0x18e650 case 4 —
    /// `if (+0x34 != 0) lVar20 = Txt_BindLabel(+0x34)`; the shared `if (lVar20 != 0) Text_AddMsg`].
    /// 0700000b's id-0x47 item carries label 0x2000036 [D the level's placement params]; 07000008's
    /// briefcase carries 0 (no message).
    Label { label: u32 },
    /// Kind 5 [M 0x18e650 case 5:229-233]: clears the taker's `BLData+0x888` (a class-3 taker;
    /// the port's Inventory has no +0x888 — nothing to clear) and falls through to the shared
    /// tail: message 0x2000013, the take sound, the channel, CONSUMED. The port refused it before
    /// (the pickup stayed on the floor forever).
    Message,
}

fn trans(m: &Mat4) -> V3 { [m[3][0], m[3][1], m[3][2]] }

impl Pickup {
    /// `Pickup_CreateSimple(M, id, rounds, kind)` with the single-player stack arguments (sound 0xF5, dropped to the
    /// floor, no respawn, lifetime 7200). `None` as the game refuses: no rounds, ids it never creates, no model.
    pub fn create_simple(m: &Mat4, id: u16, rounds: i16, kind: u16, w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Option<Pickup> {
        if rounds == 0 { return None; }
        let id = match id { 0x6a | 0x6e => 0x33, 1 | 0x45 | 0x47 | 0x50 | 0x51 | 0x53 => return None, i => i };
        if (id as u32).wrapping_sub(1) > 0x70 { return None; }
        let model = w.model(id as usize);
        let bounds = *models.get(&model)?;
        Some(Pickup::create(m, w.id(id as usize), rounds, kind, model, bounds))
        // (drops carry no switch channel: `Pickup_CreateSimple` passes 0 [M 0x18f348])
    }

    /// [`Pickup::create_simple`] inside an MP match: `Pickup_CreateSimple`'s lifetime is
    /// `FRAME_RATE_INT · 30` ([`MP_DROP_LIFETIME`]) and `Pickup_Create` sets the `+0x38` spin for
    /// every pickup while `MPSettings+0x180` is set [M 0x18dda0:138-144: `if (kind == 6 ||
    /// MPSettings._384_4_ != 0) +0x38 = 1`]. The rest (sound 0xF5, no respawn, the fall) is the
    /// SP create's.
    pub fn create_simple_mp(m: &Mat4, id: u16, rounds: i16, kind: u16, w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Option<Pickup> {
        let mut p = Self::create_simple(m, id, rounds, kind, w, models)?;
        p.lifetime = MP_DROP_LIFETIME;
        p.spin = true;
        Some(p)
    }

    /// `Player_CheckForDeath` 0x190810's MP arm [M :42-56]: a human who dies in a match drops the
    /// gun in hand. `held` = the held record (`anim+0x62`); `m` = the first-person view model's
    /// matrix (`BLData+0x7E8` → `+0x90`, the gun `Player_PositionGun` 0x1a3b40 poses). The game's
    /// gates and arguments, in order:
    /// - `weapon_data[held]+0x80 != 0` (the held record has a world model; the fists and the
    ///   gadgets with no model drop nothing) and `BLData+0x7E8 != 0` (always set for a player);
    /// - `Pickup_CreateSimple(gun+0x90, weapon_data[held]+2 (the base), BLData+0x1B8 + base·0xC
    ///   (the rounds in the BASE record's clip slot), kind 0)` — so the drop carries the clip
    ///   only, not the carried reserve, and an empty clip drops nothing (`Pickup_CreateSimple`
    ///   returns at rounds 0 [M 0x18f348:10-12]); the simple create's id refusals and its
    ///   0x6a/0x6e → 0x33 remap apply;
    /// - the base 0x1A (the AR) also drops its launcher's rounds: `Pickup_CreateSimple(gun+0x90,
    ///   0x1B, BLData+0x1B8 + weapon_data[0x1B].id·0xC, kind 1)` and that pickup gets
    ///   `obj+0xF0 |= 0x10` (hidden — still takeable, see `update_pickups`).
    /// The drop runs before `Player_WeaponNone` [M :61], in every scenario: no scenario word is
    /// read on this arm.
    pub fn player_death_drops(held: u8, inv: &Inventory, m: &Mat4, w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Vec<Pickup> {
        let held = held as usize;
        let mut out = Vec::new();
        if w.model(held) == 0 { return out; }
        let base = w.base(held);
        let clip = |slot: usize| inv.clip.get(slot).copied().unwrap_or(0);
        out.extend(Self::create_simple_mp(m, base, clip(base as usize), kind::WEAPON, w, models));
        if base == 0x1a {
            if let Some(mut p) = Self::create_simple_mp(m, 0x1b, clip(w.id(0x1b) as usize), kind::AMMO, w, models) {
                p.hidden = true;
                out.push(p);
            }
        }
        out
    }

    /// `Pickup_Create` (0x18dda0) for a level-placed pickup (type 0xF0, `parsemap_create_dynamic_objects`):
    /// the placement's extra words give the type, id, switch channel, sound, respawn and lifetime. The pickup
    /// starts at rest (state 1, on the floor). The model comes from the placement's celglist (the placement's
    /// object), NOT from `weapon_data[id]+0x80` — the glist is passed as `param_4` to `Pickup_Create` [M 0x1d04f0].
    /// Kinds 7–11 are intercepted by `Pickup_Create` → `Pickup_CreateFromSet` (0x18f1b0): a kind-0 pickup of the
    /// set weapon (`PickupMatrix[row][(kind-7)*2]`, the BASE id, `clip_size·2` rounds, the WEAPON's own glist —
    /// not the placement's object).
    /// `has_gold_medal` = `PlrStats_HasGoldMedal` 0x199a40 over the current `bonus[0]` word and the level's
    /// BaseMap — the game's gate sits between the id check and the set intercept [M 0x18dda0:88-104:
    /// `if ((uVar7 == 6) && (PlrStats_HasGoldMedal__Fv(), lVar3 == 0)) return 0;`] — a kind-6 (the '007'
    /// bonus) with no gold medal for the level creates NOTHING.
    pub fn create_placed(translation: V3, rotation: [f32; 3], type_: u16, id: u16, rounds: i16, switch_channel: u16, sound: u16, respawn: u16, lifetime: u8, model: u32, bounds: Model, w: &WeaponData, models: &std::collections::HashMap<u32, Model>, has_gold_medal: bool) -> Option<Pickup> {
        if id == 0xFFFF { return None; }
        // The kind-6 gold-medal gate, in the game's order: after the id −1 check, BEFORE the
        // 7..=11 set intercept [M 0x18dda0:89-104].
        if type_ == kind::BOND_BONUS && !has_gold_medal { return None; }
        if (7..=11).contains(&type_) {
            return Self::create_from_set(translation, rotation, type_, w, models);
        }
        if model == 0 { return None; }
        // Build the matrix directly from the placement translation — do NOT call `create` which lowers the
        // Y by `radius - |centre.y|` (that's for DROPPED pickups that fall to the floor; level-placed
        // pickups are already at the correct height). Lowering puts the sphere centre below the floor,
        // causing the LOS test in `touches` to fail [bug fix C-12].
        // Pickup_Create builds obj+0x90 with CCO(0) → View_RotTransMatrix; the Mat_Copy
        // alternate is dead from the dispatcher (MATRIX* 0) [M 0x18dda0:108-113, 0x1d04f0:459-462].
        let m = nf_formats::placement::view_rot_trans_matrix(rotation, translation);
        let p = Pickup {
            kind: type_, weapon: id, rounds, model, bounds, m,
            start: translation, vel: [0.0; 3], state: 1, lifetime: 0,
            switch_channel,
            sound: if sound == 0xFFFF { None } else { Some(sound as u32) },
            hidden: false, gone: false, from: None, obj: None,
            respawn, respawn_ticks: 0, spin: type_ == kind::BOND_BONUS,
            label: 0,
        };
        let mut p = p;
        p.lifetime = if lifetime == 0 { 0 } else { lifetime as u16 * 60 };
        if type_ == kind::WEAPON && p.rounds == 0 {
            p.rounds = w.clip_size(id as usize);
        }
        Some(p)
    }

    /// `Pickup_CreateFromSet` (0x18f1b0): the kind is 7–11 (`Pickup_Create`'s intercept [M 0x18dda0:104-105]);
    /// the weapon is `PickupMatrix[row][(kind-7)*2]` (row 0 in SP [L MPSettings+0x1B4 = 0]); the created
    /// pickup is kind 0 of the weapon's BASE id with `clip_size(base)·2` rounds and the WEAPON's own model
    /// (`weapon_data[base]+0x80` — the placement's object is not used) [M 0x18f1b0:38-47]. When the set weapon
    /// is the AR (0x1a) the game also drops a kind-1 pile of its grenade launcher (`weapon_data[0x1B]`, a full
    /// clip, model 0x20007c4, at +0.1,+0.1, with a 0.5 fall velocity [M :49-62] — the offset/velocity are the
    /// port's unmodelled remainder). State 1 (the set pickups rest where placed).
    pub fn create_from_set(translation: V3, rotation: [f32; 3], set: u16, w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Option<Pickup> {
        Self::create_from_set_row(translation, rotation, set, &PICKUP_MATRIX_ROW0, w, models)
    }

    /// [`Pickup::create_from_set`] over the match's weapon-set row (`MPSettings+0x1B4`'s row of
    /// `PickupMatrix`, the Random row once filled) — mp-lobby-settings: the MP arenas' set pickups
    /// follow the lobby's Weapon Set [M 0x18f1b0:56].
    pub fn create_from_set_row(translation: V3, rotation: [f32; 3], set: u16, row: &[u16; 5], w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Option<Pickup> {
        let weapon = *row.get((set.checked_sub(7)?) as usize)?;
        let base = w.base(weapon as usize) as u16;
        let model = w.model(base as usize);
        let bounds = *models.get(&model)?;
        let rounds = (w.clip_size(base as usize) as i16).wrapping_mul(2);
        let m = nf_formats::placement::view_rot_trans_matrix(rotation, translation); // [M 0x18dda0:108 CCO(0)]
        // The create call's stack arguments [M 0x18f1b0 disasm: `sw v1(0xF5),0(sp)` 0x18f24c →
        // param 9 sound, `sw s5(1),8(sp)` → param 10 rest, `sw s6(3),16(sp)` 0x18f25c → param 11,
        // `sw zero,24(sp)` → param 12; `Pickup_Create` 0x18dda0 stores param 11 → +0x2C (the
        // respawn: 0x18dda8 `lhu v1,272(sp)` → 0x18def8 `sh v0,44(s3)`) and param 12 → +0x2E
        // (the lifetime: 0x18ddb0 → 0x18df08)]. So every set pickup respawns 3·10 s after a take
        // (`Pickup_Update` 0x18e148's `FRAME_RATE_INT · respawn · 10` wait) — mp-world-sync: the
        // port's 0 deleted the arenas' weapons for good on the first take.
        Some(Pickup {
            kind: kind::WEAPON, weapon: base, rounds, model, bounds, m,
            start: translation, vel: [0.0; 3], state: 1, lifetime: 0,
            switch_channel: 0, sound: Some(SOUND),
            hidden: false, gone: false, from: None, obj: None,
            respawn: SET_RESPAWN, respawn_ticks: 0, spin: false,
            label: 0,
        })
    }

    /// `Pickup_CreateFromSet` 0x18f1b0's second create [M :49-62 + disasm 0x18f280-0x18f31c]: when
    /// the set's table entry (`PickupMatrix[row][kind-7]`, before the base lookup) is the AR 0x1A,
    /// the game also creates a kind-1 pile of its launcher's rounds beside it:
    /// `Pickup_Create(pos + (0.1, 0, 0.1), rot, glist 0x020007C4, kind 1, id weapon_data[0x1B]+0,
    /// rounds weapon_data[0x1B]+0x92 (one clip, not doubled), switch 0, sound 0xFFFF, at rest,
    /// respawn 3, lifetime 0, label 0)` — 0x18f2cc `ori v1,zero,0xffff` → `sw v1,0(sp)` (param 9),
    /// `sw s5(1),8(sp)` (rest), `sw s6(3),16(sp)` (respawn), `addiu t0,zero,1` (kind 1). No hide
    /// bit is set on it (unlike the death drop's pile). `None` for every other entry, or when the
    /// level has no 0x020007C4 model (`hashtable_hashcode_to_celglist` 0 → `Pickup_Create`'s
    /// null-glist return). Unmodelled: the `obj+0xE8 = 0.5` store after the create (its reader is
    /// not traced). The row-0 (single player) table holds no 0x1A, so this only creates in a
    /// match whose weapon set lists the AR.
    pub fn create_from_set_pile(translation: V3, rotation: [f32; 3], set: u16, row: &[u16; 5], w: &WeaponData, models: &std::collections::HashMap<u32, Model>) -> Option<Pickup> {
        const AR: u16 = 0x1a;
        const LAUNCHER: usize = 0x1b;
        const PILE_GLIST: u32 = 0x0200_07c4;
        if *row.get((set.checked_sub(7)?) as usize)? != AR { return None; }
        let bounds = *models.get(&PILE_GLIST)?;
        let t = [translation[0] + 0.1, translation[1], translation[2] + 0.1];
        let m = nf_formats::placement::view_rot_trans_matrix(rotation, t);
        Some(Pickup {
            kind: kind::AMMO, weapon: w.id(LAUNCHER), rounds: w.clip_size(LAUNCHER), model: PILE_GLIST, bounds, m,
            start: t, vel: [0.0; 3], state: 1, lifetime: 0,
            switch_channel: 0, sound: None,
            hidden: false, gone: false, from: None, obj: None,
            respawn: SET_RESPAWN, respawn_ticks: 0, spin: false,
            label: 0,
        })
    }

    /// `Pickup_Create` 0x18dda0:166-183's push-out, for the falling creates (param 10 = 0 — every
    /// `Pickup_CreateSimple` call: `sw zero,8(sp)` at 0x18f44c [M]). The world sphere is obj+0x80 as
    /// `Control_BuildWorldSph` 0x133070 built it at :162 — the glist centre (`glist+0x10`) through
    /// the CREATE matrix `m0` (the caller's, `Mat_Copy` :112), BEFORE `Mat_Align2Up` re-aims the
    /// rows at :165 (0x80 is not rebuilt until :180) — at the unlowered translation `start`. It goes
    /// through `Collide_SphereIntersect` (radius obj+0x8C = `glist+0x1c`, mask 0x50d) and the
    /// translation and the fall start take the push (`obj+0xC0 += centre' − centre` :171-176).
    pub fn push_out(&mut self, m0: &Mat4, world: &crate::world::CollisionWorld) {
        let c = self.bounds.centre;
        let mut centre = self.start;
        for a in 0..3 { centre[a] += m0[0][a] * c[0] + m0[1][a] * c[1] + m0[2][a] * c[2]; }
        let dp = world.sphere_push(centre, self.bounds.radius, 0x50d);
        if dp == [0.0; 3] { return; }
        for a in 0..3 { self.m[3][a] += dp[a]; self.start[a] += dp[a]; }
    }

    /// `NF_DROPCENSUS=1` diagnostics for a fresh drop (before its push): the drawn/take sphere centre
    /// (the aligned matrix) after no push, the aligned-centre push (the 11-21 port) and the
    /// create-matrix push, and whether the line from the dropper's position `from` to that centre
    /// is blocked (`segment`) — a blocked centre sits behind a face from the dropper's side.
    pub fn census(&self, m0: &Mat4, from: V3, world: &crate::world::CollisionWorld) {
        let c = self.bounds.centre;
        let at = |m: &Mat4| { let mut v = self.start; for a in 0..3 { v[a] += m[0][a] * c[0] + m[1][a] * c[1] + m[2][a] * c[2]; } v };
        let (ca, c0) = (at(&self.m), at(m0));
        let r = self.bounds.radius;
        let pa = world.sphere_push(ca, r, 0x50d);
        let p0 = world.sphere_push(c0, r, 0x50d);
        let fin = |dp: V3| [ca[0] + dp[0], ca[1] + dp[1], ca[2] + dp[2]];
        let blocked = |q: V3| world.segment(from, q).is_some();
        let (n, a, o) = (fin([0.0; 3]), fin(pa), fin(p0));
        let len = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        eprintln!("[dropcensus] weapon {:#x} r {r:.3} from ({:.2},{:.2},{:.2}) none {} aligned {} create {} push_aligned {:.3} push_create {:.3} centre_gap {:.3}",
            self.weapon, from[0], from[1], from[2], blocked(n) as u8, blocked(a) as u8, blocked(o) as u8, len(pa), len(p0),
            len([ca[0] - c0[0], ca[1] - c0[1], ca[2] - c0[2]]));
    }

    /// `Pickup_Create` for a dropped pickup: upright with the matrix's heading (`Mat_Align2Up(M, +Y, Mat_GetDir(M))`,
    /// the direction taken as row 2 — *suggested*), lowered by radius − |centre y|, falling. *Deviations*: the
    /// fall ray starts at the given translation (`build_PointOnFloor`'s result is not read); the sphere push-out
    /// (`Collide_SphereIntersect`) is `push_out`, run by the creator with the world and the create matrix.
    fn create(m: &Mat4, weapon: u16, rounds: i16, kind: u16, model: u32, bounds: Model) -> Pickup {
        let t = trans(m);
        let dir = [m[2][0], 0.0, m[2][2]];
        let l = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        let z = if l > 1e-6 { [dir[0] / l, 0.0, dir[2] / l] } else { [0.0, 0.0, 1.0] };
        // x = up × z, y = up.
        let x = [z[2], 0.0, -z[0]];
        let y = t[1] - (bounds.radius - bounds.centre[1].abs());
        let m = [[x[0], x[1], x[2], 0.0], [0.0, 1.0, 0.0, 0.0], [z[0], z[1], z[2], 0.0], [t[0], y, t[2], 1.0]];
        Pickup { kind, weapon, rounds, model, bounds, m, start: t, vel: [0.0; 3], state: 0, lifetime: DROP_LIFETIME, switch_channel: 0, sound: Some(SOUND), hidden: false, gone: false, from: None, obj: None, respawn: 0, respawn_ticks: 0, spin: false,
            label: 0,
        }
    }

    /// The state-2 respawn wait [M 0x18e148:182-189]: after `FRAME_RATE_INT · respawn · 10` ticks the
    /// pickup shows again (`obj+0xF0 &= ~0x10`, state 1) and nothing else that tick. Call once per tick
    /// for pickups in state 2.
    pub fn respawn_wait(&mut self) {
        if self.state != 2 { return; }
        if self.respawn_ticks > 0 { self.respawn_ticks -= 1; }
        if self.respawn_ticks == 0 {
            self.hidden = false;
            self.state = 1;
        }
    }

    /// `+0x38` spin [M 0x18e148:193-201]: while set, `obj+0x90` gets `RotMatrix((0, REC_FRAME_RATE, 0))`
    /// concatenated per tick — about +Y by 1/60 rad.
    pub fn spin_tick(&mut self) {
        if !self.spin { return; }
        // G-046: the spin is RotMatrix((0, REC_FRAME_RATE, 0)) [M 0x18e148:193-201] — REC_FRAME_RATE
        // 0x3c888889 [L ee_snapshot 0x30d0dc], its sines PS2Sinf3 lanes [M RotMatrix 0x1e2368:28-31],
        // the row products/sums EE mul.s/add.s.
        let a = f32::from_bits(0x3c88_8889);
        let s = crate::trig::sinf(a);
        let c = crate::trig::cosf(a);
        let mul = nf_formats::ps2float::mul;
        // Rotate the matrix's x/z rows about Y, keeping the translation row.
        for r in 0..3 {
            let (x, z) = (self.m[r][0], self.m[r][2]);
            self.m[r][0] = crate::trig::ee_add(mul(x, c), mul(z, s));
            self.m[r][2] = crate::trig::ee_sub(mul(z, c), mul(x, s));
        }
    }


    /// `Pickup_Create`'s level-conditional rounds override [M 0x18dda0: `if (GameState+0x12 ==
    /// 0x7000008 && id == 0x2c) rounds = 4` — the rocket pickups on the vault level always carry 4,
    /// whatever the placement word says; the disc's placement says 5 [D the 07000008 census]]. Every
    /// `Pickup_Create` caller goes through it (the placements, the scripts, `Pickup_CreateSimple`).
    pub fn create_rounds_override(level: u32, id: u16, rounds: i16) -> i16 {
        if level == 0x0700_0008 && id == 0x2c { 4 } else { rounds }
    }

    /// The world sphere centre (`obj+0x80`, `Control_BuildWorldSph`): the glist centre through the matrix.
    pub fn centre(&self) -> V3 {
        let (c, m) = (self.bounds.centre, &self.m);
        [0, 1, 2].map(|k| c[0] * m[0][k] + c[1] * m[1][k] + c[2] * m[2][k] + m[3][k])
    }

    /// `Pickup_Update`'s fall (state 0): velocity += gravity · (1/60)², translation += velocity; the ray runs
    /// from the PREVIOUS tick's translation (obj+0x40: the movement pass copies last tick's `obj+0x30` there,
    /// which for pickups — flags2 0x44 — is the previous `obj+0xC0` translation [M 0x18e148:110-114 +
    /// 0x1336f8:212-231, fix-player2]) to the translation lowered by |centre y| finds the floor; once the
    /// translation is below the hit, the pickup rests at hit + `HIT+0x30` · (−|centre y|) + info `+0x10`
    /// (translation − sphere centre, fixed at creation), so its sphere centre sits |centre y| above the hit.
    /// *Suggested*: `HIT+0x30` taken as the unit ray (U-036).
    pub fn fall(&mut self, world: &CollisionWorld) {
        if self.state != 0 { return; }
        self.vel[1] += world.gravity_y() * REC_SQ;
        for k in 0..3 { self.m[3][k] += self.vel[k]; }
        let t = trans(&self.m);
        let to = [t[0], t[1] - self.bounds.centre[1].abs(), t[2]];
        if let Some(f) = world.segment(self.start, to) {
            let hit = [0, 1, 2].map(|k| self.start[k] + (to[k] - self.start[k]) * f);
            if t[1] - hit[1] < 0.0 {
                let ray = [0, 1, 2].map(|k| to[k] - self.start[k]);
                let l = (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt().max(1e-12);
                let (cy, c) = (self.bounds.centre[1].abs(), self.centre());
                for k in 0..3 { self.m[3][k] = hit[k] - ray[k] / l * cy + (t[k] - c[k]); }
                self.vel = [0.0; 3];
                self.state = 1;
            }
        }
        // The next tick's sweep starts here (the game's `obj+0x40` follows the translation each tick).
        self.start = trans(&self.m);
    }

    /// `Pickup_Update`'s touch test for Bond: alive, the sphere centre within radius + 1.1 of his position (squared
    /// distances), and a clear line from his world-sphere centre (`obj+0x80`) to the pickup's [M 0x18e148:203-214
    /// + L: the distance test uses the player's position (+0x30), the LOS test the player's world-sphere centre
    /// (+0x80) — two different points]. `pos` = the player position, `body` = the player's sphere centre
    /// (`Bond::sphere_centre`).
    pub fn touches(&self, world: &CollisionWorld, cel: Option<usize>, pos: V3, body: V3) -> bool {
        let c = self.centre();
        let r = self.bounds.radius + 1.1;
        let d2 = (c[0] - pos[0]).powi(2) + (c[1] - pos[1]).powi(2) + (c[2] - pos[2]).powi(2);
        // The game gates the ray on the distance: `fVar13 = Vec_SqDist3D(pickup+0x80, player+0x30) < fVar12 &&`
        // short-circuits BEFORE `Collide_LineOfSight` [M 0x18e148:210-214] — a far pickup never casts. The
        // port cast the take-ray for every pickup every tick (the 07000006 cut-scene profile: update_pickups
        // 1.0 ms/tick on the level's 11 pickups — the sim tick's largest scoped block — vs 0.001 after), so
        // the reordering is the game's own order, not an approximation. Same result: the LOS only decided
        // when the distance gate passes.
        if d2 >= r * r { return false; }
        // A resting pickup whose model centre y ≈ 0 (live: the 07000001 guard drops of weapon 0xe rest with their
        // centre ON the floor [L drop-stand-height probe 2026-10-22: centre 5.3452 vs the floor ray 5.3452096])
        // ends the ray ON the floor triangle; the port's `segment` counts t = 1.0 as a hit, which refused every
        // such drop forever (some drops never picked up). The game takes floor-resting drops
        // [L 01-raptor.trace 6.0 s], so its take ray returns clear on the endpoint contact. The settled filter
        // chain (drop-stand-height, 2026-10-22): `Pickup_Update` 0x18e148:210-214 calls `Collide_LineOfSight`
        // (0x1edf50 = `Collide_RayIntersect(...)==0`, one call) from the player's world-sphere centre to
        // **the pickup's own obj passed as the exclude** — `Collide_PickObj` 0x1eae80:15-19 skips the HITTEST's
        // two exclude objects, so the ray's own endpoint (inside the pickup's world sphere, dist 0 < r) never
        // blocks. The floor contact: the ray ends at the resting centre, which the fall puts |centre.y| above the
        // floor hit [M 0x18e148:150-173 — position = ground-hit point + normal·(−|bounds centre y|) + model
        // centre, state → 1] — for the Raptor |centre.y| ≈ 5e-7 [L probe]: ON the plane by design, never sunk.
        // The take ray's triangle test is `Intersect_RayGeom` 0x10a8c8 (`Collide_LineOfSight` 0x1edf50 →
        // `Collide_RayIntersect` 0x1ec690:100 sets the query type 0x201 → `Collide_Intersect` 0x1ebaa8:229
        // dispatches ident-0x201 static geom there). Its quantisation is real: the vertices are int16 shorts
        // converted to float and multiplied by the constant quad (2^-14, 2^-14, 2^-14, 1.0) [M 0x10a8c8:138-149;
        // the same 2^-14 quad again at 0x10a8c8:315-317 for the returned hit position/normal; sister
        // 0x1e92d8:185-187 in the point test] — the geometry carries no detail below the 2^-14 = 6.1e-5 quantum.
        // But NO decompile line gives an END-OF-RAY band: the t-range is exact — backface `0.0 <= dot(n,dir)`
        // skipped [M 0x10a8c8:168], `0.0 <= t <= 1.0` [M 0x10a8c8:171-172], and a candidate needs `t < best`
        // with best initialised to 1.0 [M 0x10a8c8:95,135,180], so the game's ONLY end tolerance is that an exact
        // t == 1.0 plane contact does not block; the three edge/inside tests are exact sign comparisons, no
        // epsilon [M 0x10a8c8:220-244]. The port's float rest carries no quantization, so its endpoint can sit a
        // float-noise sliver INSIDE the plane (a batch-1022l run measured one >1e-4 deep — the take refused; this
        // tree's sweep of ~50 stands around two drops found none, worst t: no hit at all), a state the game's own
        // rest never produces. The end band is therefore the port's float-noise slack at 1e-3 (a millimetre — 10x
        // the observed batch case, 16x the game's quantum, far below any real cover's thickness): a hit within it
        // is the resting floor, not cover. [S] unverified: the 1e-3 band is a port choice, not a game rule — no
        // [M] line gives it (the game's rule is the exact t < 1.0 above).
        // fix-safe08b: the ray is the game's flags-0x721 query — cel-scoped (`Collide_StraddleCels`
        // 0x1eac98 from the player's cel, obj+0x20), the 0x1000 cage skipped (bit 0x20) and the
        // surface classes 0xd/0xe skipped (`Collide_Intersect` 0x1ebaa8's tail, bit 0x1; the class test
        // is `(surface & 0x3f) - 0xd < 2` [M-dis Intersect_PointGeom 0x1e92d8 @0x1e9890]).
        // What never blocks, per the same chain: the DROPPED GUN's and the CORPSE's own shapes —
        // `Pickup_Create` 0x18dda0:137 gives the pickup obj bits `glist+0x44 & ~0x200 | 0x840`, the corpse
        // gets bit 0x20 (`NDrone2_SetAsDead` 0x14a2f0), and `Collide_PickObj` 0x1eae80:72-78 skips bit 0x20
        // for EVERY query and bit 0x40 (pickups) when the query flags carry 0x8 — the ground ray
        // `build_PointOnFloor` 0x1c95a8:52 runs 0x70c (bit 0x8 set). So Bond never stands on a drop or a
        // corpse in the game, and the port registers neither — `Bond::stand_at` at floor + 1.1 is the game's
        // own standing height everywhere a drop rests.
        // [S] unverified band (see above): the game's ray test is exact (t < 1.0 blocks, t == 1.0 clear
        // [M 0x10a8c8:95,135,171-172,180]); 1e-3 is the port's slack for its float rest, kept out of
        // game-behaviour claims. A settling read is in docs/reports/cite-take-ray-tolerance.md.
        let los = world.segment_take_scoped(cel, body, c).map_or(true, |t| t >= 1.0 - 1e-3);
        // `NF_PICKUPLOG=1`: every take test — Bond's position, the pickup centre, the distance against
        // radius + 1.1, the LOS ray, and the state (fix-player2's drop diagnostics).
        if crate::env_flag!("NF_PICKUPLOG") {
            eprintln!("[take-test] weapon {:#x} kind {} state {}: bond ({:.3}, {:.3}, {:.3}) centre ({:.3}, {:.3}, {:.3}) dist {:.3} vs r {:.3} los {}",
                self.weapon, self.kind, self.state, pos[0], pos[1], pos[2], c[0], c[1], c[2], d2.sqrt(), r, los);
        }
        los
    }
}

/// Bond's carried rounds and weapons (BLData = player `obj+0xE0`).
#[derive(Clone, Debug)]
pub struct Inventory {
    /// `+0x170 + 2·t`: rounds carried per ammo type.
    pub carried: Vec<i16>,
    /// `+0x1B8 + 0xC·w`: rounds in weapon w's clip; `+0x1BA`: owned.
    pub clip: Vec<i16>,
    pub owned: Vec<bool>,
    /// `+0x1BB + 0xC·w`: the weapon's fire-mode byte (fix-weapon-modes). The game stores it in the
    /// same per-weapon record as the clip and the owned byte, and every reader keys it by the record
    /// id: `Player_Weapon` 0x1a24c8 cycles it (pad ○, `Input_Action(0xc, 4)`), the reload re-arms the
    /// shot budget from `weapon_data[w]+0x28 + mode·2` (`Player_WeaponFiring` 0x1a5460),
    /// `Bullet_init` 0x12c5a0 reads the same pair for the spread and `HUD_UpdateAmmoPane` 0x19a7f0
    /// picks the label `weapon_data[w]+0x30 + mode·4` with it.
    pub fire_mode: Vec<u8>,
    /// `+0x70C + id`: key flags (`Player_EquipKey` 0x1a97a0 writes 1; `Lock_Activate` 0x1aed00:19
    /// reads them) [M]. Indexed by the pickup's key id, or by a lock's record u16[1].
    pub keys: Vec<bool>,
    /// The player-0 `Upgrades` row (0x2beea8, 9 bytes) `Upgrade_Weapon` 0x1a8f30 reads: rebuilt
    /// from the bonus word by `Menu_SetBonus` 0x1ff898 (`crate::progress::upgrades_from_bonus`).
    /// All zero on a fresh profile [L ee_start_05 0x2beea8]. Not part of the RAM save: the game
    /// keeps it beside the bonus word, not in BLData.
    pub upgrades: [u8; 9],
}

impl Inventory {
    pub fn empty(weapons: usize, ammo_types: usize) -> Inventory {
        Inventory {
            carried: vec![0; ammo_types],
            clip: vec![0; weapons],
            owned: vec![false; weapons],
            keys: vec![false; 0x100],
            fire_mode: vec![0; weapons],
            upgrades: [0; 9],
        }
    }

    /// Bond on 07000005 at the level start [L] (`Player_InitWeapon` is not read): weapons 1, 2 (P2K, 7 loaded),
    /// 0x4A, 0x4E, 0x50, 0x54; 41 rounds of type 1.
    pub fn level_start(weapons: usize, ammo_types: usize) -> Inventory {
        let mut inv = Inventory::empty(weapons, ammo_types);
        for (w, c, own) in [(1, 1, true), (2, 7, true), (0x33, 1, false), (0x4a, 100, true), (0x4c, 1, false), (0x4e, 500, true), (0x4f, 1, false), (0x50, 0, true), (0x54, 1, true)] {
            if w < weapons { inv.clip[w] = c; inv.owned[w] = own; }
        }
        if ammo_types > 1 { inv.carried[1] = 41; }
        inv
    }

    fn cap(w: &WeaponData, t: usize) -> i16 { w.ammo_cap.get(t).copied().unwrap_or(0) }

    /// The clip slot a weapon uses: its base's when `+0x05` is set and their ammo types agree.
    pub fn clip_slot(w: &WeaponData, id: usize) -> usize {
        let base = w.base(id) as usize;
        if w.shares_base_clip(id) && w.ammo_type(id) == w.ammo_type(base) { base } else { id }
    }

    /// `Player_EquipWeapon` (single player; `Upgrade_Weapon` taken as the identity — no upgrades bought). `loaded`:
    /// the first-person model `+0xDC` is in memory (`hashtable_getitem`). Not owned (by its base): owned, a full clip,
    /// and the rounds beyond it carried; owned: refused when full or no rounds, else carried. Carried ≤ the cap.
    pub fn equip_weapon(&mut self, w: &WeaponData, id: usize, rounds: i16, loaded: bool) -> bool {
        if w.first_person(id) == 0 || !loaded { return false; }
        let (base, t) = (w.base(id) as usize, w.ammo_type(id));
        if base >= self.owned.len() || t >= self.carried.len() { return false; }
        if !self.owned[base] {
            self.owned[base] = true;
            let slot = Self::clip_slot(w, id);
            let old = self.clip[slot];
            self.clip[slot] = w.clip_size(id);
            let extra = rounds.wrapping_add(old).wrapping_sub(w.clip_size(id));
            if extra > 0 { self.carried[t] = self.carried[t].wrapping_add(extra); }
        } else {
            if self.carried[t] >= Self::cap(w, t) || rounds == 0 { return false; }
            self.carried[t] = self.carried[t].wrapping_add(rounds);
        }
        self.carried[t] = self.carried[t].min(Self::cap(w, t));
        // The Ronin case [M 0x1a8a58:81-85]: equipping 0x52 clears `BLData+0x59E` — the owned byte
        // of record 0x53 (`+0x1BA + 0x53·0xC`), the remote the deploy handed over — so the remote
        // leaves the weapon cycle once the case is carried again. (The hand switch that goes with it,
        // `+0x63 = 0x52` while `+0x62 == 0x53`, is `ronin_retake_request`.)
        if id == RONIN_CASE as usize {
            if let Some(o) = self.owned.get_mut(RONIN_REMOTE as usize) { *o = false; }
        }
        true
    }

    /// `Player_EquipWeapon`'s 0x52 tail [M 0x1a8a58:81-85]: after a successful equip of the Ronin case
    /// (0x52), a player whose current weapon (`M_CONTROL+0x62`) is the remote 0x53 gets the switch
    /// request `+0x63 = 0x52` — not gated by the auto-switch option, and it overrides the
    /// `Player_IsBetterWeapon` request (written just before it). `None` = no request from this tail.
    pub fn ronin_retake_request(equipped: u16, held: u8) -> Option<u16> {
        (equipped == RONIN_CASE && held == RONIN_REMOTE).then_some(RONIN_CASE)
    }

    /// `Player_EquipAmmo`: below the cap and with rounds, they are carried (flag `+0x68 & 0x10` weapons fill an empty
    /// clip first), clamped; returns carried − (old + clip filled), 0 = refused (as the game computes it).
    pub fn equip_ammo(&mut self, w: &WeaponData, id: usize, rounds: i16) -> i16 {
        let t = w.ammo_type(id);
        if t >= self.carried.len() || self.carried[t] >= Self::cap(w, t) || rounds == 0 { return 0; }
        let (mut rounds, mut filled) = (rounds, 0i16);
        if w.flags(id) & 0x10 != 0 {
            let slot = Self::clip_slot(w, id);
            if slot < self.clip.len() && self.clip[slot] == 0 {
                filled = rounds.min(w.clip_size(id));
                self.clip[slot] = filled;
                rounds = rounds.wrapping_sub(w.clip_size(id));
                if rounds < 1 { return filled; }
            }
        }
        let old = self.carried[t];
        self.carried[t] = old.wrapping_add(rounds).min(Self::cap(w, t));
        self.carried[t].wrapping_sub(filled.wrapping_add(old))
    }

    /// `Upgrade_Weapon` (0x1a8f30): the pickup id remap every human-path pickup goes through
    /// (`Pickup_Handler` 0x18e650:142-144). 6 → `UpgradedHandguns[Upgrades]`, 0x1E/0x24/0x43/0x4A/0x4E/0x56
    /// via their tables, **10 → 0xC when `GameState[0x52]` is non-zero** [M]. `GameState[0x52]` is the
    /// BYTE at +0x52, the game-complete flag (`Progress::game_complete`): `Menu_SetLevelBonus` 0x1ffa10
    /// sets it on finishing 0x0700001B, `Boot_LoadPTPData` 0x1c8560 / `Menu_MapDefaultCodename`
    /// 0x1f7fa8 restore it from the profile, `P_CREDITS_Handler` 0x2152b0 reads it [M every writer] —
    /// NOT the clock (`GameState+0x34`). Record 0xC is the stronger record of 10 (+0x0C damage 4.0 vs
    /// 2.0, +0x28 full-auto 999 vs 1, its own name 0x05000073) [L weapon_data]. 0x54 mutates the Laser Watch records' zoom (8.0 / 16.0) instead of remapping [M 0x1a8f30:43-51].
    /// The tables' slot 0 holds the base id and `Upgrades` = 0 without the upgrade shop [L ee_start_05.bin:
    /// UpgradedHandguns 0x2bee08 = [2,4,6,8], Snipers 0x2bee28 = [0x1e,0x20,0x22,0x22], SilencedSnipers
    /// 0x2bee38 = [0x24,0x26,0x28,0x28], DartGuns 0x2bee68 = [0x43,0x44,0x44,0x44], Tasers 0x2bee48 =
    /// [0x4a,0x4c,0x4c,0x4c], Lasers 0x2bee18 = [0x4e,0x4f,0x4f,0x4f], PDAs 0x2bee58 = [0x56,0x57,0x57,0x57],
    /// Upgrades 0x2beea8 = 0].
    pub fn upgrade_weapon(id: u16, upgrades: &[u8; 9], game_complete: u32) -> u16 {
        // Each table reads its own byte of the player-0 `Upgrades` row (0x2beea8), filled from the
        // gold-medal rewards (`crate::progress::upgrades_from_bonus`, `Menu_SetBonus` 0x1ff898) —
        // [M the jump table at 0x2fc9a0: 6 → `lbu 0x2beea8` (row[0]), 0x4e → 0x2beeaf ([7]),
        // 0x1e / 0x24 → 0x2beeab ([3]), 0x4a → 0x2beeae ([6]), 0x56 → 0x2beead ([5]), 0x43 →
        // 0x2beeac ([4]), 0x54 → 0x2beeaa ([2])]. The game indexes the table with the byte
        // unclamped; the byte is a kind-4 group's set count (at most 3), so `min(3)` never bites.
        const HANDGUNS: [u16; 4] = [2, 4, 6, 8];
        const SNIPERS: [u16; 4] = [0x1e, 0x20, 0x22, 0x22];
        const SILENCED_SNIPERS: [u16; 4] = [0x24, 0x26, 0x28, 0x28];
        const DART_GUNS: [u16; 4] = [0x43, 0x44, 0x44, 0x44];
        const TASERS: [u16; 4] = [0x4a, 0x4c, 0x4c, 0x4c];
        const LASERS: [u16; 4] = [0x4e, 0x4f, 0x4f, 0x4f];
        const PDAS: [u16; 4] = [0x56, 0x57, 0x57, 0x57];
        let t = |tab: &[u16; 4], k: usize| tab[(upgrades[k] as usize).min(3)];
        match id {
            6 => t(&HANDGUNS, 0),
            10 if game_complete != 0 => 0xC,
            0x1e => t(&SNIPERS, 3),
            0x24 => t(&SILENCED_SNIPERS, 3),
            0x43 => t(&DART_GUNS, 4),
            0x4a => t(&TASERS, 6),
            0x4e => t(&LASERS, 7),
            0x56 => t(&PDAS, 5),
            // 0x54: the id is unchanged; the arm writes weapon_data[0x54/0x55]+0x88 (the zoom) =
            // 16.0 when row[2] != 0, else 8.0 [M 0x1a8ff4-0x1a9020]. The port's weapon table is
            // shared and immutable here, so the zoom is applied once at level load
            // (`WeaponData::apply_upgrade_zoom`).
            _ => id,
        }
    }

    /// `Player_IsBetterWeapon` (0x1a6eb0): the auto-switch ranking. The guard: the CURRENT weapon's
    /// base in [0x4a, 0x5e] (the gadgets) blocks every switch [M the `(int)base - 0x4aU > 0x14`
    /// unsigned check]. Then `BestWeapon` (0x2bede0, 18 entries) is walked: the rank of an id is the
    /// slot whose entry's `weapon_data[entry].base` equals the id's base; a base not in the table
    /// ranks -1 (the rockets 0x2C/0x2E, 0x1B, the gadgets) — no switch. Verdict:
    /// `rank(pickup) < rank(current)` [M 0x1a6eb0].
    pub fn is_better_weapon(w: &WeaponData, cur: u8, id: u16) -> bool {
        let base = |x: u16| w.base(x as usize) as u16;
        let cur_base = base(cur as u16);
        if (0x4a..=0x5e).contains(&cur_base) { return false; }
        let (pickup_base, cur_rank) = (base(id), BEST_WEAPON.iter().position(|&e| base(e) == cur_base));
        let Some(cur_rank) = cur_rank else { return false; };
        match BEST_WEAPON.iter().position(|&e| base(e) == pickup_base) {
            Some(pickup_rank) => pickup_rank < cur_rank,
            None => false,
        }
    }

    /// `Player_EquipAmmo`'s id remap [M 0x1a8d18:11-19]: the ammo pickups of the upgraded weapons
    /// remap through their BASE's upgrade then +1 — 0x1f → `Upgrade_Weapon(0x1e) + 1`, 0x25 →
    /// `Upgrade_Weapon(0x24) + 1` (identity without the upgrade shop: slot 0). EquipWeapon's remap
    /// (`Upgrade_Weapon` alone) does NOT do this.
    pub fn upgrade_ammo_id(id: u16, upgrades: &[u8; 9], game_complete: u32) -> u16 {
        match id {
            0x1f => Self::upgrade_weapon(0x1e, upgrades, game_complete).wrapping_add(1),
            0x25 => Self::upgrade_weapon(0x24, upgrades, game_complete).wrapping_add(1),
            _ => id,
        }
    }

    /// `Pickup_Handler` (0x18e650) for Bond. `armour` = `BLData+0x8B0` (the taker's armour, written on the
    /// armour case); `game_complete` = `GameState[0x52]` (the game-complete byte, the 10 → 0xC remap gate —
    /// see `upgrade_weapon`). Types 0/1: a weapon
    /// he lacks is equipped, otherwise its rounds are taken as ammo. Type 2 (key): `Player_EquipKey`, never
    /// refuses [M :217-219]. Type 3 (armour): refused while the armour is ≥ 50.0, else hard-set 50.0 [M
    /// :220-225]. Type 6 (Bond bonus): the game just logs a stat and shows a message — no weapon or ammo
    /// [M :234-236]. D-004: the gold-medal gate is skipped. The remapped id drives the owned-check and the
    /// equip [M 0x18e650:142-144]; the message builds the weapon name from the RAW `+0x24` [M :246], so the
    /// returned `Taken` carries `p.weapon` for display.
    pub fn take(&mut self, w: &WeaponData, p: &Pickup, loaded: bool, armour: &mut f32, game_complete: u32) -> Option<Taken> {
        self.take_ex(w, p, loaded, armour, game_complete, None)
    }

    /// `Pickup_Handler` 0x18e650's take id for a human: single player `Upgrade_Weapon(raw)`; in an
    /// MP match (`MPSettings+0x180 != 0`) the game skips `Upgrade_Weapon` (so neither the handgun
    /// table nor the game-complete 10 → 0xC arm runs) and instead [M 0x18e650:141-160]:
    /// - when the taker's character row (`BOT_getDefaultStats(MPSettings[slot·0x30 + 0x24])`, the
    ///   skin's `default_bot_stats` row) has byte 9 == 1 (`dual`): a 10 becomes 0xD when the
    ///   taker already owns 10 (`BLData+0x232` = the owned byte of record 10);
    /// - otherwise a 0xD becomes 10;
    /// - then `Upgrade_MPWeapon(slot, id)` ([`crate::mp::equip::upgrade_mp_weapon`]).
    /// `mp_dual` = `None` in single player, `Some(dual)` in a match.
    pub fn take_id(&self, raw: u16, mp_dual: Option<bool>, game_complete: u32) -> u16 {
        match mp_dual {
            None => Self::upgrade_weapon(raw, &self.upgrades, game_complete),
            Some(dual) => {
                let owned10 = self.owned.get(10).copied().unwrap_or(false);
                let id = match raw {
                    10 if dual && owned10 => 0xd,
                    0xd if !dual => 10,
                    r => r,
                };
                crate::mp::equip::upgrade_mp_weapon(id)
            }
        }
    }

    /// Professional Mode's one-gun rule (`Pickup_Handler` 0x18e650:167-205, the human arm with
    /// `MPSettings+0x184` and `+0x1BC` set [M]): before a WEAPON pickup the taker does not own is
    /// equipped, the game picks the record it will take away — the first owned record in
    /// 2..=0x47 that is not the set's spawn weapon (`weapon_data[PickupMatrix[row][0]]+2`, the
    /// base). The game's two arms (record 2 when the spawn base is not 2 and record 2 is owned,
    /// else the scan from 3 skipping the spawn base) are this one scan. Records 0/1 and the
    /// gadgets above 0x47 are never taken. `None` = nothing to take away.
    pub fn pro_mode_victim(&self, spawn_base: u16) -> Option<usize> {
        (2..=0x47usize).find(|&r| r != spawn_base as usize && self.owned.get(r).copied().unwrap_or(false))
    }

    /// [`Inventory::take_ex`] with Professional Mode (`pro_spawn` = the set's spawn base when
    /// `MPSettings+0x1BC` is set; only read in a match, `mp_dual` Some). The victim is chosen
    /// before the equip; only a successful weapon equip takes it away: its clip (`+0x1B8`) and
    /// owned byte (`+0x1BA`) are zeroed, the carried rounds stay [M 0x18e650:192-203]. Returns
    /// the take and the record taken away; the caller switches the hand to the new weapon when
    /// the victim is the held one (`+0x63 = the take id` [M :200-202]).
    pub fn take_pro(&mut self, w: &WeaponData, p: &Pickup, loaded: bool, armour: &mut f32, game_complete: u32, mp_dual: Option<bool>, pro_spawn: Option<u16>) -> (Option<Taken>, Option<u8>) {
        let victim = match (mp_dual, pro_spawn) {
            (Some(_), Some(sb)) if p.kind == kind::WEAPON => {
                let up = self.take_id(p.weapon, mp_dual, game_complete) as usize;
                if self.owned.get(up).copied().unwrap_or(true) { None } else { self.pro_mode_victim(sb) }
            }
            _ => None,
        };
        let t = self.take_ex(w, p, loaded, armour, game_complete, mp_dual);
        match (t, victim) {
            (Some(Taken::Weapon { .. }), Some(r)) => {
                if let Some(c) = self.clip.get_mut(r) { *c = 0; }
                if let Some(o) = self.owned.get_mut(r) { *o = false; }
                (t, Some(r as u8))
            }
            _ => (t, None),
        }
    }

    /// [`Inventory::take`] with the match's take id ([`Inventory::take_id`]); `mp_dual = None`
    /// is the single-player take.
    pub fn take_ex(&mut self, w: &WeaponData, p: &Pickup, loaded: bool, armour: &mut f32, game_complete: u32, mp_dual: Option<bool>) -> Option<Taken> {
        // The remapped id decides the owned-check and the equip; the display id stays raw [M 0x18e650:142-144, :246].
        let up = self.take_id(p.weapon, mp_dual, game_complete);
        let id = up as usize;
        // The ammo path's id: `Pickup_Handler` passes `uVar5 = Upgrade_Weapon(raw)` to
        // `Player_EquipAmmo` for BOTH the owned kind-0 arm and kind 1 [M 0x18e650:142-144, case 0
        // else branch + case 1], and `Player_EquipAmmo` then applies its own 0x1f/0x25 remap
        // [M 0x1a8d18:11-19] — the COMPOSITION, not the raw id alone. The id-6 ammo boxes
        // (07000001/07000005) therefore credit `weapon_data[2]`'s pool: ammo type 1, cap 70
        // [L weapon_data: record 6 is ammo type 2 cap-90-clipped — the port credited type 2].
        let ammo_id = Self::upgrade_ammo_id(up, &self.upgrades, game_complete) as usize;
        match p.kind {
            kind::WEAPON if !self.owned.get(id).copied().unwrap_or(true) => {
                self.equip_weapon(w, id, p.rounds, loaded).then_some(Taken::Weapon { weapon: p.weapon })
            }
            kind::WEAPON | kind::AMMO => {
                let n = self.equip_ammo(w, ammo_id, p.rounds);
                (n != 0).then_some(Taken::Ammo { weapon: p.weapon, rounds: n })
            }
            kind::KEY => {
                // `Player_EquipKey` (0x1a97a0): `BLData+0x70C+id = 1`; the key never refuses, so the pickup
                // is always consumed [M 0x18e650:217-219]. `id` is the key index (`+0x24`).
                if let Some(k) = self.keys.get_mut(p.weapon as usize) { *k = true; }
                Some(Taken::Key { id: p.weapon })
            }
            kind::LABEL => {
                // Case 4 [M 0x18e650]: `Txt_BindLabel(+0x34)` when the label word is non-zero (the
                // bound text is the take message via the shared `Text_AddMsg`), then always consumed.
                // 0700000b's id-0x47 item carries label 0x2000036; the briefcase's is 0.
                Some(Taken::Label { label: p.label })
            }
            kind::ARMOUR => {
                // Type 3: refused while `BLData+0x8B0 >= 50.0` (the pickup stays); else `+0x8B0 = 50.0`,
                // `+0x8BC = 1.0` — hardcoded 50, `+0x26` is not read [M 0x18e650:220-225]. (+0x8BC, the
                // HUD flash fraction, is not modelled.)
                if *armour >= 50.0 { return None; }
                *armour = 50.0;
                Some(Taken::Armour)
            }
            kind::BOND_BONUS => {
                // Type 6: the game's `Pickup_Handler` case 6 calls `PlrStat_LogBondBonus` and shows a
                // message — no weapon or ammo. D-004: the gold-medal gate (`Pickup_Create` line 93) is
                // skipped. The pickup is consumed [M 0x18e650:234-236]. fix-objects: returned as
                // `Bonus` so the caller plays the take-time sound 0x14C instead of staying silent.
                Some(Taken::Bonus)
            }
            kind::MESSAGE => {
                // Type 5 [M 0x18e650 case 5:229-233]: a class-3 taker's `BLData+0x888` is cleared
                // (the port's Inventory has no +0x888) and the shared tail runs — message
                // 0x2000013, the take sound, the channel, consumed. Previously refused here, which
                // left the pickup on the floor forever.
                Some(Taken::Message)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Pickup_Create` 0x18dda0:166-183: a drop whose world sphere overlaps a wall is pushed out of it
    /// (`Collide_SphereIntersect`, mask 0x50d) and keeps the push; a drop behind the face (the one-sided
    /// point test) or clear of it is untouched.
    #[test]
    fn a_drop_inside_a_wall_is_pushed_out() {
        // A wall in the x = 0 plane facing +x.
        let wall = vec![
            [[0.0, -5.0, -5.0], [0.0, 5.0, -5.0], [0.0, -5.0, 5.0]],
            [[0.0, 5.0, -5.0], [0.0, 5.0, 5.0], [0.0, -5.0, 5.0]],
        ];
        let w = crate::world::CollisionWorld::from_triangles(wall);
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.2, 1.0, 0.0, 1.0]];
        let mut p = Pickup::create(&m, 2, 5, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let y0 = p.m[3][1];
        p.push_out(&m, &w);
        assert!((p.m[3][0] - 0.5).abs() < 1e-5, "pushed to the radius off the wall: x {}", p.m[3][0]);
        assert!((p.start[0] - 0.5).abs() < 1e-5, "the fall start moves too: {}", p.start[0]);
        assert_eq!(p.m[3][1], y0);
        // Sister: clear of the wall (x 0.8 > r) and behind it (x -0.2): no push.
        for x in [0.8f32, -0.2] {
            let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 1.0, 0.0, 1.0]];
            let mut p = Pickup::create(&m, 2, 5, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
            p.push_out(&m, &w);
            assert_eq!(p.m[3][0], x, "x {x}: untouched");
        }
    }

    /// `Pickup_Create` 0x18dda0:162-176: the push-out sphere is obj+0x80 as `Control_BuildWorldSph`
    /// built it from the CREATE matrix (:112 `Mat_Copy`, :162) — `Mat_Align2Up` re-aims the rows at
    /// :165 and obj+0x80 is not rebuilt before the `Collide_SphereIntersect` at :169. A gun held
    /// rolled onto its side against a wall (its long axis, model x, pointing up): the create-matrix
    /// centre sits 0.1 in front of the wall and is pushed 0.4 clear; the upright (aligned) matrix
    /// swings the same offset 0.3 BEHIND the face, where the one-sided test never pushes — the
    /// aligned-centre port left the drop's take sphere inside the wall, past Bond's reach.
    #[test]
    fn the_push_out_reads_the_create_matrix_sphere_not_the_upright_one() {
        let wall = vec![
            [[0.0, -5.0, -5.0], [0.0, 5.0, -5.0], [0.0, -5.0, 5.0]],
            [[0.0, 5.0, -5.0], [0.0, 5.0, 5.0], [0.0, -5.0, 5.0]],
        ];
        let w = crate::world::CollisionWorld::from_triangles(wall);
        // Rows x = up, y = +x, z = −z (right-handed: x × y = z); translation 0.1 off the wall.
        let m0 = [[0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.1, 1.0, 0.0, 1.0]];
        let bounds = Model { centre: [0.4, 0.0, 0.0], radius: 0.5 };
        let mut p = Pickup::create(&m0, 2, 5, kind::WEAPON, 0, bounds);
        assert!(p.centre()[0] < 0.0, "the upright matrix puts the take sphere behind the wall before the push: {:?}", p.centre());
        p.push_out(&m0, &w);
        assert!((p.m[3][0] - 0.5).abs() < 1e-5, "pushed by r − 0.1 = 0.4 off the create-matrix centre: x {}", p.m[3][0]);
        assert!((p.start[0] - 0.5).abs() < 1e-5, "the fall start takes the push: {}", p.start[0]);
        let c = p.centre();
        assert!(c[0] > 0.0, "the take sphere is on Bond's side of the wall: {c:?}");
        let (pos, body) = ([1.2, c[1], 0.0], [1.2, c[1] + 0.1, 0.0]);
        assert!(p.touches(&w, None, pos, body), "Bond at x 1.2 takes it");
    }

    /// A weapon table with the 07000005 records that matter [L]: P2K (2: type 1, clip 7), SG5 (0x16: type 5, clip 30).
    fn table() -> WeaponData {
        let mut records = vec![[0u8; nf_formats::weapon::RECORD]; 0x73];
        for (w, base, t, clip, model, fp) in [(2usize, 2u16, 1u8, 7u16, 0x0200_08b3u32, 0x0500_0088u32), (0x16, 0x16, 5, 30, 0x0200_0b44, 0x0500_00c0)] {
            let r = &mut records[w];
            r[0..2].copy_from_slice(&(w as u16).to_le_bytes());
            r[2..4].copy_from_slice(&base.to_le_bytes());
            r[5] = 1;
            r[0x80..0x84].copy_from_slice(&model.to_le_bytes());
            r[0x90] = t;
            r[0x92..0x94].copy_from_slice(&clip.to_le_bytes());
            r[0xdc..0xe0].copy_from_slice(&fp.to_le_bytes());
        }
        let mut ammo_cap = vec![0i16; 34];
        ammo_cap[1] = 70;
        ammo_cap[5] = 90;
        WeaponData { records, ammo_cap, ammo_raw: Vec::new() }
    }

    #[test]
    fn a_new_gun_comes_with_a_full_clip_and_then_counts_as_ammo() {
        let w = table();
        let mut inv = Inventory::level_start(0x73, 34);
        assert!(inv.equip_weapon(&w, 0x16, 12, true));
        assert_eq!((inv.owned[0x16], inv.clip[0x16], inv.carried[5]), (true, 30, 0), "12 rounds still fill the clip");
        assert!(!inv.equip_weapon(&w, 0x16, 0, true), "owned and no rounds: refused");
        assert_eq!(inv.equip_ammo(&w, 0x16, 20), 20);
        assert_eq!(inv.equip_ammo(&w, 0x16, 80), 70, "capped at 90");
        assert_eq!(inv.equip_ammo(&w, 0x16, 5), 0, "full: refused");
        assert!(!Inventory::level_start(0x73, 34).equip_weapon(&w, 0x16, 12, false), "first-person model not loaded");
        // Sister: the P2K is owned at the start, so its drop is ammo.
        let p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 2, 5, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut armour = 0.0;
        assert_eq!(inv.take(&w, &p, true, &mut armour, 1), Some(Taken::Ammo { weapon: 2, rounds: 5 }));
        assert_eq!(inv.carried[1], 46);
        assert_eq!(armour, 0.0, "a weapon take does not touch the armour");
    }

    /// mp-drops: `Player_CheckForDeath` 0x190810:42-56 in a match: the held gun drops as a kind-0
    /// pickup of its BASE id carrying the base record's clip (`BLData+0x1B8 + base·0xC`), with the
    /// MP lifetime `FRAME_RATE_INT · 30` and the `+0x38` spin; a record with no world model or an
    /// empty clip drops nothing; the AR (0x1A) adds its launcher's rounds as a hidden kind-1.
    #[test]
    fn a_dead_players_gun_drops_with_its_clip_for_30_seconds_and_spins() {
        let mut w = table();
        for (id, base, model) in [(0x1au16, 0x1au16, 0x0200_0001u32), (0x1b, 0x1b, 0x0200_0002), (0x17, 0x16, 0x0200_0b44)] {
            let r = &mut w.records[id as usize];
            r[0..2].copy_from_slice(&id.to_le_bytes());
            r[2..4].copy_from_slice(&base.to_le_bytes());
            r[0x80..0x84].copy_from_slice(&model.to_le_bytes());
            r[0x92..0x94].copy_from_slice(&30u16.to_le_bytes());
        }
        let mut models = std::collections::HashMap::new();
        for h in [0x0200_0b44u32, 0x0200_0001, 0x0200_0002] { models.insert(h, Model { centre: [0.0, 0.1, 0.0], radius: 0.3 }); }
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [5.0, 2.0, -3.0, 1.0]];
        let mut inv = Inventory::level_start(0x73, 34);
        inv.clip[0x16] = 17;
        inv.carried[5] = 60;
        // The held record 0x17 (base 0x16): the drop is the base with the base slot's clip only.
        let d = Pickup::player_death_drops(0x17, &inv, &m, &w, &models);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].kind, d[0].weapon, d[0].rounds), (kind::WEAPON, 0x16, 17), "base id, the clip (not the carried 60)");
        assert_eq!(d[0].lifetime, 1800, "FRAME_RATE_INT · 30 in a match [M 0x18f440-0x18f47c]");
        assert!(d[0].spin, "every MP pickup spins [M 0x18dda0:138-144]");
        assert_eq!((d[0].state, d[0].respawn, d[0].hidden), (0, 0, false), "falls, deleted when taken, shown");
        assert_eq!(d[0].sound, Some(SOUND));
        // Sister: the SP simple create keeps 120 s and no spin.
        let sp = Pickup::create_simple(&m, 0x16, 17, kind::WEAPON, &w, &models).unwrap();
        assert_eq!((sp.lifetime, sp.spin), (7200, false));
        // An empty clip drops nothing (`Pickup_CreateSimple` returns at rounds 0 [M 0x18f348:10-12]).
        inv.clip[0x16] = 0;
        assert!(Pickup::player_death_drops(0x17, &inv, &m, &w, &models).is_empty());
        // No world model (the fists' record has +0x80 = 0 here) drops nothing.
        assert!(Pickup::player_death_drops(0x47, &inv, &m, &w, &models).is_empty());
        // The AR: its own drop plus the hidden launcher rounds from record 0x1B's clip slot.
        inv.clip[0x1a] = 25;
        inv.clip[0x1b] = 4;
        let d = Pickup::player_death_drops(0x1a, &inv, &m, &w, &models);
        let got: Vec<(u16, u16, i16, bool, u16)> = d.iter().map(|p| (p.kind, p.weapon, p.rounds, p.hidden, p.lifetime)).collect();
        assert_eq!(got, vec![(kind::WEAPON, 0x1a, 25, false, 1800), (kind::AMMO, 0x1b, 4, true, 1800)]);
    }

    /// mp-drops: the match take id (`Pickup_Handler` 0x18e650:141-160): no `Upgrade_Weapon` in a
    /// match (6 stays the P99, 10 never becomes 0xC); a dual-capable character's second 10 is
    /// 0xD; any other character's 0xD is 10; then `Upgrade_MPWeapon`.
    #[test]
    fn the_match_take_id_skips_upgrade_weapon_and_swaps_the_second_smg() {
        let mut inv = Inventory::level_start(0x73, 34);
        assert_eq!(inv.take_id(6, None, 0), 2, "single player: UpgradedHandguns[0]");
        assert_eq!(inv.take_id(10, None, 1), 0xC, "single player, finished game: 10 → 0xC");
        assert_eq!(inv.take_id(6, Some(false), 1), 6, "a match keeps the P99 record");
        assert_eq!(inv.take_id(10, Some(false), 1), 10, "a match has no game-complete arm");
        assert_eq!(inv.take_id(10, Some(true), 0), 10, "dual, 10 not owned yet: the first SMG");
        inv.owned[10] = true;
        assert_eq!(inv.take_id(10, Some(true), 0), 0xd, "dual, 10 owned: the second SMG");
        assert_eq!(inv.take_id(10, Some(false), 0), 10, "not dual: 10 stays");
        assert_eq!(inv.take_id(0xd, Some(false), 0), 10, "not dual: 0xD becomes 10");
        assert_eq!(inv.take_id(0xd, Some(true), 0), 0xd, "dual: 0xD stays");
        assert_eq!(inv.take_id(8, Some(false), 0), 6, "then Upgrade_MPWeapon: 8 → UpgradedP99_MP[0]");
    }

    /// `Upgrade_Weapon` (0x1a8f30) with the live tables [L ee_start_05.bin 0x2bee08..]: id 6 → 2 with no
    /// upgrades; 10 → 0xC only with the game-complete byte GameState[0x52] set; 0x24 → 0x24 (slot 0)
    /// [M 0x1a8f30:18-22].
    #[test]
    fn pickup_ids_go_through_upgrade_weapon() {
        const Z: [u8; 9] = [0; 9];
        assert_eq!(Inventory::upgrade_weapon(6, &Z, 100), 2, "UpgradedHandguns[0] = 2 [L]");
        assert_eq!(Inventory::upgrade_weapon(0x24, &Z, 100), 0x24, "UpgradedSilencedSnipers[0] = 0x24 [L]");
        assert_eq!(Inventory::upgrade_weapon(0x1e, &Z, 100), 0x1e, "UpgradedSnipers[0] = 0x1e [L]");
        assert_eq!(Inventory::upgrade_weapon(10, &Z, 0), 10, "game not complete: 10 is not remapped [M]");
        assert_eq!(Inventory::upgrade_weapon(10, &Z, 1), 0xC, "game complete: 10 → 0xC [M]");
        assert_eq!(Inventory::upgrade_weapon(0x35, &Z, 100), 0x35, "other ids unchanged");
        // Sister: an upgrade level shifts the table (the shop path).
        assert_eq!(Inventory::upgrade_weapon(6, &[2, 0, 0, 0, 0, 0, 0, 0, 0], 100), 6, "UpgradedHandguns[2] = 6 [L]");
    }

    /// A kind-2 pickup is always taken: `Player_EquipKey` (0x1a97a0) sets `BLData+0x70C+id = 1` and
    /// `Pickup_Handler` case 2 never refuses [M 0x18e650:217-219].
    /// g029: each `Upgrade_Weapon` arm reads its OWN byte of the `Upgrades` row [M the jump table
    /// at 0x2fc9a0 and each arm's `lbu`, 0x1a8f5c-0x1a8ff8]: [0] handguns, [3] both sniper
    /// tables, [4] dart guns, [5] decryptors, [6] stunners, [7] lasers. The old port took one
    /// level for every table and always passed 0.
    #[test]
    fn each_upgrade_table_reads_its_own_row_byte() {
        let row = |k: usize, v: u8| { let mut r = [0u8; 9]; r[k] = v; r };
        assert_eq!(Inventory::upgrade_weapon(6, &row(0, 1), 0), 4, "handguns: row[0] = 1 → 4");
        assert_eq!(Inventory::upgrade_weapon(6, &row(0, 3), 0), 8, "handguns: row[0] = 3 → 8");
        assert_eq!(Inventory::upgrade_weapon(6, &row(3, 1), 0), 2, "sister: the sniper byte leaves the handgun alone");
        assert_eq!(Inventory::upgrade_weapon(0x1e, &row(3, 2), 0), 0x22, "snipers: row[3]");
        assert_eq!(Inventory::upgrade_weapon(0x24, &row(3, 1), 0), 0x26, "silenced snipers: row[3] too");
        assert_eq!(Inventory::upgrade_weapon(0x43, &row(4, 1), 0), 0x44, "dart guns: row[4]");
        assert_eq!(Inventory::upgrade_weapon(0x56, &row(5, 1), 0), 0x57, "decryptors: row[5]");
        assert_eq!(Inventory::upgrade_weapon(0x4a, &row(6, 1), 0), 0x4c, "stunners: row[6]");
        assert_eq!(Inventory::upgrade_weapon(0x4a, &row(7, 1), 0), 0x4a, "sister: the laser byte leaves the stunner alone");
        assert_eq!(Inventory::upgrade_weapon(0x4e, &row(7, 1), 0), 0x4f, "lasers: row[7]");
        assert_eq!(Inventory::upgrade_weapon(0x54, &row(2, 1), 0), 0x54, "0x54 keeps its id (its arm writes the zoom)");
        assert_eq!(Inventory::upgrade_ammo_id(0x1f, &row(3, 1), 0), 0x21, "the sniper ammo follows: Upgrade_Weapon(0x1e) + 1");
    }

    /// g029: a pickup take remaps through the inventory's live `Upgrades` row — with the stunner
    /// upgrade a 0x4a pickup lands on record 0x4c, with the handgun upgrade an id-6 ammo box
    /// credits weapon 4 [M Pickup_Handler 0x18e650:142-144 → Upgrade_Weapon 0x1a8f30].
    #[test]
    fn a_take_uses_the_inventory_upgrade_row() {
        let mut w = table();
        for (id, t, clip, fp) in [(0x4cusize, 20u8, 100u16, 0x0500_003eu32), (0x4a, 20, 100, 0x0500_003e), (4, 1, 7, 0x0500_00a9)] {
            let r = &mut w.records[id];
            r[0..2].copy_from_slice(&(id as u16).to_le_bytes());
            r[2..4].copy_from_slice(&(id as u16).to_le_bytes());
            r[0x90] = t;
            r[0x92..0x94].copy_from_slice(&clip.to_le_bytes());
            r[0xdc..0xe0].copy_from_slice(&fp.to_le_bytes());
        }
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]];
        let stunner = Pickup::create(&m, 0x4a, 100, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut armour = 0.0;
        let mut inv = Inventory::empty(0x73, 34);
        inv.upgrades[6] = 1;
        assert_eq!(inv.take(&w, &stunner, true, &mut armour, 0), Some(Taken::Weapon { weapon: 0x4a }));
        assert!(inv.owned[0x4c] && !inv.owned[0x4a], "the upgraded stunner record is the one owned");
        let mut plain = Inventory::empty(0x73, 34);
        plain.take(&w, &stunner, true, &mut armour, 0);
        assert!(plain.owned[0x4a] && !plain.owned[0x4c], "sister: no upgrade → record 0x4a");
    }

    #[test]
    fn a_key_is_always_taken_and_sets_its_flag() {
        let w = table();
        let mut inv = Inventory::level_start(0x73, 34);
        let p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 7, 0, kind::KEY, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut armour = 0.0;
        assert_eq!(inv.take(&w, &p, false, &mut armour, 1), Some(Taken::Key { id: 7 }), "never refused");
        assert!(inv.keys[7], "BLData+0x70C+7 = 1");
        assert!(!inv.keys[6], "sister: other keys untouched");
        // A second take of the same key still succeeds (no owned-check on keys).
        assert_eq!(inv.take(&w, &p, false, &mut armour, 1), Some(Taken::Key { id: 7 }));
    }

    /// Kind 3: refused while the armour is ≥ 50.0 (the pickup stays), else `BLData+0x8B0 = 50.0` hardcoded
    /// — the pickup's rounds are not read [M 0x18e650:220-225].
    #[test]
    fn armour_fills_to_50_and_refuses_when_full() {
        let w = table();
        let mut inv = Inventory::level_start(0x73, 34);
        let p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 6, 40, kind::ARMOUR, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut armour = 30.0;
        assert_eq!(inv.take(&w, &p, true, &mut armour, 1), Some(Taken::Armour));
        assert_eq!(armour, 50.0, "hard-set 50.0, not +rounds");
        // Full: refused → the pickup stays (None).
        assert_eq!(inv.take(&w, &p, true, &mut armour, 1), None, "≥ 50 refuses");
        assert_eq!(armour, 50.0);
    }


    /// `Player_IsBetterWeapon` (0x1a6eb0) over the live `BestWeapon` table [L 0x2bede0]: the P2K
    /// (base 2, rank 15) switches to the SG5 (0x16, rank 5) and to the AR (0x1a, rank 2); the
    /// rockets (0x2C/0x2E) are NOT in the table — no switch, whichever gun is held [M]; holding a
    /// gadget (base 0x4a-0x5e) blocks every switch [M the guard]; the same base never switches
    #[test]
    fn the_auto_switch_ranks_best_weapons_and_skips_gadgets_and_rockets() {
        let mut w = table();
        // The ranking compares BASES: every id the walk can see needs a record whose base is
        // itself (the disc's records are) or the zero records collapse onto base 0.
        for id in BEST_WEAPON { let id = id as usize; if id >= w.records.len() { continue; }
            w.records[id][0..2].copy_from_slice(&(id as u16).to_le_bytes());
            w.records[id][2..4].copy_from_slice(&(id as u16).to_le_bytes());
        }
        w.records[0x2c][0..2].copy_from_slice(&0x2cu16.to_le_bytes());
        w.records[0x2c][2..4].copy_from_slice(&0x2cu16.to_le_bytes());
        assert!(Inventory::is_better_weapon(&w, 2, 0x16), "SG5 rank 5 beats the P2K rank 15");
        assert!(Inventory::is_better_weapon(&w, 2, 0x1a), "the AR (rank 2) beats the P2K");
        assert!(!Inventory::is_better_weapon(&w, 0x16, 2), "sister: the P2K does not beat the SG5");
        assert!(!Inventory::is_better_weapon(&w, 2, 0x2c), "the rocket launcher is not in BestWeapon — no auto-switch");
        assert!(!Inventory::is_better_weapon(&w, 0x4a, 0x16), "holding a gadget blocks the switch");
        assert!(Inventory::is_better_weapon(&w, 2, 6), "the upgraded P2K (0x6) has its own BestWeapon slot (13 < 15) — it switches");
        assert!(!Inventory::is_better_weapon(&w, 2, 2), "sister: the same id never re-switches (15 < 15 is false)");
    }

    /// `Pickup_CreateFromSet` (0x18f1b0) with row 0 [M the byte-stride read; D PickupMatrix
    /// 0x2b9100]: set 11 → weapon 0x2c (the rocket launcher), kind 0, the BASE id,
    /// `clip_size·2` = 8 rounds; sets 7/8/9/10 → 0x6/0x1c/0x1e/0x18.
    #[test]
    fn set_kinds_resolve_through_the_pickup_matrix() {
        let mut w = table();
        w.records[0x2c][0..2].copy_from_slice(&0x2cu16.to_le_bytes());
        w.records[0x2c][2..4].copy_from_slice(&0x2cu16.to_le_bytes());
        w.records[0x2c][0x92..0x94].copy_from_slice(&4u16.to_le_bytes());
        let models = std::collections::HashMap::new();
        // The rocket's model is not in the test table map — extend it.
        let mut models = models;
        let rocket_model = w.model(0x2c as usize);
        models.insert(rocket_model, Model { centre: [0.0; 3], radius: 0.5 });
        // Row 0's rocket is column 4 = kind 11 (the byte-stride table; the old every-other read put
        // it at kind 9) [M 0x18f1b0:56].
        let p = Pickup::create_from_set([1.0, 2.0, 3.0], [0.0; 3], 11, &w, &models).expect("set 11 creates");
        assert_eq!((p.kind, p.weapon, p.rounds), (kind::WEAPON, 0x2c, 8), "the rocket set: kind 0, base id, clip·2");
        assert_eq!(p.model, rocket_model, "the WEAPON's glist, not the placement's object");
        assert_eq!((p.state, p.spin), (1, false), "rests where placed, no spin");
        assert_eq!((p.respawn, p.sound), (3, Some(SOUND)), "respawn 3 (30 s) and sound 0xF5 — the call's stack args");
        assert!(Pickup::create_from_set([0.0; 3], [0.0; 3], 12, &w, &models).is_none(), "sister: kind 12 is not a set");
    }

    /// audit-pickups: `Pickup_CreateFromSet` 0x18f1b0:49-62 — an AR (0x1A) set entry also makes
    /// the launcher's kind-1 pile (id `weapon_data[0x1B]+0`, one 0x1B clip, glist 0x020007C4, at
    /// +0.1 x / +0.1 z, at rest, respawn 3, no hide bit) [M + disasm 0x18f280-0x18f31c]. The
    /// State of the Art row (8) lists the AR in column 0 = kind 7 [D PickupMatrix]. Sisters: any
    /// other entry, row 0 (no AR), and a level without the pile's model create nothing.
    #[test]
    fn an_ar_set_pickup_brings_its_launcher_pile() {
        let mut w = table();
        for (id, clip) in [(0x1au16, 30u16), (0x1b, 6)] {
            let r = &mut w.records[id as usize];
            r[0..2].copy_from_slice(&id.to_le_bytes());
            r[2..4].copy_from_slice(&id.to_le_bytes());
            r[0x92..0x94].copy_from_slice(&clip.to_le_bytes());
        }
        let mut models = std::collections::HashMap::new();
        models.insert(0x0200_07c4u32, Model { centre: [0.0; 3], radius: 0.4 });
        let row = crate::mp::equip::PICKUP_MATRIX[8];
        assert_eq!(row[0], 0x1a, "the State of the Art row starts with the AR [D]");
        let p = Pickup::create_from_set_pile([1.0, 2.0, 3.0], [0.0; 3], 7, &row, &w, &models).expect("the AR set makes the pile");
        assert_eq!((p.kind, p.weapon, p.rounds, p.model), (kind::AMMO, 0x1b, 6, 0x0200_07c4), "kind 1, the launcher id, ONE clip, the pile glist");
        assert_eq!((p.m[3][0], p.m[3][1], p.m[3][2]), (1.1, 2.0, 3.1), "+0.1 on x and z only");
        assert_eq!((p.state, p.respawn, p.hidden, p.lifetime), (1, SET_RESPAWN, false, 0), "at rest, respawn 3, visible, no lifetime");
        assert!(Pickup::create_from_set_pile([0.0; 3], [0.0; 3], 8, &row, &w, &models).is_none(), "sister: column 1 (0x3B) is no AR");
        assert!(Pickup::create_from_set_pile([0.0; 3], [0.0; 3], 7, &PICKUP_MATRIX_ROW0, &w, &models).is_none(), "sister: row 0 lists no AR");
        assert!(Pickup::create_from_set_pile([0.0; 3], [0.0; 3], 7, &row, &w, &std::collections::HashMap::new()).is_none(), "sister: no pile glist on the level, no pickup");
    }

    /// audit-pickups: Professional Mode's one-gun rule (`Pickup_Handler` 0x18e650:167-205 [M]):
    /// taking a weapon the player lacks takes away the first owned record in 2..=0x47 other than
    /// the set's spawn base — clip and owned byte zeroed, carried rounds kept — once the equip
    /// succeeds. Sisters: Professional Mode off, single player, an owned weapon (the ammo path) and
    /// a refused equip take nothing away.
    #[test]
    fn professional_mode_takes_the_old_gun_away() {
        let w = table();
        let p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 0x16, 30, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
        // Spawn base 6 (the Normal row's P99): the P2K (2) is the first owned non-spawn record.
        let mut inv = Inventory::level_start(0x73, 34);
        let carried = inv.carried[1];
        let mut armour = 0.0;
        let (t, victim) = inv.take_pro(&w, &p, true, &mut armour, 0, Some(false), Some(6));
        assert_eq!(t, Some(Taken::Weapon { weapon: 0x16 }));
        assert_eq!(victim, Some(2), "the P2K goes");
        assert_eq!((inv.owned[2], inv.clip[2], inv.carried[1]), (false, 0, carried), "owned + clip zeroed, carried kept");
        assert!(inv.owned[0x16], "the new gun is carried");
        assert!(inv.owned[0x4a] && inv.owned[0x4e], "gadgets above 0x47 are never taken");
        // The spawn weapon itself is skipped: with spawn base 2 the kit has no other record in range.
        let mut inv = Inventory::level_start(0x73, 34);
        let (_, victim) = inv.take_pro(&w, &p, true, &mut armour, 0, Some(false), Some(2));
        assert_eq!(victim, None, "spawn base 2: nothing else in 2..=0x47 is owned");
        assert!(inv.owned[2], "the spawn weapon stays");
        // Sisters.
        let mut inv = Inventory::level_start(0x73, 34);
        assert_eq!(inv.take_pro(&w, &p, true, &mut armour, 0, Some(false), None).1, None, "Professional Mode off");
        assert!(inv.owned[2]);
        let mut inv = Inventory::level_start(0x73, 34);
        assert_eq!(inv.take_pro(&w, &p, true, &mut armour, 0, None, Some(6)).1, None, "single player never reads it");
        assert!(inv.owned[2]);
        let mut inv = Inventory::level_start(0x73, 34);
        assert_eq!(inv.take_pro(&w, &p, false, &mut armour, 0, Some(false), Some(6)), (None, None), "refused equip: nothing taken away");
        assert!(inv.owned[2]);
        let p2 = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 2, 5, kind::WEAPON, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut inv = Inventory::level_start(0x73, 34);
        assert_eq!(inv.take_pro(&w, &p2, true, &mut armour, 0, Some(false), Some(6)).1, None, "an owned gun is ammo: nothing taken away");
    }

    /// The respawn tail [M 0x18e650:338-348 + 0x18e148:182-189]: respawn 60 hides while
    /// `elapsed <= 60·60·10` — the restore lands on elapsed == limit+1 (the port used to
    /// restore on elapsed == limit, one tick early); 0xFFFF never hides; 0 deletes (the
    /// caller's `gone`).
    #[test]
    fn respawn_hides_for_frame_rate_times_respawn_times_ten() {
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]];
        let mut p = Pickup { kind: 3, weapon: 0x47, rounds: 50, model: 0, bounds: Model { centre: [0.0; 3], radius: 0.5 }, m, start: [0.0; 3], vel: [0.0; 3], state: 1, lifetime: 0, switch_channel: 0, sound: None, hidden: false, gone: false, from: None, obj: None, respawn: 60, respawn_ticks: 0, spin: false,
            label: 0,
        };
        p.hidden = true; p.state = 2; p.respawn_ticks = 60 * 60 * 10 + 1;
        for _ in 0..(60 * 60 * 10) { p.respawn_wait(); }
        assert!(p.hidden && p.state == 2, "still hidden at elapsed == limit [M 0x18e148:183-185]");
        p.respawn_wait();
        assert!(!p.hidden && p.state == 1, "restored on the tick after the limit");
        // Sister: the forever respawn (0xFFFF) never enters the wait in the first place — the
        // caller leaves it visible (`match p.respawn { 0xFFFF => {} }`, drone.rs).
    }

    /// The take ray's ORIGIN is the caller's third argument — `Pickup_Update` passes the player's
    /// world-sphere centre (`obj+0x80`), not his feet position [M 0x18e148:212-214]. A low shelf between
    /// the two: a ray from the sphere centre clears it, a ray from the feet does not — the origin decides
    /// the take, which is the port's second-Raptor divergence (port-check §1).
    #[test]
    fn the_take_ray_origin_decides_the_take() {
        let q = |a: V3, b: V3, c: V3, d: V3| [[a, b, c], [a, c, d]];
        let mut t = Vec::new();
        // Floors wound with the stored plane normal UP (the disc's convention — 7,246 up / 0 down;
        // `Intersect_RayGeom` 0x10a8c8 skips dot(n,dir) >= 0, so down-rays need up-wound floors).
        t.extend(q([-9.0, 0.0, -9.0], [-9.0, 0.0, 9.0], [9.0, 0.0, 9.0], [9.0, 0.0, -9.0]));
        // A 0.5-high wall at z = 0 between the player (z = −0.6) and the pickup (z = +0.7).
        t.extend(q([-9.0, 0.0, 0.0], [-9.0, 0.5, 0.0], [9.0, 0.5, 0.0], [9.0, 0.0, 0.0]));
        let w = CollisionWorld::from_triangles(t);
        // centre y 0.05: the pickup rests with its sphere centre 0.05 above the floor (as the live pickups
        // do) — a centre exactly ON the floor plane would end the take ray on the floor triangle.
        let mut p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.7, 1.0]], 2, 5, kind::WEAPON, 0, Model { centre: [0.0, 0.05, 0.0], radius: 0.5 });
        let mut ticks = 0;
        while p.state == 0 && ticks < 600 { p.fall(&w); ticks += 1; }
        assert_eq!(p.state, 1);
        // The player's position is within radius + 1.1; only the LOS origin differs. The ray to the resting
        // centre (0, 0.05, 0.7) crosses the wall plane at 46% of its length: an origin at y 0.6 passes under
        // the wall top (y 0.35 there), one at y 1.2 clears it (y 0.67).
        let pos = [0.0, 0.0, -0.6];
        let c = p.centre();
        assert!((c[2] - 0.7).abs() < 1e-4 && (c[1] - 0.05).abs() < 1e-4, "resting |centre y| above the floor: {:?}", c);
        assert!(p.touches(&w, None, pos, [0.0, 1.2, -0.6]), "ray from above the wall top: taken");
        assert!(!p.touches(&w, None, pos, [0.0, 0.6, -0.6]), "sister: ray from below the wall top is blocked");
    }

    #[test]
    fn a_dropped_gun_falls_to_the_floor_and_rests() {
        let floor = CollisionWorld::from_triangles(vec![
            [[-5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [5.0, 0.0, -5.0]], [[-5.0, 0.0, -5.0], [-5.0, 0.0, 5.0], [5.0, 0.0, 5.0]],
        ]);
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.5, 1.2, 0.5, 1.0]];
        let mut p = Pickup::create(&m, 0x16, 12, kind::WEAPON, 0, Model { centre: [0.0, 0.05, 0.3], radius: 0.4 });
        assert!((p.m[3][1] - (1.2 - 0.35)).abs() < 1e-6, "lowered by radius − |centre y|");
        let mut ticks = 0;
        while p.state == 0 && ticks < 600 { p.fall(&floor); ticks += 1; }
        assert_eq!(p.state, 1);
        assert!((p.centre()[1] - 0.05).abs() < 1e-5, "the sphere centre rests |centre y| above the floor: {:?}", p.centre());
        // 0.85 units at 9.8 / 3600 per tick²: ⌈√(2 · 0.85 · 3600 / 9.8)⌉ ≈ 25 ticks.
        assert!((24..=27).contains(&ticks), "{ticks}");
        assert!(p.touches(&floor, None, [0.5, 0.0, 1.5], [0.5, 1.0, 1.5]));
        assert!(!p.touches(&floor, None, [0.5, 0.0, 3.0], [0.5, 1.0, 3.0]), "1.1 + radius away");
    }

    /// The take ray's end band absorbs the PORT's rest noise: a drop whose resting centre sits a
    /// float-noise sliver INSIDE the floor plane still takes. This pins the port's own band (the 1e-3
    /// in `touches`) — a port choice, NOT a game rule [S] unverified: the game's take-ray triangle
    /// test `Intersect_RayGeom` 0x10a8c8 is exact — t ∈ [0, 1.0] [M 0x10a8c8:171-172], a candidate
    /// needs t < best with best initialised 1.0 [M 0x10a8c8:95,135,180], the edge tests carry no
    /// epsilon [M 0x10a8c8:220-244] — its only end tolerance is that an exact t == 1.0 contact does
    /// not block, and its rest never sinks the centre (ground-hit point + normal·(−|centre y|) +
    /// model centre [M 0x18e148:150-173]). The port's float rest can land the centre deeper
    /// (batch-1022l measured one >1e-4 deep — the old 1e-4 band refused it). Sister (can fail): the
    /// same geometry 5e-3 inside the plane — beyond the band, a genuine short hit, refused.
    #[test]
    fn the_take_end_band_absorbs_the_rest_noise() {
        let floor = CollisionWorld::from_triangles(vec![
            [[-5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [5.0, 0.0, -5.0]], [[-5.0, 0.0, -5.0], [-5.0, 0.0, 5.0], [5.0, 0.0, 5.0]],
        ]);
        // A pickup whose model centre y is 0 (the Raptor's own glist: [L probe bounds centre
        // (0.0002, −0.0000, 0.0000)]) rests with its sphere centre exactly ON the floor; sunk 5e-4 the
        // take ray (body ~1 unit above) crosses the plane just short of its end (1 − t ≈ 5e-4 over a
        // ~1-unit span).
        let mut p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.5, 1.2, 0.5, 1.0]], 2, 5, kind::WEAPON, 0, Model { centre: [0.0, 0.0, 0.0], radius: 0.5 });
        let mut ticks = 0;
        while p.state == 0 && ticks < 600 { p.fall(&floor); ticks += 1; }
        assert_eq!(p.state, 1);
        assert!(p.centre()[1].abs() < 1e-5, "the sphere centre rests on the floor: {:?}", p.centre());
        p.m[3][1] -= 5e-4; // the float-noise rest: the centre sinks 0.5 mm into the floor
        let c = p.centre();
        assert!(c[1] < 0.0 && c[1] > -1e-3, "the centre sits a noise sliver inside the plane: {:?}", c);
        assert!(p.touches(&floor, None, [0.5, 0.0, 1.5], [0.5, 1.0, 1.5]), "the resting floor's own contact is not cover");
        // Sister: 5e-3 inside the plane is a real short hit (1 − t ≈ 5e-3 > the band) — refused.
        p.m[3][1] -= 5e-3;
        assert!(!p.touches(&floor, None, [0.5, 0.0, 1.5], [0.5, 1.0, 1.5]), "a hit genuinely short of the end still blocks");
    }

    /// The ammo path's id is the COMPOSITION `upgrade_ammo_id(upgrade_weapon(raw))` [M 0x18e650:142-144
    /// `uVar5 = Upgrade_Weapon(raw)` passed to `Player_EquipAmmo` for the owned kind-0 arm and kind 1;
    /// 0x1a8d18:11-19 the internal 0x1f/0x25 remap]. The id-6 ammo boxes (07000001/07000005 [D the
    /// placements]) credit weapon_data[2]'s pool — ammo type 1, cap 70 [L weapon_data record 6: ammo
    /// type 2] — not type 2. The message's name stays the RAW id's type (a game quirk, scene.rs's side).
    #[test]
    fn the_id_6_ammo_boxes_credit_the_p2k_pool_through_upgrade_weapon() {
        const Z: [u8; 9] = [0; 9];
        let w = table();
        let mut inv = Inventory::level_start(0x73, 34);
        // The composition targets record 2's pool (the disc: weapon 6 is ammo type 2 [L],
        // weapon 2 type 1 — the live NF_ISO test pins those; here the synthetic table's
        // record 2 is type 1 and the cap-70 pool).
        assert_eq!(Inventory::upgrade_ammo_id(Inventory::upgrade_weapon(6, &Z, 1), &Z, 1), 2, "Upgrade_Weapon(6) = 2 [L UpgradedHandguns[0]], EquipAmmo's remap is the identity on 2");
        let p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 6, 20, kind::AMMO, 0, Model { centre: [0.0; 3], radius: 0.5 });
        let mut armour = 0.0;
        let taken = inv.take(&w, &p, true, &mut armour, 1).expect("the box is taken");
        assert_eq!(taken, Taken::Ammo { weapon: 6, rounds: 20 });
        assert_eq!(inv.carried[1], 41 + 20, "the rounds land in the P2K's type-1 pool (Upgrade_Weapon(6) = 2 [L UpgradedHandguns[0]])");
        assert_eq!(inv.carried[2], 0, "sister: the type-2 pool stays untouched");
        // The cap is type 1's 70: 70 carried refuses the next box (Player_EquipAmmo's guard [M 0x1a8d18]).
        inv.carried[1] = 70;
        assert_eq!(inv.take(&w, &p, true, &mut armour, 1), None, "at the type-1 cap the box is refused");
        // The composition is the identity for ids outside the tables.
        assert_eq!(Inventory::upgrade_ammo_id(Inventory::upgrade_weapon(0x18, &Z, 1), &Z, 1), 0x18);
        assert_eq!(Inventory::upgrade_ammo_id(Inventory::upgrade_weapon(0x1f, &Z, 1), &Z, 1), 0x1f, "0x1f: Upgrade_Weapon(0x1e) = SNIPERS[0] = 0x1e, +1 = 0x1f — the identity at slot 0 (it bites only with the shop upgrade [L 0x2bee28])");
    }

    /// `Pickup_Create`'s rounds override [M 0x18dda0: `GameState+0x12 == 0x7000008 && id == 0x2c →
    /// rounds = 4`]: the vault's rocket pickups carry 4 (cap 14 = 4 [L ammo_data]), not the
    /// placement's 5 [D the 07000008 census] — the HUD shows 4/4, not 4/5.
    #[test]
    fn the_vault_rocket_pickup_carries_four_rounds() {
        assert_eq!(Pickup::create_rounds_override(0x0700_0008, 0x2c, 5), 4, "07000008's 0x2c → 4");
        assert_eq!(Pickup::create_rounds_override(0x0700_0008, 0x2e, 5), 5, "sister: 0x2e is not overridden");
        assert_eq!(Pickup::create_rounds_override(0x0700_0002, 0x2c, 5), 5, "sister: other levels are not overridden");
    }

    /// The kind-4 label rides the pickup (`+0x34`, the placement's param 6) and comes back in the
    /// `Taken::Label` [M 0x18e650 case 4: `if (+0x34 != 0) Txt_BindLabel(+0x34)` → the shared
    /// `Text_AddMsg`]. 0700000b's id-0x47 item carries 0x2000036 [D the placement params]; a label
    /// of 0 (the 07000008 briefcase) binds nothing (the caller shows no message).
    #[test]
    fn the_kind_4_label_rides_the_take() {
        let w = table();
        let mut inv = Inventory::level_start(0x73, 34);
        let mut p = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 0x47, 0, kind::LABEL, 0, Model { centre: [0.0; 3], radius: 0.5 });
        p.label = 0x2000036;
        let mut armour = 0.0;
        assert_eq!(inv.take(&w, &p, false, &mut armour, 1), Some(Taken::Label { label: 0x2000036 }));
        let p0 = Pickup::create(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0; 4]], 0, 0, kind::LABEL, 0, Model { centre: [0.0; 3], radius: 0.5 });
        assert_eq!(inv.take(&w, &p0, false, &mut armour, 1), Some(Taken::Label { label: 0 }), "sister: label 0 rides too (no message at the caller)");
    }
}
