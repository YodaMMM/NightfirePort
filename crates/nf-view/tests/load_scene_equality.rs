//! The scene-equality proof for the level-load-time cuts (level-load-time step 3).
//!
//! Every cost cut must build the SAME scene. The digests below were captured from the
//! pre-optimization tree (probe session 2026-10-16, `tests/load_scene_digest.rs` — FNV-1a over
//! vertices/indices/materials/CharVertices/characters/attachments/colliders/cels + the sim's
//! drone/pickup/door/bond facts and the stats line, plus the counts) and pinned here. The test
//! rebuilds each level through the CURRENT load path and asserts the digest is unchanged, so a
//! future edit that shifts one vertex, index or material field fails here.
//!
//! Levels: the two heaviest archives (07000014, 0700000c), the archive-heavy mid-game pair
//! (07000005, 07000002) and the smallest (07000001) — 5 of the 27 on-foot levels, spanning the
//! pool-heavy (projectile/tracer/gas/decal/casing/debris) and merge-heavy (session mesh merge)
//! shapes. Opt-in via `NF_ISO`; release-only.

fn iso() -> Option<String> { std::env::var("NF_ISO").ok() }

/// `(hash, vertices, indices, materials, char_verts, characters, attachments, colliders, cels, drones, pickups)`
/// from `load_scene_digest.rs` on the pre-optimization tree. The full FNV hash pins the contents;
/// the counts pin the shape.
// The baseline is re-pinned only for deliberate scene-content changes. Those so far: the per-character
// light pick (the game picks lights per object [M View_DrawObjList 0x1e69a0:73-81]); the swoosh ribbon
// pools and 32 projectile slots per projectile mesh; the switch-script lasers' ON art (07000014); the
// captains' swapped skins and the 0x050000b1 placements' rewritten request skin
// (`NDrone2_DefaultInit` 0x14b300:563-565 + the :82-95 rewrite — 0x050000b1 → 0x0500008c;
// the raw skin stays unregistered, AnimLoadFile 0x1bdf40); the 0x20
// breakables in the posed slot space (`Break_Kill` 0x12b970); the rain-mesh slots on DropType-1
// SNOW_gen levels (`DrawDrops` 0x18cb90, mesh 0x02000290); the watch-hand attachments; the
// suppressor swap piece (bone 43, state 8) without the duplicate +0x7C view-entity extra; and one
// draw slot per ScriptPlayer running a script; the 0700000c walkway soldiers now drawn; and no
// characters for drone placements above the load's difficulty (`Drone_Create` 0x136be0 makes none;
// 07000014 drops 18 such instances).
// camera-beam-satchel-draw: the cameras' third posed slot (the lens beam, Sensor_SetBeam 0x1af398) — 14's beams add vertices; 02's slot layout shifts.
// batch-1024a: the security cameras' body + mount posed slots (`Sensor_Create` 0x1af010 / `Sensor_SetBeam`
// 0x1af398 — 01 ×1, 02, 14 ×14), 14's b1 drones on skin 0x0500008c (`NDrone2_DefaultInit` 0x14b300:82-95).
// goggles re-pin (10-31): the body-glow pool (8 guards x 16 parts, BodyGlow_Create 0x1ac158's meshes
// 0x200025f/0x200055a) + the night-sight beam slot (0x2000131, Player_LaserPointer 0x1a65d8) on every level
// (+129 attachments, +2 materials, +1584 verts); 07000014 adds its 8 x-ray-only laserbeam triggers (+8).
// goggles-draws re-pin (10-31): the breath puff mesh 0x200021d joins the gas pool's draw slots (64, Env_Breath
// 0x17be00) and the guards' laser-ray pool (4 rays x 0x2000133/0x2000131, AnimObjectDraw 0x1c4490) on every level
// (+72 attachments, +1 material, +1344 verts, +2688 indices, the same on all five).
    // agent-cable08 re-pin (02, 05, 0c): the 0x3E wire glists draw at `wire_draw_matrix` —
    // `Wire_Create` 0x1981d8:12-13 negates the rotation z, then `control_create_object` builds obj+0x90
    // with View_RotTransMatrix [M] — instead of the placement Euler matrix. Every count unchanged; the
    // hash moves with the wires' matrices: 02's and 05's yaw-only wires by one ulp in the sin/cos
    // cells, 0c's three yaw-only wires the same (one ulp, signed zeros) plus one tilted wire (rot.z −0.4887) whose slope now
    // flips like 08's zip line. 01 and 14 place no wire and are bit-identical.
const BASELINE: &[(&str, &str)] = &[
    // burned-wires re-pin (14): each fusebox wire carries its burned LOD model as a hidden slot
    // [M Control_NextLOD 0x1349b0], +10 attachments, +220 vertices, +360 indices on 07000014 only.
    // spawn-bodies re-pin (01, 02, 14): the hidden NPC pool is keyed by the drone's FINAL skin
    // (the 07000014 rewrite and the captain swaps, the hash `Drone::skin` carries) and sized from
    // the level's multi-wave spawners (`spawn_pool_size`): 01 and 02 gain one 3-body skin each (a
    // captain skin, +3 characters), 14 gains its spawner demand (+16 characters). 05 and 0c are
    // bit-identical. Hidden pool characters draw nothing until a spawned guard binds them.
    // identity-cel re-pin (11-29, all five): static cels with the identity flag (cel+0x3c bit
    // 0x8000000, set by `parseentity_fixup_entity` 0x1d00c0) keep their stored geometry with no
    // matrix [M Collide_Intersect 0x1ebaa8]; every count unchanged, the hash moves with those
    // colliders' planes (one ulp through the old object_matrix). With the flag forced off the old
    // pins match.
    // cut1b re-pin (11-12): every hash moves — a character's batch groups now draw in the glist's
    // batch order (the order ordinal joins the group key; merging unchanged, counts identical);
    // 0700000c +7 / 07000001 +1 materials — a Destroy leaf's wreck no longer merges into its
    // intact draw when both glists share one bounding sphere (the wreck takes its own identity).
    // pickup-medal-gate re-pin: the fresh-boot loads now run `Pickup_Create`'s kind-6 gate
    // [M 0x18dda0:93-95] — the 007 rows (kind 6) create only with the level's gold medal
    // recorded, and these pins were captured with bonus[0] = 0 (the fresh-boot word [L
    // ee_start_05 0x2e1b88]). Each drifted level lost exactly its kind-6 rows' meshes: −418
    // verts / −314 indices / −1 material slot per token (07000002 −3, 07000005 −2, 0700000c −4,
    // 07000001 −2 pickups; 07000014 places no kind-6 and is bit-identical).
    // level-1b-audit re-pin (all four drifted levels carry a 0x3b gated dynamic object): the
    // 0x3b draw moved from a build-time static World instance (which never collapsed when the
    // sim deleted the object — DynamicObject_Update 0x18d3b8:26 mode-0 armed-B → obj+0xFE bit 0
    // → the delete pass, control_delete_object 0x133178:16-17) to a posed Character-layer slot
    // that collapses; the vertices/indices/materials/char_verts counts follow, [S port
    // engineering] like every pin here.
    // gunbeam-0d re-pin: two tracer slots for the mounted laser's beam quad 0x20005cd + flare 0x200026e (+60 verts, +2 slots per level).
    // placement-matrix-classes re-pin (07000001/02/05/0c/14): the class builders follow their creators [M control_create_object 0x1344e0 -> View_RotTransMatrix 0x1e5168]; every count unchanged, the hash moves with the pitched rows and the one-ulp yaw-only cosine.
    // cutscene-handback-anim-prev-4 re-pin: the loadable-pack sweep's sequences ride the
    // fix-cutscenes loader's SENTINEL key (`0x80 | skeleton`) per the game's own lifetime —
    // `LoadableLoad` 0x1d69e8 wipes the 0x4000000 hashtable before streaming a pack, so the
    // pack rows never join the order-sensitive per-skeleton gameplay buckets (models_characters
    // g021 pins that); they still reach the by-hash `Scene::seqs` the cut-scene resolution and
    // the kind-2 `anim_obj_matrix` pose read. Every count unchanged; the hash moves with the
    // sentinel-bucket flattening order in `Scene::seqs`. [S port engineering] like every pin
    // here — the mover is named (the sentinel re-key), no game claim.
    // Re-pinned 10-29 (cable-3p): Bond's own third-person body is one more character on every
    // single-player level (+1 character; the per-level player skin's vertices/materials).
    // Re-pinned 10-29 (concurrent blasts): the blast effect scripts carry four slot sets each
    // instead of one (+327 attachments, +4026 vertices, +8154 indices on every level - the same
    // set on all five), so several live explosions draw at once.
    // destroy-wreck re-pin (10-29): the 0xe1 leaves' destroyed glists are baked at the leaf (drawn only once dead) [M Destroy_Create 0x12c318:25-30, Destroy_Smash 0x12bb60] - more vertices/materials on 01/02/0c/14, same characters/attachments.
    // glass-guards-14 re-pin (01, 02): posed objects with glist flag 0x1 move to the alpha list
    // [M View_AddObjects 0x1e62d8:44-52]; the Draw key re-orders their material groups (same counts).
    // missing-scenery re-pin (10-31): 07000002's six 0xF3 trees now draw — one character each with
    // the skin's six rigid parts attached (+6 characters, +36 attachments, +2166 verts, +12
    // materials) [M AnimObjectNew 0x1be910:143-170, AnimObjectUpdate 0x1befd8:300-317]. The other
    // four pinned levels place no 0xF3 tree and are bit-identical.
    // batch-1101b re-pin: goggles-all (+201 attachments: breath, the guards' ray, glow) + the Ronin turret's draw slots.
    // batch-1031o re-pin: the merged scene (missing-scenery trees, viewmodel-light env-map vertex
    // flags, 05 corona billboard slots, satchel/weather/pc-screen slots) — counts as each branch pinned.
    // goggles-all re-pin (11-01): the goggles chain on the merged master — the body-glow, x-ray,
    // breath (+64) and guard-ray (+8) slots, the same +201 attachments on every pinned level.
    ("07000002.bin", "8b1bfce133cd12aa 4542146 9498792 5338 4408837 91 11296 205 28 25 5"), // re-pinned 10-30: the rigid bodies (0xD8) on posed slots [M RB_EulerEvolve 0x1d7810]
    // level-05-basin-floor-4 re-pin (07000005 colliders 106 → 119): the solid hurt-plane fold's
    // 13 UNGATED 0xE4 instances join the collision set ONLY (the draw is bit-identical — the
    // vertices/indices/materials counts returned to the pre-fold pins once the no-draw gate
    // [M View_AddObjects 0x1e62d8's 0x8010] covered the non-cel fold instances; the planes are
    // collision-only [D the basin planes' glist bit 0x10]). [S port engineering] like every pin.
    // (history: re-pinned 11-01 (courtyard-lamps on the merged master): the courtyard corona's sort-list-2 copy on its own searchlight slot, pass 6 [M View_AddObjects 0x1e62d8:57-59; Game_Draw 0x1e6f50:157-176] (+28 verts, +42 indices, +1 material); the placed-corona billboard slots follow it; the two copter SPs + their script draw slots; re-pinned 10-26: the 0x3b dynamic objects ride posed slots [M View_AddObjects 0x1e62d8:33, DynamicObject_Update 0x18d3b8]; re-pinned 10-28: the searchlight heads' block-0x27 LOD meshes (OBJECT_SearchLightBroken) on their own slots [M Control_NextLOD 0x1349b0] (+1134 verts, +1 material))
    ("07000005.bin", "d233a6b15b71329f 4429821 9266439 3618 4345532 74 11185 119 19 16 4"),
    // lift-indicators-09 re-pin: one draw slot per `Script_SubScriptStart` op per running SP
    // [M 0x1db050] — 0700000c's multi-SP sub chains add 6 slots (+248 vertices, +576 indices,
    // +1 attachment); 07000014's vent-lid SPs are placed SPs (unchanged), the rest have no
    // multi-SP sub chains.
    ("0700000c.bin", "af239d92df384299 4926782 10356138 8431 4726942 97 12444 170 22 40 11"), // re-pinned 11-20: the 0x8 static cel glow (obj_turbine_volumecorona) rides a corona billboard slot [M View_DrawCelGlist 0x1e6538:61-69]
    // script-entity-copies: one draw slot per ScriptPlayer running a script — 14's nine
    // SPs on the vent-lid script 0x06000A3B (+ its other shared scripts) add 20 attachments, +1600 vertices.
    // The keypads' LOD pair in the posed slots (Lock_Unlock 0x1b0650 / case 1 `Control_NextLOD`: three
    // KeypadLocked + KeypadUnlocked) and the decryptor screen's PdaDigits on datums 0..3 (10 digits x 4
    // datums x the 0x56/0x57 view models = +80 attachments) [M Player_WeaponFiring 0x1a5460:155-194].
    // cite-14-skinless-drones re-pin: 07000014's five non-captain 0x050000b1 placements now draw
    // their characters through the Drone+0xe0 rewrite (0x050000b1 → 0x0500008c before the
    // AnimObjectNew request [M 0x14b300:82-95, :563-565]) — +5 characters, +30005 vertices,
    // +59235 indices, +105 materials, +50005 char_verts, +15 attachments over the old pin.
    // fusebox-draw-slots re-pin: 07000014's five fusebox placements (kind 0x31) now seed their
    // param-0 script 0x06000A1B, +20 script-entity slots (the cabinet and wire art) [M FuseBox_Create].
    // 07000014 places two kind-6 rows as well: −836 verts / −752 indices / −2 material slots,
    // pickups 32 → 30 (same gate).
    // samurai-glow re-pin: the Phoenix Samurai's vent glow — Dynamo_GLOW on datums 0x1e-0x25 and
    // Pulse_GLOW on 5-0x18 (28 glow meshes) on each of the two first-person models
    // [M Player_WeaponFiring 0x1a5460:203-217] — +56 attachments, +5600 vertices, +2 materials.
    ("07000014.bin", "d3737b7721cfc9c8 7302405 15168237 7137 7140618 115 15074 173 41 37 30"), // re-pinned 10-26: p0-gated 0x3b instanced from load (created hidden [M 0x18dbf8:27-29])
    ("07000001.bin", "579c9216b7b0fc3e 4455451 9340389 3581 4382285 80 11274 101 11 20 4"), // re-pinned 11-20: the four 0x8 Corona_test1 hall glows ride corona billboard slots [M View_DrawCelGlist 0x1e6538:61-69]
];

#[test]
fn the_cut_costs_build_the_same_scene() {
    let Some(iso) = iso() else { return };
    if cfg!(debug_assertions) { eprintln!("scene equality: release-only, skipped on a debug build"); return; }
    let mut drifted: Vec<String> = Vec::new();
    for (level, expected) in BASELINE {
        let scene = nf_view::load(&iso, level, false).unwrap_or_else(|e| panic!("{level}: {e}"));
        let sim = scene.sim.as_ref().expect("a level scene carries a sim");
        let got = format!("{} {} {} {} {} {} {} {} {} {} {}",
            // The digest hash itself (tests/load_scene_digest.rs computes it; recompute here over
            // the same fields so this test is self-contained).
            digest_hash(&scene, sim),
            scene.vertices.len(), scene.indices.len(), scene.materials.len(), scene.char_verts.len(),
            scene.characters.len(), scene.attachments.len(), scene.colliders.len(), scene.cels.len(),
            sim.drones.list.len(), sim.drones.pickups.len());
        // [S port engineering] scene-equality of the load-time cuts (digests re-captured on master bee8c129), no game claim
        eprintln!("{level}: {got}");
        if &got != expected { drifted.push(format!("{level}: got {got}, pinned {expected}")); }
        assert!(scene.vertices.len() > 0, "{level}: the pin must not be vacuous");
    }
    assert!(drifted.is_empty(), "the built scenes changed (level-load-time cuts must be scene-preserving):\n{}", drifted.join("\n"));
}

/// The same FNV-1a field walk `tests/load_scene_digest.rs` runs (kept in sync; see that file).
fn digest_hash(s: &nf_view::scene::Scene, sim: &nf_view::scene::Sim) -> String {
    use std::hash::Hasher;
    let mut h: u64 = 0xcbf29ce484222325;
    let mut f = |h: &mut u64, b: &[u8]| { for &x in b { *h ^= x as u64; *h = h.wrapping_mul(0x100000001b3); } };
    for v in &s.vertices {
        for p in v.pos { f(&mut h, &p.to_bits().to_le_bytes()); }
        for p in v.uv { f(&mut h, &p.to_bits().to_le_bytes()); }
        f(&mut h, &v.rgba); f(&mut h, &v.nrm.map(|x| x as u8));
    }
    for i in &s.indices { f(&mut h, &i.to_le_bytes()); }
    for m in &s.materials {
        f(&mut h, &[m.layer as u8]);
        for p in m.centre { f(&mut h, &p.to_bits().to_le_bytes()); }
        f(&mut h, &m.radius.to_bits().to_le_bytes());
        f(&mut h, &m.cel.map(|c| c.to_le_bytes()).unwrap_or([0xff, 0xff]));
        f(&mut h, &m.chain.to_le_bytes()); f(&mut h, &m.node.to_le_bytes());
        if let Some((map, tex)) = m.key { f(&mut h, &(map as u64 | ((tex as u64) << 32)).to_le_bytes()); } else { f(&mut h, &[0xff]); }
        f(&mut h, &m.lflags.to_le_bytes());
        f(&mut h, &m.first_index.to_le_bytes()); f(&mut h, &m.index_count.to_le_bytes());
    }
    for cv in &s.char_verts {
        f(&mut h, &cv.character.to_le_bytes());
        for p in cv.pos { f(&mut h, &p.to_bits().to_le_bytes()); }
        f(&mut h, &cv.weight.to_bits().to_le_bytes());
        f(&mut h, &cv.slots[0].to_le_bytes()); f(&mut h, &cv.slots[1].to_le_bytes());
        f(&mut h, &cv.attachment.map(|a| a.to_le_bytes()).unwrap_or([0xff; 4]));
        f(&mut h, &cv.searchlight.map(|a| a.to_le_bytes()).unwrap_or([0xff; 2]));
        f(&mut h, &cv.door.map(|a| a.to_le_bytes()).unwrap_or([0xff; 2]));
        f(&mut h, &cv.pickup.map(|a| a.to_le_bytes()).unwrap_or([0xff; 2]));
        f(&mut h, &cv.morph.to_le_bytes());
    }
    for c in &s.characters {
        f(&mut h, &c.skin.hashcode.to_le_bytes());
        for row in &c.matrix { for p in *row { f(&mut h, &p.to_bits().to_le_bytes()); } }
        if let Some(fl) = c.floor { f(&mut h, &fl.to_bits().to_le_bytes()); } else { f(&mut h, &[0xff]); }
    }
    for a in &s.attachments {
        f(&mut h, &a.character.to_le_bytes()); f(&mut h, &a.bone.to_le_bytes());
        for row in &a.local { for p in *row { f(&mut h, &p.to_bits().to_le_bytes()); } }
    }
    for (name, lo, hi) in &s.colliders {
        f(&mut h, name.trim().as_bytes());
        for p in *lo { f(&mut h, &p.to_bits().to_le_bytes()); }
        for p in *hi { f(&mut h, &p.to_bits().to_le_bytes()); }
    }
    f(&mut h, &sim.level.to_le_bytes());
    for p in sim.bond.pos { f(&mut h, &p.to_bits().to_le_bytes()); }
    f(&mut h, &sim.drones.list.len().to_le_bytes());
    f(&mut h, &sim.drones.pickups.len().to_le_bytes());
    f(&mut h, &sim.drones.doors.list.len().to_le_bytes());
    f(&mut h, s.stats.as_bytes());
    format!("{h:016x}")
}
