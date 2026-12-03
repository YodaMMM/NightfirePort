//! The sky's timed parts (GAPS G-019): the lightning state machine and the 0x0700001B rotating sky.
//!
//! Everything here is `View_DrawSky` (0x1e5ad0) and its helpers, ported operation by operation:
//! - the per-slot lightning timers [M 0x1e5ad0:92-158, 0x1e79a0 View_AddSkyObj];
//! - `RotMatrix` [M 0x1e2368], `Concat` [M 0x1e4a90], `ApplyMatrixLVI` [M 0x1e4960],
//!   `Vec_Spherical_2_Cartesian` [M 0x1e3948];
//! - the 0x0700001B rotation block [M 0x1e5ad0:186-198] (`rotatosky.168` at 0x30d878).
//!
//! The render-side consumers live in nf-view (`scene.rs` sky part / `gpu.rs` sky pipeline); this module owns
//! the state and the arithmetic so it can be tested headless. Rounding: the EE FPU chop
//! (`nf_formats::ps2float`), like `trig.rs`. Trig: the game's `PS2Sinf` (`trig::sinf`, bit-exact).
//!
//! Frame wiring (from `Game_Draw` 0x1e6f50): `View_DrawSky(viewer, 1)` runs before the world list and
//! `View_DrawSky(viewer, 0)` after `psiPostSolid` — the argument is the slot's sky-group id, which is
//! placement parameter 4 [M 0x1d04f0 case 0x2a: the level param area +0x2c.. holds the placement's
//! parameter words, so param 0 = slot, 1 = flash variant, 2 = the lightning interval parameter,
//! 3 = the flash length, 4 = the sky group]. Each call ticks only the slots whose sky id matches, in slot
//! order; `Sky::tick_group` reproduces that.

use crate::drone::Rng;
use crate::trig::sinf;
use nf_formats::ps2float::{add_noguard, mul};

/// `FRAME_RATE` [L 0x30d0d0 = 60.0f in work/ee_start_05.bin].
pub const FRAME_RATE: f32 = 60.0;
/// `FRAME_RATE` on the frame that builds the level: 30, because that frame runs with a frame skip of 2
/// [M main 0x109080:92-99, GS_SetRefreshRate 0x17d2b8]. `View_AddSkyObj` runs there, so the stored
/// lightning interval is param 2 x 30 [L work/ee_start_0700000a.bin: slot 3 +0x40 = 720 for param 24].
pub const LOAD_FRAME_RATE: f32 = 30.0;
/// The sky-slot count of the `View_DrawSky` loop (`uVar12 < 0x15`) [M 0x1e5ad0:224].
pub const MAX_SLOTS: usize = 0x15;
/// `0.00069444446` — the rotating sky's per-count angle [M 0x1e5ad0:192].
const ROTATOSKY_ANGLE: f32 = 0.00069444446;

/// One `GfxList` sky slot. The game keeps the draw handles at `slot*0x40` and the lightning state at
/// `slot*0x40+0x40` [M 0x1e79a0]; here they are one record. `View_AddSkyObj` [M 0x1e79a0] fills it from a
/// type-0x2A placement: param 0 → slot index, param 1 → flash-variant flag (which selects +0x14/+0x1c and
/// enables the timers), param 2 → `interval` (× the load frame's `FRAME_RATE` 30, truncated to short), param 3 → `flash_len`,
/// param 4 → `skyid`. `View_AddSkyObj` also zeroes `flash`/`dark`/`thunder` and sets the object's flag 0x10.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkySlot {
    /// +0x10: the normal variant's glist (param_2 when not a flash placement).
    pub glist: u32,
    /// +0x14: the flash variant's glist (param_2 of the flash placement).
    pub flash_glist: u32,
    /// +0x18: the normal variant's object.
    pub obj: u32,
    /// +0x1c: the flash variant's object.
    pub flash_obj: u32,
    /// +0x20: the glist-path translation (placement translation).
    pub translation: [f32; 3],
    /// +0x30: the glist-path Euler angles (RotMatrix input, radians).
    pub rotation: [f32; 3],
    /// +0x40: placement param 2 × the load frame's `FRAME_RATE` (30) — the `Rand_Rand` argument for the next dark interval.
    pub interval: u16,
    /// +0x42: placement param 3 — the flash length in ticks.
    pub flash_len: i16,
    /// +0x44: flash countdown (> 0 = flashing this tick).
    pub flash: i16,
    /// +0x46: dark countdown (reaching 0 starts the next flash; 0 with a flash variant = flash at once).
    pub dark: u16,
    /// +0x48: thunder countdown (the sound fires when it reaches 0).
    pub thunder: i16,
    /// +0x4a: the sky group this slot draws in (`View_DrawSky`'s argument).
    pub skyid: u8,
    /// The drawn variant's glist flags word (`celglist+0x44`): bit 0x2 = viewer-centred, bit 0x8 = the
    /// camera-rotation path that skips the slot rotation and the 0x0700001B spin [M 0x1e5ad0:182-206].
    pub flags: u32,
}

impl SkySlot {
    /// `View_AddSkyObj` [M 0x1e79a0:26-36]: the interval parameter scaled by the frame rate (30 on the
    /// level-build frame, `LOAD_FRAME_RATE`), truncated to short, and the timers cleared. `flash_variant` selects which draw handles the placement fills.
    pub fn from_placement(slot: usize, skyid: u8, flash_variant: bool, interval_param: u16, flash_len: u16,
                          glist: u32, obj: u32, translation: [f32; 3], rotation: [f32; 3]) -> SkySlot {
        let interval = mul(interval_param as f32, LOAD_FRAME_RATE) as i16;
        let _ = slot; // the slot index only selects the game's array position
        SkySlot {
            glist: if flash_variant { 0 } else { glist },
            flash_glist: if flash_variant { glist } else { 0 },
            obj: if flash_variant { 0 } else { obj },
            flash_obj: if flash_variant { obj } else { 0 },
            translation,
            rotation,
            interval: if flash_variant { interval as u16 } else { 0 },
            flash_len: if flash_variant { flash_len as i16 } else { 0 },
            flash: 0,
            dark: 0,
            thunder: 0,
            skyid,
            flags: 0,
            ..Default::default()
        }
    }
}

/// The thunder sound event (`Sound_Play(100.0f, id, 0, 0)` [M 0x1e5ad0:104-107]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThunderSound {
    /// Id 0x5d: `LightningType == 0`.
    Normal,
    /// Id 0x5e: `LightningType == 1` (the reflicker roll).
    Reflicker,
}

impl ThunderSound {
    /// The bank id the game plays [M 0x1e5ad0:104-107].
    pub fn id(self) -> u32 { match self { ThunderSound::Normal => 0x5d, ThunderSound::Reflicker => 0x5e } }
}

/// What one slot tick decided (the renderer draws the normal variant when `drew_flash` is false).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotTick {
    /// The flash variant was drawn this tick (the glist path when `flash_glist != 0`, else the object path).
    pub drew_flash: bool,
    /// The thunder sound fired this tick.
    pub thunder: Option<ThunderSound>,
    /// `SuperHappyLightningFlag` was raised (the lightning bolts draw; `Lightning_Update` 0x18cf68).
    pub super_happy: bool,
    /// How many `Rand_Rand` draws this tick consumed (0, 1 or 2) — pins the game's RNG order.
    pub rng_draws: u32,
}

/// The three globals of the lightning block: `LightningType` [L 0x30d0b9], `Reflicker`,
/// `SuperHappyLightningFlag` [L 0x30d0b8]. `SuperHappyLightningFlag` is cleared at the top of every
/// `View_DrawSky` call [M 0x1e5ad0:93] and raised during flash ticks of reflicker-type lightning.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightningGlobals {
    pub lightning_type: u8,
    pub reflicker: bool,
    pub super_happy: bool,
}

impl LightningGlobals {
    /// The per-call clear of `SuperHappyLightningFlag` [M 0x1e5ad0:93].
    pub fn begin_draw_call(&mut self) { self.super_happy = false; }
}

/// The lightning arithmetic of one slot, one `View_DrawSky` tick [M 0x1e5ad0:100-158]. Call order per frame:
/// `begin_draw_call`, then the group's slots in slot order. The RNG consumes at most two `Rand_Rand` draws:
/// a flashing tick rolls `Rand_Rand(100)`; a flash-start tick rolls `Rand_Rand(interval)` then
/// `Rand_Rand(100)` (and on the non-reflicker branch `Rand_Rand(120)`).
pub fn tick_slot(slot: &mut SkySlot, g: &mut LightningGlobals, rng: &mut Rng) -> SlotTick {
    let mut out = SlotTick::default();
    // The thunder countdown runs every tick [M 0x1e5ad0:100-109]: decrement while positive; the sound
    // fires on the tick the timer leaves 1.
    let t = slot.thunder;
    if t > 0 {
        slot.thunder = t - 1;
        if t == 1 {
            out.thunder = Some(if g.lightning_type == 1 { ThunderSound::Reflicker } else { ThunderSound::Normal });
        }
    }
    if slot.flash < 1 {
        // The dark path [M 0x1e5ad0:110-146]. Without a flash variant the timers never run at all
        // (the jump to LAB_001e5d6c): no draws, no sound scheduling.
        if slot.flash_glist == 0 && slot.flash_obj == 0 {
            return out;
        }
        g.reflicker = false;
        let s = slot.dark;
        slot.dark = s.wrapping_sub(1);
        // `(int)((uint)(ushort)(sVar1 - 1U) << 0x10) < 1` — as i32 this is negative when the u16's top bit
        // is set, so a fresh 0 timer (wrap to 0xffff) starts a flash on the slot's first tick, like 1.
        let d16 = s.wrapping_sub(1) as u16;
        if d16 == 0 || d16 & 0x8000 != 0 {
            slot.flash = slot.flash_len;
            // Rand_Rand(interval) — the next dark interval [M 0x1e5ad0:124-125].
            slot.dark = rng.rand(slot.interval as u32) as u16;
            out.rng_draws += 1;
            // Rand_Rand(100) — the reflicker roll [M 0x1e5ad0:126-143].
            let roll = rng.rand(100);
            out.rng_draws += 1;
            if roll < 0x33 {
                g.reflicker = true;
                slot.thunder = mul(FRAME_RATE, 0.16666667f32) as i16;
                g.lightning_type = 1;
            } else {
                g.lightning_type = 0;
                // Rand_Rand(2 × FRAME_RATE), + FRAME_RATE × 0.5 [M 0x1e5ad0:134-142].
                let n = rng.rand((FRAME_RATE + FRAME_RATE) as u32);
                out.rng_draws += 1;
                slot.thunder = add_noguard(n as f32, mul(FRAME_RATE, 0.5), true) as i16;
            }
            out.drew_flash = true; // iVar11 = iVar2: the flash variant draws on the start tick
        }
    } else {
        // The flash path [M 0x1e5ad0:148-157]: decrement, then the ~50 % flicker roll.
        slot.flash -= 1;
        let roll = rng.rand(100);
        out.rng_draws += 1;
        if roll > 0x32 {
            out.drew_flash = true;
            if g.lightning_type == 1 {
                g.super_happy = true;
            }
        }
    }
    out
}

/// `rotatosky.168` [L 0x30d878 = 0 in every snapshot] and the rotation block [M 0x1e5ad0:186-198].
/// Only level 0x0700001B runs it; the counter advances once per slot pass that reaches the block
/// (both of 0700001b's slots have glist flags 0x222, so two passes per frame), and only while the
/// game is not paused (`GameState[0x50] == 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RotatingSky {
    pub count: u32,
}

impl RotatingSky {
    /// One slot pass: returns the spin angle in radians (`(float)count × 0.00069444446`), or `None` on
    /// other levels. The increment happens before the read [M 0x1e5ad0:189-192].
    pub fn slot_pass(&mut self, level: u32, paused: bool) -> Option<f32> {
        if level != 0x0700_001b {
            return None;
        }
        if !paused {
            self.count = self.count.wrapping_add(1);
        }
        Some(mul(self.count as f32, ROTATOSKY_ANGLE))
    }
}

/// The 0x0700001B sun-vector arguments, recomputed every slot pass [M 0x1e5ad0:187]: radius 1000.0 and
/// the two f32 literals `0x409f2c8e` / `0xbf29c920` kept at their exact bits. `Env_Create` 0x17b968 fills
/// the same vector from the level's +0x54/+0x58 degree parameters at load; the sky block overwrites it
/// every frame with these hardcoded angles and the rotated matrix applied.
pub const ROTATING_SKY_SUN_ARGS: (f32, f32, f32) =
    (1000.0, f32::from_bits(0x409f_2c8e), f32::from_bits(0xbf29_c920));

/// `Vec_Spherical_2_Cartesian(r, theta, phi)` [M 0x1e3948]: `PS2Sinf2` is the game's sinf; the two
/// arguments are `(θ + π/2, θ)` and `(φ + π/2, φ)`.
pub fn spherical_2_cartesian(r: f32, theta: f32, phi: f32) -> [f32; 3] {
    let ct = sinf(add(theta, HALF_PI)); // fStack_50
    let st = sinf(theta);               // fStack_4c
    let cp = sinf(add(phi, HALF_PI));   // fStack_48
    let sp = sinf(phi);                 // fStack_44
    [mul(mul(r, st), cp), mul(r, sp), mul(mul(r, ct), cp)]
}

const HALF_PI: f32 = f32::from_bits(0x3fc9_0fdb);

fn add(a: f32, b: f32) -> f32 { add_noguard(a, b, true) }

/// `RotMatrix(angles)` [M 0x1e2368]: the game's Euler rotation matrix, `PS2Sinf3` = the game's sinf per
/// argument. Row-major rows `[0..3] [4..7] [8..11]`, entry 4k+i as in the decompile.
/// The rotation rows are also `RotTransMatrix` 0x1e2478's (`View_DrawObjectGlist` 0x1e6780:54
/// builds the object draw matrix with it — the same ten rotation entries via the same
/// π/2-offset sinf pair; 0x1e2478 additionally copies the translation into out[12..14], the
/// port passes translations separately) [M].
///
/// The Euler family's single/double-axis members are the same formula with rows masked, each
/// cited at its port site: `RotMatrixY(angle, m)` 0x1e4718 (m = [[c,0,−s],[0,1,0],[s,0,c]] via
/// `PS2Sinf2(a+π/2, a)` — the port builds that exact matrix for the aim yaw,
/// `drone.rs`'s `rot_y` in `object_pose_inner`, with `trig::sinf`/`cosf` lanes) and
/// `RotMatrixZ(angle, m)` 0x1e4798 (callers `GT_Update` 0x180498, `Bullet_update` 0x12e7b0,
/// `Car_Update` 0x1307d8, `Draw_MuzzleFlash` 0x1a3fe0, `Player_PositionCamera` 0x18f5d8,
/// `Player_PositionGun` 0x1a3b40, `RotMatrixZYX` 0x1e25a8, `View_DrawCelGlist` 0x1e6538)
/// and `RotMatrixXY(x, y, m)` 0x1e4818 (its only caller `Car_SetBits` 0x130060 — the car
/// frame's pitch/yaw; the port's car matrix composition is the deferred `Car_Update` work,
/// `car.rs` module doc) reduce to `RotMatrix`'s rows; the port composes them through this
/// `rot_matrix`/`concat` pair [M 001e4718/001e4798/001e4818 decomp].
pub fn rot_matrix(v: [f32; 3]) -> [f32; 12] {
    let cx = sinf(add(v[0], HALF_PI)); // fStack_60
    let sx = sinf(v[0]);               // fStack_5c
    let cy = sinf(add(v[1], HALF_PI)); // fStack_58
    let cz = sinf(add(v[2], HALF_PI)); // fStack_54
    let sz = sinf(v[2]);               // fStack_50
    let sy = sinf(v[1]);               // afStack_4c[0]
    let mut m = [0.0f32; 12];
    m[0] = mul(cy, cz);
    m[1] = add(mul(mul(sx, sy), cz), mul(cx, sz));
    m[2] = add(mul(mul(cx, -sy), cz), mul(sx, sz));
    m[4] = mul(cy, -sz);
    m[5] = add(mul(cx, cz), -mul(mul(sx, sy), sz));
    m[6] = add(mul(sx, cz), -mul(mul(cx, -sy), sz));
    m[8] = sy;
    m[9] = mul(-sx, cy);
    m[10] = mul(cx, cy);
    m
}

/// `Concat(a, b)` [M 0x1e4a90]: `b = a · b` on the rotation rows (translation rows add —
/// the game's per-row add is `auxVec_Add` 0x1e4f10 [M 0x1e4a90:49]; the sky keeps them zero —
/// `Mat_CopyRot` copies a rotation-only matrix).
///
/// The gameplay paths' scalar 3×3 composition — the same `b = a·b` / `out = a·b` products the
/// EE FPU runs — is cited here because this `concat` and `nf_formats::anim::mul` are the port's
/// only matrix composers: `MulMatrix0(a, b, out)` 0x1e2820 (`out = a·b`; callers `Car_Update`
/// 0x1307d8, `Draw_MuzzleFlash` 0x1a3fe0, `Bullet_DoTrails` 0x12d890, `Bullet_update`
/// 0x12e7b0, `Camera_SetToPlayer` 0x1bc048), `MulMatrix2(a, m)` 0x1e26b0 (`m = a·m` in place;
/// caller `DroneWeap_ThrowGrenade` 0x179558) and `RotTransMat(rot, m)` 0x1e29d8 (`m = rot·m`
/// then translation += rot's; callers `RotTransMatrix` 0x1e2478, `View_RotTransMatrix`
/// 0x1e5168, `Control_GetObjMatrix` 0x134210, `control_create_object` 0x1344e0, the camera
/// suite `camera_freechase`/`camera_snake`/`Camera_ApplySwing`/`Camera_Enable`, and
/// `AnimGetBoneWorldTrans2` 0x1c32e0) [M 001e2820/001e26b0/001e29d8 decomp].
pub fn concat(a: &[f32; 12], b: &mut [f32; 12]) {
    let mut out = [0.0f32; 12];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 4 + c] = add(add(mul(a[r * 4], b[c]), mul(a[r * 4 + 1], b[4 + c])), mul(a[r * 4 + 2], b[8 + c]));
        }
    }
    *b = out;
}

/// `ApplyMatrixLVI(m, v)` [M 0x1e4960]: `v = m · v` with the decompile's index pattern.
/// Identical rotation-only body to `ApplyMatrixLV` 0x1e48c8 (the out-of-place form —
/// `NDrone2_DealWithObjHit` 0x13fff0, `DroneAnim_PreTransCallback` 0x13b490 and
/// `DroneWeap_DoBulletAccuracy` 0x179740 are its callers [M]).
pub fn apply_matrix_lvi(m: &[f32; 12], v: &mut [f32; 3]) {
    let (x, y, z) = (v[0], v[1], v[2]);
    v[0] = add(add(mul(m[0], x), mul(m[4], y)), mul(m[8], z));
    v[1] = add(add(mul(m[1], x), mul(m[5], y)), mul(m[9], z));
    v[2] = add(add(mul(m[2], x), mul(m[6], y)), mul(m[10], z));
}

/// The full 0x0700001B slot-pass matrix [M 0x1e5ad0:182-196]: `Mat_CopyRot` of the global at 0x2d6230,
/// the slot's own Euler rotation, then the spin — `spin · slot · base`. 0x2d6230 is
/// `CONSTANT_MAT_IDENT` [symtab work/action-symtab.tsv: 0x2d6230 size 64], so in the game `base` is
/// the identity: the glist path's sky matrix (and the 1b sun vector) never reads the camera. Only the
/// flags-bit-0x8 path copies the viewer's rotation (`viewer+0x1a0` [M :200]).
pub fn rotating_sky_matrix(cam_rot: &[f32; 12], slot_rotation: [f32; 3], spin: f32) -> [f32; 12] {
    let mut m = *cam_rot;
    let slot = rot_matrix(slot_rotation);
    concat(&slot, &mut m);
    let spin_m = rot_matrix([spin, 0.0, 0.0]);
    concat(&spin_m, &mut m);
    m
}

/// `CONSTANT_MAT_IDENT` (0x2d6230 [symtab]), the base `View_DrawSky` copies on the glist path.
pub const MAT_IDENT: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The `SunVector` (0x2d88a0 [symtab]) one 0x0700001B slot pass leaves [M 0x1e5ad0:186-196]:
/// `Vec_Spherical_2_Cartesian(1000, 0x409f2c8e, 0xbf29c920)` rewritten from scratch, then
/// `ApplyMatrixLVI(spin · slot · IDENT)`. `spin` is the pass's angle (`count × 0.00069444446`).
/// The vector's only other readers are `Env_Create` 0x17b968 (the load-time value), `Env_Reset`
/// 0x17c1b0 (zero) and `HUD_UpdateLensFlarePane` 0x19d770 (the lens flare and the "sees the sun"
/// byte BLData+0x962) [M: the decompile's complete reference list for SunVector].
pub fn rotating_sky_sun(slot_rotation: [f32; 3], spin: f32) -> [f32; 3] {
    let (r, theta, phi) = ROTATING_SKY_SUN_ARGS;
    let mut v = spherical_2_cartesian(r, theta, phi);
    let m = rotating_sky_matrix(&MAT_IDENT, slot_rotation, spin);
    apply_matrix_lvi(&m, &mut v);
    v
}

/// What one frame's `View_DrawSky` pair did besides the drawn variants.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyFrame {
    /// The thunder sounds that fired, in call order.
    pub thunder: Vec<ThunderSound>,
    /// The `SunVector` the frame's last 0x0700001B slot pass wrote (`None` = untouched this frame).
    pub sun: Option<[f32; 3]>,
}

/// The sky state a frame tick advances: the lightning slots and the rotating-sky counter.
#[derive(Clone, Debug, Default)]
pub struct Sky {
    pub slots: [SkySlot; MAX_SLOTS],
    pub globals: LightningGlobals,
    pub rotating: RotatingSky,
    /// The variant each slot drew on the last frame: bit n = slot n drew its flash variant
    /// (`View_DrawSky` 0x1e5ad0's `iVar11 = +0x14` / `iVar10 = +0x1c` swap [M :122-157]); a clear bit =
    /// the normal +0x10/+0x18 pair [M :97-98] — nothing at all for a flash-only slot. The renderer's
    /// lightning swap reads it (`Renderer::sky_flash_mask`).
    pub flash_mask: u32,
    /// `viewer+0x20` read clear on the last capture: every VisCelList cel carries the 0x10000000
    /// no-sky bit (`celgraph::CEL_NO_SKY`), so `View_DrawSky` skipped its whole loop
    /// [M 0x1e86e8:33-41, 0x1e5ad0:91]. Kept across frames the walk cannot run (the game leaves the
    /// byte as it was when the viewer has no cel [M 0x1e86e8:11]). false = the sky draws and ticks.
    pub no_sky_view: bool,
}

impl Sky {
    /// Tick one group's slots in slot order, like one `View_DrawSky(viewer, group)` call
    /// [M 0x1e6f50 / 0x1e5ad0:96]. Returns the per-slot ticks of the slots in that group and the last
    /// spin angle the rotation block produced (the sun vector is rotated by the last slot's matrix).
    pub fn tick_group(&mut self, group: u8, level: u32, paused: bool, rng: &mut Rng) -> (Vec<(usize, SlotTick)>, Option<f32>) {
        self.globals.begin_draw_call();
        let mut out = Vec::new();
        let mut last_spin: Option<f32> = None;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.skyid != group || (slot.glist == 0 && slot.obj == 0 && slot.flash_glist == 0 && slot.flash_obj == 0) {
                continue;
            }
            let t = tick_slot(slot, &mut self.globals, rng);
            out.push((i, t));
            // The rotation block runs inside the same per-slot body, on the glist path, for slots whose
            // glist flags lack bit 0x8 [M 0x1e5ad0:182-198] — both 0700001b slots (flags 0x222) qualify,
            // so the counter advances twice per frame. The spin angle is consumed at draw time via
            // `rotating_sky_matrix`.
            if slot.glist != 0 && slot.flags & 0x8 == 0 {
                last_spin = self.rotating.slot_pass(level, paused);
            }
        }
        (out, last_spin)
    }

    /// The slots `View_AddSkyObj` 0x1e79a0 fills at load, in placement order — the dynamic block walk
    /// `parsemap_block_map_data_dynamic` 0x1d1b68 runs (`ResetMap_Load` 0x1d6360:146 passes the create
    /// flag; placements with flags & 0xa000 or an unresolved object are skipped [M 0x1d1b68:91-97]; the
    /// param area is zeroed first, so a missing parameter reads 0 [M :64]). Two creators call it:
    /// - type 0x2A [M 0x1d04f0 case 0x2a]: `View_AddSkyObj(param 0 slot, glist, translation, rotation,
    ///   obj 0, param 1 flash, param 2 interval, param 3 flash length, param 4 sky group)` (the 9th
    ///   argument is a stack word the decompile drops);
    /// - type 0xD4 `Cloud_Create` 0x18d620: `View_AddSkyObj(param 4 slot, glist 0, 0, 0, the cloud
    ///   object, 0, 0, 0, 1)` [M 0x18d620:27 + the disassembly at 0x18d720-0x18d748: `lhu a0,0x3c(s2)`,
    ///   a1-a3/t1-t3 = 0, t0 = the object, the stack word 1 = sky group 1].
    /// A normal call writes BOTH normal handles (+0x10 glist, +0x18 object) and a flash call both flash
    /// handles plus `interval × FRAME_RATE` (30 on the build frame, truncated to short) and the flash length; every call writes
    /// the group, clears the three timers and copies (or zeroes) the translation and rotation
    /// [M 0x1e79a0:17-60]. So a later placement on the same slot replaces the earlier one's handles —
    /// on the disc 07000003/04/06/14 carry such pairs [D] and only the later one draws.
    /// Slot indices >= 0x15 are dropped [M :17]. The handles carry the placement index + 1 (any non-zero
    /// value — the timers only test for zero; `placement_of` maps them back). Every sky placement on
    /// the disc resolves its object [D census], so the resolution skip is not modelled here.
    pub fn from_placements(placements: &[nf_formats::placement::Placement]) -> Sky {
        let mut sky = Sky::default();
        for (i, p) in placements.iter().enumerate() {
            let kind = p.flags & 0xff;
            if kind != 0x2a && kind != 0xd4 { continue; }
            if p.flags & 0xa000 != 0 { continue; }
            let param = |k: u32| p.params.iter().find(|(j, _)| *j == k).map_or(0, |&(_, v)| v);
            let handle = i as u32 + 1;
            // (slot, glist, object, flash flag, interval, flash length, group, translation/rotation)
            let (slot, glist, obj, flash, interval, flash_len, group, tr) = if kind == 0x2a {
                (param(0) & 0xffff, handle, 0, param(1) as u8 != 0, param(2) as u16, param(3) as u16, param(4) as u8,
                 Some((p.translation, p.rotation)))
            } else {
                (param(4) & 0xffff, 0, handle, false, 0, 0, 1u8, None)
            };
            let slot = slot as usize;
            if slot >= MAX_SLOTS { continue; }
            let s = &mut sky.slots[slot];
            if flash {
                s.flash_glist = glist;
                s.flash_obj = obj;
                s.flash_len = flash_len as i16;
                s.interval = mul(interval as f32, LOAD_FRAME_RATE) as i16 as u16;
            } else {
                s.glist = glist;
                s.obj = obj;
            }
            s.skyid = group;
            s.flash = 0;
            s.dark = 0;
            s.thunder = 0;
            let (t, r) = tr.unwrap_or(([0.0; 3], [0.0; 3]));
            s.translation = t;
            s.rotation = r;
        }
        sky
    }

    /// The placement index a slot handle (`glist`/`obj`/`flash_glist`/`flash_obj`) stands for.
    pub fn placement_of(handle: u32) -> Option<usize> { handle.checked_sub(1).map(|h| h as usize) }

    /// One frame of `Game_Draw` 0x1e6f50's two sky calls — `View_DrawSky(viewer, 1)` before the
    /// world list, `View_DrawSky(viewer, 0)` after `psiPostSolid` — returning the thunder sounds
    /// that fired (`Sound_Play(100, 0x5d / 0x5e)` [M 0x1e5ad0:100-109]). The timers run only while
    /// the game is not paused (`GameState[0x50] == 0`, :99).
    /// Also records the frame's drawn variants in `flash_mask`: a paused frame skips the timers and
    /// draws every slot's normal pair (the :99 gate leaves `iVar11`/`iVar10` at +0x10/+0x18).
    pub fn frame_thunder(&mut self, level: u32, paused: bool, rng: &mut Rng) -> Vec<ThunderSound> {
        self.frame(level, paused, true, rng).thunder
    }

    /// `frame_thunder` with the viewer's sky gate: `View_DrawSky` runs its whole slot loop only while
    /// `viewer+0x20` is set [M 0x1e5ad0:91], and `Vision_Portal_Recurse` 0x1e86e8:33-41 sets it each
    /// capture to "some VisCelList cel lacks flags bit 0x10000000" — the bit `parseentity_fixup_entity`
    /// 0x1d00c0 gives the room cels whose parameter 3 is non-zero (0x1804c023 / 0x1804c047). With the
    /// gate clear nothing in the loop runs: no timers, no thunder, no `SuperHappyLightningFlag` clear
    /// (the clear sits inside the gate), no 0x0700001B count, no sun rewrite, and no slot draws at all.
    /// `Game_Draw` 0x1e6f50 also tests it before each call [M :87, :113].
    /// Returns the thunder and the sun vector the 1b block wrote. The 1b block sits outside the :99
    /// pause gate, so a paused frame still rewrites the sun from the unchanged count [M :186-196].
    pub fn frame(&mut self, level: u32, paused: bool, sees_sky: bool, rng: &mut Rng) -> SkyFrame {
        let mut out = SkyFrame::default();
        self.flash_mask = 0;
        if !sees_sky { return out; }
        let mut mask = 0u32;
        for group in [1u8, 0] {
            self.globals.begin_draw_call();
            for i in 0..MAX_SLOTS {
                let slot = &mut self.slots[i];
                if slot.skyid != group || (slot.glist == 0 && slot.obj == 0 && slot.flash_glist == 0 && slot.flash_obj == 0) {
                    continue;
                }
                let t = if paused { SlotTick::default() } else { tick_slot(slot, &mut self.globals, rng) };
                if let Some(th) = t.thunder { out.thunder.push(th); }
                if t.drew_flash { mask |= 1 << i; }
                // The rotation block runs on the drawn variant's glist path [M :161-198]: the flash
                // glist on a flash tick, else the normal glist; skipped on the flags-0x8 path.
                let drawn_glist = if t.drew_flash { slot.flash_glist } else { slot.glist };
                if drawn_glist != 0 && slot.flags & 0x8 == 0 {
                    let rot = slot.rotation;
                    if let Some(spin) = self.rotating.slot_pass(level, paused) {
                        out.sun = Some(rotating_sky_sun(rot, spin));
                    }
                }
            }
        }
        self.flash_mask = mask;
        out
    }

    /// The spin angle the frame's sky draws carry (`count × 0.00069444446` rad about X, [M 0x1e5ad0:189-196]);
    /// 0.0 on every level but 0x0700001B (the counter only advances there). The two 1b slots read counts
    /// one apart (StarField, then Earth); the draw uses the frame's final count for both (1/1440 rad).
    pub fn spin(&self) -> f32 { mul(self.rotating.count as f32, ROTATOSKY_ANGLE) }

    /// Convenience wrapper returning just the slot ticks.
    pub fn tick_group_slots(&mut self, group: u8, level: u32, paused: bool, rng: &mut Rng) -> Vec<(usize, SlotTick)> {
        self.tick_group(group, level, paused, rng).0
    }
}
