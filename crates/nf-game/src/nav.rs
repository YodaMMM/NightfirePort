//! AI network and routes (docs/systems/drone-navigation.md): map block 0x05 paths and boundaries
//! (`AIPath_*`, `AIBounds_*`), move tests (`NDrone2_MoveTest`, `AINetwork_BoundsTest`), node searches
//! (`NodeSearchCel`), A* (`AINetwork_DoAStarPath`) and the link creep that produces a drone's move target
//! (`LinkCreep_*`, `AINetwork_FollowRoute`).
//!
//! The load-time bind chain is reached on EVERY level load: `GameFlow_Main` 0x1c98c8 →
//! `ResetMap_Load` 0x1d6360 → `ResetMap_GameInit` 0x1d5080 (which calls `AIPath_Init` 0x1d2ea8 —
//! zeroing the five path-system globals DAT_002c7944/58/5c/60 + 0x2c8774), then `AIPath_BindNodes`
//! 0x1d2af8 → `AIPath_Link2Cel` 0x1d2ec8 (each node head-inserted into its `build_FindCel` room's
//! cel+0x24 node list) + `AIBounds_Prepare` 0x1d3008 (boundary edges chained into their two end
//! cels' +0x34 lists) [M decomp]. The port rebuilds the network from the parsed block per level
//! (`Network::build`) and walks it without cels — the deviation below — so Init's reset is the
//! fresh `build`, Link2Cel's per-room node lists are subsumed by the single-cel model, and
//! AIBounds_Prepare's per-cel edge lists are the port's flat `walls` + `first_wall_hit`.
//!
//! *Deviation*: cels (rooms) and portals are not decoded, so the level is one cel; a collision-world line of sight
//! at +1 stands in for the portal connectivity part of `BoundsTest` (`Collide_StraddleCels`).

use crate::world::{CollisionWorld, V3};
use nf_formats::aipath::AiNetwork;

/// `Vec_Dist2D`.
pub fn dist2d(a: V3, b: V3) -> f32 { ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }
fn dist3(a: V3, b: V3) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }
fn lerp(a: V3, b: V3, t: f32) -> V3 { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }

#[derive(Clone, Debug)]
pub struct NavNode {
    /// Disc position with y + 0.4 (`AIPath_Parse`).
    pub pos: V3,
    /// MAPNODE +4: 1 wait, 2 door, 4 kick, 8 action anim, 0x20 ally wait, 0x40 fiddle, 0x10000.. Mayhew lines.
    pub flags: u32,
    /// MAPNODE +0xC: the room cel `AIPath_Link2Cel` 0x1d2ec8 files the node under —
    /// `build_FindCel(node+0x10)`, the node head-inserted into that cel's +0x24 node list [M]. `None`
    /// when FindCel misses (the node is on no cel's list) or the world has no cel scope.
    pub cel: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct NavLink { pub a: u16, pub b: u16, pub len: f32 }

#[derive(Clone, Debug)]
pub struct NavPath {
    pub name: String,
    pub kind: u32,
    pub nodes: Vec<NavNode>,
    pub links: Vec<NavLink>,
    /// Per node: its links in link order (`AIPath_Prepare`).
    pub adj: Vec<Vec<u16>>,
}

/// A boundary wall (BLINK) between two posts; heights from a ray up (`AIBounds_Link2Cel`).
/// `cels` = the two posts' cels (BNODE+0xC, `build_FindCel` of the post [M AIBounds_Link2Cel
/// 0x1d2f18:12-16]): `AIBounds_Prepare` 0x1d3008:17-29 head-inserts the wall into post A's cel
/// +0x34 list (link +0xC) and, when post B's cel differs, into B's (link +0x10).
#[derive(Clone, Debug)]
pub struct Wall { pub a: V3, pub b: V3, pub ha: f32, pub hb: f32, pub flags: u32, pub cels: [Option<usize>; 2] }

#[derive(Clone, Debug, Default)]
pub struct Network {
    pub paths: Vec<NavPath>,
    pub walls: Vec<Wall>,
    pub bounds: bool,
    slope_dy: f32,
    max_slope: f32,
}

/// Node flags that make a node "special" (the drone must reach it: `LinkCreep_Calc`).
pub const SPECIAL: u32 = 0xF007F;

impl Network {
    /// `AIPath_Parse` + `AIPath_BindNodes` + `Drone_PostLoad_Init` (door / kick walls, passable walls).
    /// The bind's members: `AIPath_Link2Cel` 0x1d2ec8 (node → room cel list; the port has no cels —
    /// one-cel deviation, the module doc) and `AIBounds_Prepare` 0x1d3008 (edges → per-cel lists;
    /// the port's flat `walls` + `first_wall_hit`/`bounds_test`). `AIPath_Init` 0x1d2ea8's
    /// state reset is this per-level rebuild itself [M 001d2ea8/001d2ec8/001d3008].
    pub fn build(net: &AiNetwork, world: &CollisionWorld, level: u32) -> Network {
        let mut paths = Vec::new();
        let mut walls = Vec::new();
        let mut bounds = false;
        for p in &net.paths {
            let pos = |n: &nf_formats::aipath::PathNode| n.game_pos();
            if p.is_boundary() {
                bounds = true;
                let posts: Vec<(V3, f32, Option<usize>)> = p.nodes.iter().map(|n| {
                    let q = pos(n);
                    let up = [q[0], q[1] + 256.0, q[2]];
                    let h = world.segment(q, up).map(|t| (t * 256.0).max(2.0)).unwrap_or(256.0);
                    (q, h, world.find_cel(q))
                }).collect();
                for l in &p.links {
                    let (Some(a), Some(b)) = (posts.get(l.a as usize), posts.get(l.b as usize)) else { continue };
                    walls.push(Wall { a: a.0, b: b.0, ha: a.1, hb: b.1, flags: 0, cels: [a.2, b.2] });
                }
            } else {
                let nodes: Vec<NavNode> = p.nodes.iter().map(|n| NavNode { pos: pos(n), flags: match n.raw[0] { 0x2468_abce => 0, f => f }, cel: world.find_cel(pos(n)) }).collect();
                let links = p.links.iter().map(|l| NavLink { a: l.a, b: l.b, len: dist3(nodes[l.a as usize].pos, nodes[l.b as usize].pos) }).collect();
                paths.push(NavPath { name: p.name.clone(), kind: p.kind, adj: p.adjacency(), nodes, links });
            }
        }
        let (slope_dy, max_slope) = if level == 0x0700_0008 { (1.5, 0.7854) } else { (2.0, 0.8727) };
        let mut n = Network { paths, walls, bounds, slope_dy, max_slope };
        n.init_walls();
        n
    }

    /// `NDrone_InitDoorNodes` 0x139a70 / `InitKickNodes` 0x139ce0 — the two callers of
    /// `AINetwork_ModIntersectedLinkFlags_Bounds` 0x15b6f0 (for every boundary wall the
    /// node-pair segment crosses, OR the flags in [M 0x15b6f0:20-38]; 0x800 door walls from
    /// node-flag bit 2 pairs [M 0x139a70:87-88], 0x1000 kick walls from bit 4 pairs
    /// [M 0x139ce0:100-101], both ← `Drone_PostLoad_Init` 0x136938:109-110 ←
    /// `ResetMap_Load` 0x1d6360:156) — then `AINetwork_InitPassableBoundries` (walls crossed by any
    /// path link → 0x400, with the height adjustment of `LineIntersectsBoundry(adjust = 1)` as written).
    /// Deviation: the game walks every cel's BLINK array (0x2c87b0/0x2c87b4 per cel); the port
    /// is one cel. The game's return value also gates the AIPath-link u16 flags 0x20/0x40
    /// [M 0x139a70:93, 0x139ce0:106], which this port folds into the node→door binding.
    fn init_walls(&mut self) {
        for p in &self.paths {
            for l in &p.links {
                let (a, b) = (&p.nodes[l.a as usize], &p.nodes[l.b as usize]);
                for (bit, flag) in [(2, 0x800), (4, 0x1000)] {
                    if a.flags & bit != 0 && b.flags & bit != 0 {
                        for w in &mut self.walls { if intersects(w, a.pos, b.pos).is_some() { w.flags |= flag } }
                    }
                }
            }
        }
        for p in &self.paths {
            for l in &p.links {
                let (a, b) = (p.nodes[l.a as usize].pos, p.nodes[l.b as usize].pos);
                for w in &mut self.walls {
                    if w.flags & 0x1800 == 0 && intersect_adjust(w, a, b, true).is_some() { w.flags |= 0x400 }
                }
            }
        }
    }

    /// `GetBoundsPushVectorForSphere` 0x157bd0 (drone collision) walking the boundary walls with
    /// `AINetwork_HitBoundry` 0x157780: walls without the mask bits whose closest point Q (on the
    /// nodeA→nodeB segment, t clamped [M 0x157780:27-93]) is within r of the feet — **XZ-only**
    /// distance (`Vec_SqDist2D` [M 0x157780:94]) — with the feet between Q.y − 0.4 and
    /// Q.y + lerp(post heights by t) [M 0x157780:96-104], push the feet out horizontally to
    /// distance r. The push is Q + (P−Q)·r/|P−Q| in X/Z [M 0x157bd0:100-120 — the y lane of the
    /// direction is zeroed, normalised by `Vec_NormaliseLen`, scaled r − dist, added to P; the
    /// algebra equals Q + (P−Q)·r/|P−Q|]. `NDrone2_Collision` 0x140e90:169-174 passes r = 0.4 and
    /// mask = drone+0xba4, which `NDrone2_DefaultInit` 0x14b300:826 sets to 0x1c00, so the
    /// 0x800/0x1000/0x400-flagged walls are skipped and the 0x800 double-radius rule
    /// (0x157bd0:94-97) can never select (the mask always carries 0x800) [M].
    pub fn push_out(&self, feet: V3, r: f32) -> V3 {
        self.push_walls(feet, r, self.walls.iter())
    }

    /// `push_out` as `NDrone2_Collision` 0x140e90:169-174 calls it: the walk covers ONLY the
    /// walls on the object's own cel's +0x34 list (a1 = `lw obj+0x20`, disasm 0x1410fc) —
    /// `AINetwork_GetBoundsPushVectorForSphere` 0x157bd0:83-133 starts at `cel+0x34` and follows
    /// link +0xC while post A's cel is that cel, else +0x10 while post B's is, else stops. The
    /// list is head-inserted in wall order (`AIBounds_Prepare` 0x1d3008), so the walk visits the
    /// cel's walls newest first. A wall of another cel never pushes. `None` (no linked cel) has
    /// no list: no push.
    pub fn push_out_in_cel(&self, pos: V3, r: f32, cel: Option<usize>) -> V3 {
        let Some(c) = cel else { return pos };
        self.push_walls(pos, r, self.walls.iter().rev().filter(|w| w.cels[0] == Some(c) || w.cels[1] == Some(c)))
    }

    fn push_walls<'a>(&self, feet: V3, r: f32, walls: impl Iterator<Item = &'a Wall>) -> V3 {
        let mut p = feet;
        for w in walls.filter(|w| w.flags & 0x1c00 == 0) {
            let q = closest_on_segment(w.a, w.b, p);
            // [M 0x157780:94] the game's hit distance is 2D X/Z (`Vec_SqDist2D` 0x1e2ef8 = x/z;
            // disasm 0x1578e8-0x1578f4 calls it with P and Q and compares against r² at 0x1578f4).
            let d2 = (p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2);
            // [M 0x157780:96-104] band top = Q.y + (hB − hA)·t + hA — the post heights LERPed by the
            // same clamped t as Q (disasm 0x157904-0x157920: h(s2) − h(s0), × t, + h(s0), + Q.y), each
            // node's +8 the ray-up height with the min-2.0 clamp [M AIBounds_Link2Cel 0x1d2f18:47-49].
            // (The 2026-10-21 "node A's height alone" review misread the decompile; landed 952.)
            let dt = [w.b[0] - w.a[0], w.b[1] - w.a[1], w.b[2] - w.a[2]];
            let len2 = dt[0] * dt[0] + dt[1] * dt[1] + dt[2] * dt[2];
            let t = if len2 <= 0.0 { 0.0 } else {
                (((p[0] - w.a[0]) * dt[0] + (p[1] - w.a[1]) * dt[1] + (p[2] - w.a[2]) * dt[2]) / len2).clamp(0.0, 1.0)
            };
            let h = w.ha + (w.hb - w.ha) * t;
            if d2 > r * r || p[1] > q[1] + h || p[1] < q[1] - 0.4 { continue; }
            let (dx, dz) = (p[0] - q[0], p[2] - q[2]);
            let l = (dx * dx + dz * dz).sqrt();
            if l < 1e-6 { continue; }
            p[0] = q[0] + dx / l * r;
            p[2] = q[2] + dz / l * r;
        }
        p
    }

    /// `NDrone2_MoveTest(A, B, …, near)`: 1 passable, 0 blocked, −1 blocked with a hit (only when `want_hit`).
    pub fn move_test(&self, world: &CollisionWorld, a: V3, b: V3, near: bool, want_hit: bool) -> (i32, Option<V3>) {
        let dy = b[1] - a[1];
        let h2 = (b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2);
        if h2 + dy * dy > 900.0 || dy.abs() > 4.0 { return (0, None); }
        if dy.abs() > self.slope_dy && dy.abs().atan2(h2.sqrt()) > self.max_slope { return (0, None); }
        // Deviation: portal connectivity → static collision line of sight at +1.
        // [S] the stand-in mask: the game's NDrone2_MoveTest 0x155330 runs AINetwork_BoundsTest only
        // (no collision LOS) — the port's probe takes the nearest evidenced ray mask (8 | 4).
        if !world.move_probe_clear([a[0], a[1] + 1.0, a[2]], [b[0], b[1] + 1.0, b[2]]) { return (0, None); }
        if !self.bounds { return (1, None); }
        self.bounds_test(a, b, near, want_hit)
    }

    /// `DroneMove_ObjectMissionPathDistance`'s node qualification (0x153f50:100-121) — the same gate
    /// chain as `NDrone2_MoveTest` 0x155330 and its MAPNODE twins `NDrone2_MoveTestFromNode` 0x1554a8
    /// (node → pos) / `NDrone2_MoveTestToNode` 0x155620 (pos → node): 3D distance
    /// ≤ 30 (DAT_002c7954 = 900.0, `Drone_PostLoad_Init` 0x136938:62), |dy| ≤ 4.0 (DAT_002c794c),
    /// the slope band (DAT_002c7948 < |dy| ⇒ |atan2(dy, horiz)| ≤ DAT_002c7944 — the
    /// PostLoad_Init 1.5·/2.0 + 0.7854/0.8727 pair this Network carries), then the BOUNDARY test
    /// ONLY (`AINetwork_BoundsTest`, gated on the boundary count DAT_002c8774 = `self.bounds`) —
    /// the game's scan has NO collision-world line of sight (furniture must not disqualify a
    /// route node).
    pub fn node_scan_ok(&self, feet: V3, np: V3) -> bool {
        let dy = np[1] - feet[1];
        let h2 = (np[0] - feet[0]).powi(2) + (np[2] - feet[2]).powi(2);
        if h2 + dy * dy > 900.0 || dy.abs() > 4.0 { return false; }
        if dy.abs() > self.slope_dy && dy.abs().atan2(h2.sqrt()) > self.max_slope { return false; }
        if !self.bounds { return true; }
        self.bounds_test(feet, np, false, false).0 == 1
    }

    /// `NDrone2_MoveTestFromNode` 0x1554a8 (node → pos) with the hit out the dest pull-back asks
    /// for: the 3D reach (dist² ≤ 900, DAT_002c7954), |dy| ≤ 4.0 (DAT_002c794c) and the slope band,
    /// then `AINetwork_BoundsTest` with the hit pointer set and the near arm off [M 0x1554a8:31-53;
    /// the AlterDest call site 0x156088 passes t0 = the stack hit, t1 = 0, t2 = 1]. −1 = the line
    /// crosses a boundary (the nearest crossing comes back), 1 = clear, 0 = out of reach.
    /// The BoundsTest runs on cels: A = the node's MAPNODE+0xC cel (a0/a1 = node+0x10 / node+0xC),
    /// B = the position's CelPos+0x10 cel (a3) [M 0x1554a8 disasm 0x1555bc-0x1555d8] — see
    /// [`Network::bounds_test_cels`].
    /// The out flag (7th argument: t2 = sp+0x10 when the last argument is set, cleared by the
    /// `sb zero,0x10(sp)` in the jal's delay slot, then `lb` + `movn v0,zero` [M disasm
    /// 0x1555b0-0x1555e4]) can never zero the result on the shipped game: `AINetwork_BoundsTest`
    /// 0x157d80 never reads t2 (no instruction in 0x157d80-0x158138 names $10; its arguments are
    /// spilled from a0-a3/t0/t1 only, and no callee is handed t2 [M disasm]), so the byte stays 0.
    pub fn move_test_from_node_hit(&self, world: &CollisionWorld, np: V3, np_cel: Option<usize>, pos: V3, pos_cel: Option<usize>) -> (i32, Option<V3>) {
        let dy = pos[1] - np[1];
        let h2 = (pos[0] - np[0]).powi(2) + (pos[2] - np[2]).powi(2);
        if h2 + dy * dy > 900.0 || dy.abs() > 4.0 { return (0, None); }
        if dy.abs() > self.slope_dy && dy.abs().atan2(h2.sqrt()) > self.max_slope { return (0, None); }
        if !self.bounds { return (1, None); }
        self.bounds_test_cels(world, np, np_cel, pos, pos_cel, false, true)
    }

    /// `AINetwork_BoundsTest` 0x157d80 on the cel graph [M disasm 0x157d80-0x158138]: a null A cel
    /// answers 0 (0x157e48); `Collide_StraddleCels` walks the 0x201 ray A+1 -> B+1 (both y + 1.0
    /// [M 0x157e0c-0x157e30]) from A's cel, and B's cel must be among the reached cels or the
    /// answer is 0 (0x157e64-0x157eb8); then EACH reached cel's own +0x34 wall list is tested
    /// (head-inserted by `AIBounds_Prepare` 0x1d3008, so newest first; the walk follows link +0xC
    /// while post A's cel is that cel, else +0x10 while post B's is [M 0x1580b4-0x1580dc]). A wall
    /// on no reached cel's list is never tested, so where a wall's posts sit in cels the ray does
    /// not reach, the line passes it. Without the hit pointer a crossing answers 0 at once
    /// (0x157f88); with it the answer is -1 and the nearest crossing comes back. The near arm
    /// (t1 set, no hit pointer) skips a wall when either post is within 0.4 (squared <= 0.16:
    /// `c.olt.s 0.16, d` keeps testing only above) of B or A, as written. A world without a cel
    /// graph (unit tests) takes the flat [`Network::bounds_test`].
    #[allow(clippy::too_many_arguments)]
    pub fn bounds_test_cels(&self, world: &CollisionWorld, a: V3, a_cel: Option<usize>, b: V3, b_cel: Option<usize>, near: bool, want_hit: bool) -> (i32, Option<V3>) {
        if !world.has_scope() { return self.bounds_test(a, b, near, want_hit); }
        let Some(ac) = a_cel else { return (0, None) };
        let Some(cels) = world.ray_cels(ac, [a[0], a[1] + 1.0, a[2]], [b[0], b[1] + 1.0, b[2]]) else { return (0, None) };
        if !b_cel.is_some_and(|bc| cels.contains(&bc)) { return (0, None); }
        let mut best: Option<(f32, V3)> = None;
        for &c in &cels {
            for w in self.walls.iter().rev().filter(|w| w.cels[0] == Some(c) || w.cels[1] == Some(c)) {
                if let Some(i) = intersects(w, a, b) {
                    if !want_hit { return (0, None); }
                    let d = dist3([i[0], a[1], i[2]], a);
                    if best.is_none_or(|(bd, _)| d < bd) { best = Some((d, [i[0], w.a[1], i[2]])) }
                    continue;
                }
                if near && !want_hit {
                    let close = |p: V3| ((p[0] - a[0]).powi(2) + (p[2] - a[2]).powi(2) <= 0.16) || ((p[0] - b[0]).powi(2) + (p[2] - b[2]).powi(2) <= 0.16);
                    if close(w.a) || close(w.b) { continue; }
                    let pa = closest_on_segment(a, b, w.a);
                    let pb = closest_on_segment(a, b, w.b);
                    let da2 = (pa[0] - w.a[0]).powi(2) + (pa[2] - w.a[2]).powi(2);
                    let db = ((pb[0] - w.b[0]).powi(2) + (pb[2] - w.b[2]).powi(2)).sqrt();
                    if (da2 < 0.16 && (pa[1] - w.a[1]).abs() < 2.0) || (db < 0.16 && (pb[1] - w.a[1]).abs() < 2.0) { return (0, None); }
                }
            }
        }
        match best { Some((_, h)) => (-1, Some(h)), None => (1, None) }
    }

    /// `AINetwork_BoundsTest` over every wall (one cel).
    pub fn bounds_test(&self, a: V3, b: V3, near: bool, want_hit: bool) -> (i32, Option<V3>) {
        let mut best: Option<(f32, V3)> = None;
        for w in &self.walls {
            if let Some(i) = intersects(w, a, b) {
                if !want_hit { return (0, None); }
                let d = dist3([i[0], a[1], i[2]], a);
                if best.is_none_or(|(bd, _)| d < bd) { best = Some((d, [i[0], w.a[1], i[2]])) }
                continue;
            }
            if near && !want_hit {
                let close = |p: V3| ((p[0] - a[0]).powi(2) + (p[2] - a[2]).powi(2) < 0.16) || ((p[0] - b[0]).powi(2) + (p[2] - b[2]).powi(2) < 0.16);
                if close(w.a) || close(w.b) { continue; }
                let pa = closest_on_segment(a, b, w.a);
                let pb = closest_on_segment(a, b, w.b);
                // As written: post a compares a squared distance, post b a plain one (both against 0.16).
                let da2 = (pa[0] - w.a[0]).powi(2) + (pa[2] - w.a[2]).powi(2);
                let db = ((pb[0] - w.b[0]).powi(2) + (pb[2] - w.b[2]).powi(2)).sqrt();
                if (da2 < 0.16 && (pa[1] - w.a[1]).abs() < 2.0) || (db < 0.16 && (pb[1] - w.a[1]).abs() < 2.0) { return (0, None); }
            }
        }
        match best { Some((_, h)) => (-1, Some(h)), None => (1, None) }
    }

    /// `AINetwork_BoundsNodeTest(r, A, B)`: posts only.
    pub fn bounds_node_test(&self, r: f32, a: V3, b: V3) -> bool {
        let r2 = r * r;
        for w in &self.walls {
            for n in [w.a, w.b] {
                let near_end = |p: V3| (n[0] - p[0]).powi(2) + (n[1] - p[1]).powi(2) + (n[2] - p[2]).powi(2) < 1.3 * r2;
                let thr = if near_end(a) || near_end(b) { 0.5 * r2 } else { r2 };
                let p = closest_on_segment(a, b, n);
                if (p[0] - n[0]).powi(2) + (p[1] - n[1]).powi(2) + (p[2] - n[2]).powi(2) < thr && (p[1] - n[1]).abs() < 2.0 { return false; }
            }
        }
        true
    }

    /// `AINetwork_NavPathForPosition`: the path (kind & 0xD = 0) with the node nearest to `pos` (2D); nodes within
    /// 4 units in height stand in for "in the drone's cel", else all.
    pub fn nav_path_for(&self, pos: V3) -> Option<usize> {
        let mut best: Option<(bool, f32, usize)> = None;
        for (pi, p) in self.paths.iter().enumerate().filter(|(_, p)| p.kind & 0xd == 0) {
            for n in &p.nodes {
                let key = ((n.pos[1] - pos[1]).abs() < 4.0, dist2d(n.pos, pos), pi);
                if best.is_none_or(|b| (key.0 && !b.0) || (key.0 == b.0 && key.1 < b.1)) { best = Some(key) }
            }
        }
        best.map(|b| b.2)
    }

    /// `AINetwork_NavPathForPosition(pos, cel, 1)`: the reachable form [M 0x158488]. The cel pass
    /// keeps a node only when it is nearer than the best so far AND `NDrone2_MoveTest(pos, node, 0,
    /// 0, 0, 0)` 0x155330 passes (the flag-0 form: the slope/height/distance gates plus the
    /// boundary test, no collision ray — `node_scan_ok`); with no such node the all-paths pass
    /// runs WITHOUT the test, nearest node by 2D distance. The cel stands in as `nav_path_for`'s
    /// 4-unit height band.
    pub fn nav_path_for_reachable(&self, pos: V3) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (pi, p) in self.paths.iter().enumerate().filter(|(_, p)| p.kind & 0xd == 0) {
            for n in p.nodes.iter().filter(|n| (n.pos[1] - pos[1]).abs() < 4.0) {
                let d = dist2d(n.pos, pos);
                if best.is_none_or(|b| d < b.0) && self.node_scan_ok(pos, n.pos) { best = Some((d, pi)) }
            }
        }
        if best.is_none() {
            for (pi, p) in self.paths.iter().enumerate().filter(|(_, p)| p.kind & 0xd == 0) {
                for n in &p.nodes {
                    let d = dist2d(n.pos, pos);
                    if best.is_none_or(|b| d < b.0) { best = Some((d, pi)) }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// `AINetwork_NodeSearchCel` (0x156e18) candidates: the path's nodes in the box (±√r² or ±15 in x/z, ±2 in y) with dist2D ≤ r²
    /// (the linear distance against r², as written), nearest first; equal distances keep reverse file order. The game
    /// walks the per-cel node lists (`AINodeSearch+2` = the cel); this port is one cel [S deviation — the header note].
    /// Driven by `AINetwork_NodesForPosition` 0x1586a8 / `AINetwork_DoAStarPath` 0x1571b0 / `AINetwork_EmitPath`
    /// 0x158cf8 / `AINetwork_NodeSearch` 0x15aa88.
    fn candidates(&self, path: usize, pos: V3, r2: f32) -> Vec<usize> {
        let half = if r2 > 0.0 { r2.sqrt() } else { 15.0 };
        let p = &self.paths[path];
        let mut c: Vec<(f32, usize)> = (0..p.nodes.len()).rev().filter_map(|i| {
            let n = p.nodes[i].pos;
            let inside = (n[0] - pos[0]).abs() <= half && (n[2] - pos[2]).abs() <= half && (n[1] - pos[1]).abs() <= 2.0;
            let d = dist2d(n, pos);
            (inside && (r2 <= 0.0 || d <= r2)).then_some((d, i))
        }).collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        c.into_iter().map(|(_, i)| i).collect()
    }

    /// `AINetwork_NodesForPosition` for one path (mode 0): the first candidate with
    /// `NDrone2_MoveTestFromNode` 0x1554a8 (node → pos, via `AINetwork_NodeSearchCel` 0x156e18:127-144's
    /// mode-0 arm) = 1 is found; the first failure is the fallback.
    /// `AINetwork_NodesForPosition` + `AINetwork_BuildAITarget` (0x15ac78) — the drone-alert
    /// target node set; also the port form of `NDrone2_NearestNode` (0x1558d8) / `NearestNodeDCV`
    /// (0x155958)'s nearest-node ask.
    pub fn target_nodes(&self, world: &CollisionWorld, path: usize, pos: V3, r2: f32) -> TargetNodes {
        self.target_nodes_in(world, path, pos, r2, None)
    }

    /// `target_nodes` restricted to the nodes filed under room cel `cel`. `AINetwork_NodesForPosition`
    /// 0x1586a8 searches the CelPos's own cel: `AINetwork_NodeSearchCel` 0x156e18 walks
    /// `cel+0x24` (the `AIPath_Link2Cel` list) and returns 0 at once for a null cel; the no-hit
    /// retry over `cel+0x28` [M 0x1587dc-0x158858] hands NodeSearchCel the same search block, so it
    /// re-walks the same cel. A position whose cel holds no node of the path gives neither a found
    /// node nor a fallback, and `AINetwork_DoAStarPath` then returns 4 [M 0x1571b0:52-68].
    /// `cel = None` keeps the one-cel search (the port's flat worlds and an unlinked player).
    pub fn target_nodes_in(&self, world: &CollisionWorld, path: usize, pos: V3, r2: f32, cel: Option<usize>) -> TargetNodes {
        let mut t = TargetNodes::default();
        for i in self.candidates(path, pos, r2) {
            if cel.is_some() && self.paths[path].nodes[i].cel != cel { continue; }
            if self.move_test(world, self.paths[path].nodes[i].pos, pos, false, false).0 == 1 { t.found = Some(i as u16); break; }
            if t.fallback.is_none() { t.fallback = Some(i as u16) }
        }
        t
    }

    /// `AINetwork_DoAStarPath` from `start` toward `dest` whose goal nodes are `goal`; `used` = link used-counts
    /// this frame. Returns (0 real goal / 1 fallback goal, node list, link list) or the failure code (4, 5, 6).
    /// `AINetwork_DoAStarPath` 0x1571b0. The door-link gate [M 0x1571b0:262-271]: expanding from a
    /// node that carries a bound door (MAPNODE+0x28, `NDrone_InitDoorNodes` 0x139a70) to a
    /// neighbour, when BOTH are door-type (+4 & 2) and `Door_IsLocked` 0x136810 reports the
    /// expanding node's door locked, the link is rejected. `locked(path, node)` answers "this
    /// node's bound door is locked" (the drones lend it per tick from `Doors::is_locked`).
    /// (`AINetwork_EmitPath` 0x158cf8:233 and `AINetwork_Emitter_GetNodeAtDistance` 0x159268:177
    /// carry the same gate; not wired here.)
    /// `start_cel`: the start CelPos's cel (route+0x30 = the drone's obj+0x20, written by
    /// `AINetwork_CalcRoute` 0x156ba8). The start search is `AINetwork_NodeSearchCel` 0x156e18 on
    /// that CelPos: it walks only that cel's +0x24 node list (null cel: no node at all), and the
    /// A*'s retry over the cel's +0x28 list hands it the same search block, so it re-walks the same
    /// cel [M disasm 0x1572f0-0x1573b8: a0 = sp+0x60 both times, no store to the block between].
    /// No start node in the drone's own cel answers 5 [M 0x1573ac-0x1573b8], which the chase takes
    /// to `DSTATE_DroneStuck` 0x7f. `None` keeps the one-cel search (flat worlds, an unlinked drone).
    #[allow(clippy::too_many_arguments)]
    pub fn astar(&self, world: &CollisionWorld, path: usize, start: V3, start_cel: Option<usize>, dest: V3, goal: &TargetNodes, used: &[u16], locked: &dyn Fn(usize, u16) -> bool) -> Result<(u8, Vec<u16>, Vec<u16>), u8> {
        let p = &self.paths[path];
        let (goal_node, result) = match (goal.found, goal.fallback) { (Some(g), _) => (g, 0), (None, Some(g)) => (g, 1), _ => return Err(4) };
        const OPEN: u32 = 0x4000_0000;
        let n = p.nodes.len();
        let (mut flags, mut g, mut f) = (vec![0u32; n], vec![0f32; n], vec![0f32; n]);
        let mut parent: Vec<Option<(u16, u16)>> = vec![None; n];
        let mut open: Vec<usize> = Vec::new();
        // Start node: the first candidate (box ±25) reachable from the start — the game's
        // `NDrone2_MoveTestToNode` 0x155620 (pos → node) probe, the -1 result ending the scan
        // [M AINetwork_NodeSearchCel 0x156e18:147-176, the mode-1 arm its A* caller drives].
        let mut started = false;
        for i in self.candidates(path, start, 625.0) {
            if start_cel.is_some() && p.nodes[i].cel != start_cel { continue; }
            match self.move_test(world, start, p.nodes[i].pos, false, false).0 {
                1 => {
                    g[i] = dist2d(start, p.nodes[i].pos);
                    f[i] = g[i] + dist2d(p.nodes[i].pos, dest);
                    flags[i] |= OPEN;
                    open.push(i);
                    started = true;
                    break;
                }
                -1 => break,
                _ => {}
            }
        }
        if !started { return Err(5); }
        while !open.is_empty() {
            let cur = open.remove(0);
            flags[cur] &= !OPEN;
            if cur == goal_node as usize {
                let (mut nodes, mut links) = (vec![cur as u16], Vec::new());
                let mut k = cur;
                while let Some((pn, l)) = parent[k] {
                    links.push(l);
                    nodes.push(pn);
                    k = pn as usize;
                    if nodes.len() > n { break; }
                }
                nodes.reverse();
                links.reverse();
                return Ok((result, nodes, links));
            }
            for &li in &p.adj[cur] {
                let l = &p.links[li as usize];
                let nb = if l.a as usize == cur { l.b } else { l.a } as usize;
                if p.nodes[cur].flags & 2 != 0 && p.nodes[nb].flags & 2 != 0 && locked(path, cur as u16) { continue; }
                let cost = g[cur] + l.len * (used.get(li as usize).copied().unwrap_or(0) as f32 + 1.0);
                if flags[nb] & 0xC000_0000 != 0 && g[nb] <= cost { continue; }
                parent[nb] = Some((cur as u16, li));
                g[nb] = cost;
                f[nb] = cost + dist2d(p.nodes[nb].pos, dest);
                if flags[nb] & OPEN == 0 {
                    let at = open.iter().position(|&o| f[o] > f[nb]).unwrap_or(open.len());
                    open.insert(at, nb);
                    flags[nb] |= OPEN;
                }
            }
            // As built: the expanded node is marked with the open bit (never re-queued, g/parent still writable).
            flags[cur] |= OPEN;
        }
        Err(6)
    }
}

impl Network {
    /// `AINetwork_NodeSearch` (mode 1, limit 625): the first node (nearest first, 2D) reachable from `pos`
    /// — `NDrone2_MoveTestToNode` 0x155620 (pos → node) per candidate, the −1 result stopping the scan
    /// [M 0x156e18:147-176].
    pub fn node_from(&self, world: &CollisionWorld, path: usize, pos: V3) -> Option<u16> {
        for i in self.candidates(path, pos, 625.0) {
            match self.move_test(world, pos, self.paths[path].nodes[i].pos, false, false).0 {
                1 => return Some(i as u16),
                -1 => return None,
                _ => {}
            }
        }
        None
    }

    /// `AINetwork_EmitPath(limit 255)` (0x158cf8): path distances from `pos` to every node of `path` (a flood from the
    /// first reachable node, link cost len × (used + 1), the same list quirks as A*), stored as bytes:
    /// trunc(g × 255 / 256) capped at 254, 0xFF = not reached.
    /// The MP callers route through here: `MP_Pickup_PostLoadInit` 0x18b578 emits path 0 for a
    /// registered pickup's emitter (the bots' route-in check) and `MP_PostLoadInitObjExt`
    /// 0x18b848 the same for a mode object's ext [M 0x18b578:5-14, 0x18b848:5-9].
    /// The `AIEmitter` scratch walk (`AINetwork_InitEmitter2` 0x15b2b8 / `AllocEmitter` 0x15b390 /
    /// `FreeEmitter` 0x15b3d8) — the port allocates per-drone scratch instead of the game's shared
    /// emitter pool at 0x29aa20 [S deviation, drone.rs links_used].
    pub fn emit(&self, world: &CollisionWorld, path: usize, pos: V3) -> Vec<u8> {
        let p = &self.paths[path];
        let n = p.nodes.len();
        const OPEN: u32 = 0x4000_0000;
        let (mut flags, mut g) = (vec![0u32; n], vec![255.0f32; n]);
        let Some(start) = self.node_from(world, path, pos) else { return vec![0xff; n] };
        let s = start as usize;
        g[s] = dist2d(pos, p.nodes[s].pos);
        flags[s] |= OPEN;
        let mut open = vec![s];
        while !open.is_empty() {
            let cur = open.remove(0);
            flags[cur] &= !OPEN;
            for &li in &p.adj[cur] {
                let l = &p.links[li as usize];
                let nb = if l.a as usize == cur { l.b } else { l.a } as usize;
                let cost = g[cur] + l.len;
                if cost > 255.0 { continue; }
                if flags[nb] & 0xC000_0000 != 0 && g[nb] <= cost { continue; }
                g[nb] = cost;
                if flags[nb] & OPEN == 0 {
                    let at = open.iter().position(|&o| g[o] > cost).unwrap_or(open.len());
                    open.insert(at, nb);
                    flags[nb] |= OPEN;
                }
            }
            flags[cur] |= OPEN;
        }
        g.iter().map(|&v| if v == 255.0 { 0xff } else { ((v / 256.0).abs() * 255.0).min(254.0) as u8 }).collect()
    }
}

/// Goal nodes of a target in one path (`AITarget` found / fallback flags).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TargetNodes { pub found: Option<u16>, pub fallback: Option<u16> }

/// The game's per-link flag halfword (`MAPLINK+4`): the dynamic hazard flags 0x100 / 0x200
/// (`AINetwork_SetLinksFlagInCircle` 0x15b548) and the creep marker 0x10 (`LinkCreep_ForNodes`
/// 0x159810). The game keeps them on the shared links array next to the used counter (`MAPLINK+6`,
/// the port's `used` slices); the port mirrors the same per-path slices swapped into the active
/// drone (`Drones.link_flags` / `Drone.link_flags`).
pub type LinkFlags = Vec<Vec<u16>>;

impl Network {
    /// `AINetwork_ClearLinkFlags(mask)` (0x15b498): clear `mask` from every link of every path. The
    /// game's walk also zeroes each link's used counter in the same pass [M 0x15b498:24-27]; the
    /// port resets those in the `Drones.used` rebuild at the InitComms pass (drone.rs).
    pub fn clear_link_flags(&self, flags: &mut LinkFlags, mask: u16) {
        for fl in flags.iter_mut() { for f in fl.iter_mut() { *f &= !mask; } }
    }

    /// `AINetwork_SetLinksFlagInCircle(pos, net, radius, set, clear)` (0x15b548, float in f12, masks
    /// in a2/a3 — call sites 0x138d58/0x138ddc/0x138e4c): clear `clear` from EVERY link first (when
    /// non-zero [M 0x15b548:31-33]), then set `set` on each link whose height range overlaps
    /// pos.y ± 2 [M 0x15b548:51-63] and whose closest point on the segment is within `radius`
    /// squared, 2D [M 0x15b548:65-77]. Walks every path (the game loops the per-cel networks at
    /// 0x2c7964; the port is one cel — the header's deviation note).
    pub fn set_links_flag_in_circle(&self, flags: &mut LinkFlags, pos: V3, radius: f32, set: u16, clear: u16) {
        if clear != 0 { self.clear_link_flags(flags, clear); }
        for (p, fl) in self.paths.iter().zip(flags.iter_mut()) {
            for (li, l) in p.links.iter().enumerate() {
                let (a, b) = (p.nodes[l.a as usize].pos, p.nodes[l.b as usize].pos);
                let (lo, hi) = if a[1] < b[1] { (a[1], b[1]) } else { (b[1], a[1]) };
                if lo > pos[1] + 2.0 || pos[1] - 2.0 > hi { continue; }
                let q = closest_on_segment(a, b, pos);
                if (q[0] - pos[0]).powi(2) + (q[2] - pos[2]).powi(2) <= radius * radius { fl[li] |= set; }
            }
        }
    }
}

fn closest_on_segment(a: V3, b: V3, p: V3) -> V3 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if len2 <= 0.0 { return a; }
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2).clamp(0.0, 1.0);
    lerp(a, b, t)
}

/// `AINetwork_LineIntersectsBoundry` (0x157990): 2D intersection of the segment A→B with the wall; hit when the
/// segment's height there is within [wall − 2.4, wall + height]. With `adjust`, a segment more than 2 above the wall
/// sets both post heights to its height − 0.5 (as written). Returns the intersection point.
fn intersects(w: &Wall, a: V3, b: V3) -> Option<V3> { intersect_adjust(&mut w.clone(), a, b, false) }

impl Network {
    /// `AINetwork_FurthestPosition(A, B)` (0x15a8d8): the intersection of the segment A→B with any boundary wall (no
    /// flag filter) nearest to A, at post a's height.
    pub fn first_wall_hit(&self, a: V3, b: V3) -> Option<V3> {
        let mut best: Option<(f32, V3)> = None;
        for w in &self.walls {
            if let Some(i) = intersects(w, a, b) {
                let d = ((i[0] - a[0]).powi(2) + (i[2] - a[2]).powi(2)).sqrt();
                if best.is_none_or(|(bd, _)| d < bd) { best = Some((d, [i[0], w.a[1], i[2]])) }
            }
        }
        best.map(|b| b.1)
    }
}

/// The port's form of the game's boundary-crossing test — `AINetwork_LineIntersectsBoundry`
/// 0x157990:82's per-wall pass, whose inner 2D segment intersection is
/// `vecutil_intersect_line_line_2d` 0x1e0aa8 (x-range then z-range early rejects, the
/// cross-product sign tests, the `|den| <= 0.0002` parallel arm returning 1 without a point
/// [M 0x1e0aa8:14-100]; the port folds the range rejections into the t/u clamp and treats
/// parallel as no hit — U-030) [S].
fn intersect_adjust(w: &mut Wall, a: V3, b: V3, adjust: bool) -> Option<V3> {
    let (r, s) = ([b[0] - a[0], b[2] - a[2]], [w.b[0] - w.a[0], w.b[2] - w.a[2]]);
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-12 { return None; } // parallel: the game returns 1 without a point (U-030); treated as no hit
    let q = [w.a[0] - a[0], w.a[2] - a[2]];
    let t = (q[0] * s[1] - q[1] * s[0]) / den;
    let u = (q[0] * r[1] - q[1] * r[0]) / den;
    if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) { return None; }
    let i = [a[0] + r[0] * t, 0.0, a[2] + r[1] * t];
    let y_line = a[1] + (b[1] - a[1]) * t;
    let y_wall = w.a[1] + (w.b[1] - w.a[1]) * u;
    let h_wall = w.ha + (w.hb - w.ha) * u;
    if adjust && y_line - y_wall > 2.0 { w.ha = y_line - 0.5; w.hb = y_line - 0.5; }
    (y_wall - 2.4 <= y_line && y_line <= y_wall + h_wall).then_some([i[0], y_line, i[2]])
}


// ---- routes ---------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteMode { OneWay, OneWayEnd, Loop }

/// The link creep (`route+0xA0..`): from `a` toward `b` in `steps` steps of `vec`.
#[derive(Clone, Debug, Default)]
pub struct Creep { pub a: V3, pub b: V3, pub vec: V3, pub step: i32, pub steps: i32, pub special: Option<u16> }

impl Creep {
    /// `LinkCreep_CalcToRouteEnd` (0x159cc8, from `AINetwork_CalcRoute` 0x156ba8) + `LinkCreep_ForNodes`
    /// (0x159810): steps of 0.4 (trunc(trunc(|d|) × 2.5) [M 0x159cc8:24-31]), or one step of d when |d| ≤ 0.4;
    /// `+0xb0` (the step index) = 0, `+0xa0` (active) = 1. The game's `LinkCreep_Dest` then takes the step
    /// position through `build_FindCel` — this port is one cel, so the dest is the plain offset [S deviation].
    fn new(a: V3, b: V3, special: Option<u16>) -> Creep {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let (vec, steps) = if len > 0.4 { (d.map(|x| x * 0.4 / len), (len.trunc() * 2.5).trunc() as i32) } else { (d, 1) };
        Creep { a, b, vec, step: 0, steps, special }
    }
    /// `LinkCreep_Dest` (0x15b420): the creep's k-th step point — `vec × (step + k)` offset from the route start
    /// (`+0xd0`), stored through `build_FindCel` (the port is one cel — the plain offset [S deviation,
    /// `Creep::new`]).
    fn point(&self, k: i32) -> V3 { [self.a[0] + self.vec[0] * k as f32, self.a[1] + self.vec[1] * k as f32, self.a[2] + self.vec[2] * k as f32] }
}

/// `AIRoute`.
#[derive(Clone, Debug)]
pub struct Route {
    pub path: usize,
    pub mode: RouteMode,
    pub nodes: Vec<u16>,
    /// Links between consecutive nodes (for the used-counts).
    pub links: Vec<u16>,
    pub index: i32,
    pub start: V3,
    pub dest: V3,
    /// Current move target (`route+0x60`, copied to `Drone+0x670`).
    pub target: V3,
    pub remaining: f32,
    pub radius: f32,
    pub lookahead: f32,
    pub creep: Creep,
    /// The player-target stamp the route was computed for (`route+8`).
    pub stamp: u32,
    /// The destination's cel (`route+0x50`, the CelPos at +0x40): the target object's linked cel
    /// (`AINetwork_SetupRouteToObject` 0x158948 tail: `route+0x50 = obj+0x20`); the port takes
    /// `build_FindCel` of the destination [S]. After a pull-back, `NDrone2_FindCel` of the new
    /// destination [M 0x156088].
    pub dest_cel: Option<usize>,
    /// The route's u16 flag word `route+0`; only bit 0x40 (the pull-back,
    /// `AINetwork_AlterDestFor_DROUTE_Nearest` 0x156088) is modelled. Setup clears it
    /// (`& 0xffbf`, `AINetwork_SetupRouteToObject` 0x158948), as the port's fresh `Route` does,
    /// and no code reads it [M: a scan of every lb/lh/lw/lbu/lhu at offset 0, 0x860 (the combat
    /// route) and 0x970 (the mission route) followed within five instructions by an `andi`
    /// keeping 0x40 finds only `AINetwork_InvalidateRoute`'s `& 0xffef`, `NDrone2_InitAIPath`'s
    /// `& 0xfff8` and two cover-node reads].
    pub flags: u16,
}

/// `AINetwork_FollowRoute` results.
pub mod follow {
    pub const MOVING: u8 = 0;
    pub const DIRECT: u8 = 2;
    pub const ARRIVED: u8 = 3;
    pub const NO_PATH: u8 = 7;
    /// The blocked follow: `AINetwork_FollowRoute` 0x15b110 returns 0xc when the route's byte +2 is
    /// set, else 9 [M disasm 0x15b1a8-0x15b1cc]. No instruction in ACTION.ELF stores to that byte
    /// (no `sb`/`sh` at +2 of a route, none at drone +0x862 / +0x972, the combat and mission routes;
    /// the only `sh` at +0x860 / +0x970 write the flag half-word +0) [M disasm scan], and it reads 0
    /// on every drone of the ten EE snapshots in work/ (07000001/02/05) [L], so the game's blocked
    /// code is 9. That matters at the callers: `NDrone2_MoveToObject` 0x151618 and
    /// `NDrone2_MoveToGoalPosition` 0x1517d8 keep only 0xc and turn 9 into 0 (moving), so a
    /// blocked chaser or goal-runner keeps its move anim instead of stopping to aim.
    pub const BLOCKED: u8 = 9;
}

impl Route {
    /// A fresh route replaces the game's `AINetwork_ResetRoute` (0x15aa00): the field resets — the link/used
    /// walk over the old route (`+0x41` count loop, the decompiler dropped the body), mode byte `+4 = 0xb`, the
    /// node index / link index / `+0x80` target word to 0xffff, the stamps `+0xf8`/`+0xfc` to the new object and
    /// flags cleared [M 0x15aa00] — are the zero fields of this constructor; the port drops the whole `AIRoute`
    /// (`croute = None`, e.g. `find_safety_from_scary_object`'s "ResetRoute + InvalidateRoute [M 0x152250:128-129]")
    /// and builds a new one.
    fn new(path: usize, mode: RouteMode, nodes: Vec<u16>, links: Vec<u16>, start: V3, dest: V3) -> Route {
        Route { path, mode, nodes, links, index: 0, start, dest, target: start, remaining: 0.0, radius: 2.0, lookahead: 2.0, creep: Creep::default(), stamp: 0, dest_cel: None, flags: 0 }
    }

    /// `NDrone2_InitAIPath` from `first`: the node list follows the links (a 2-link node leaves by the link not
    /// leading back; the first node of a kind-4 path without 0x10 leaves by its second link; others re-append
    /// themselves) until it holds the path's node count. Mode 2 for patrol paths, else 1.
    /// Mission routes (kind & 8, the CivilianMission / prop-0x1D class) walk an OPEN chain: a 1-link FIRST node
    /// leaves by its single link, and the walk STOPS at the first later node without two links [M InitAIPath
    /// 0x153720: the `path+8 & 8` branch — `(cVar1 == 1) && (count == 1)` leaves by the one link, any other
    /// ≠2-link node jumps to the build-done label]. Re-appending the node there (the old behaviour) collapsed
    /// every endpoint chain to one node — the guests "arrived" where they stood.
    pub fn for_path(net: &Network, path: usize, first: u16) -> Route {
        let p = &net.paths[path];
        let mut nodes = vec![first];
        let mut links = Vec::new();
        let mut prev: Option<u16> = None;
        let mut cur = first;
        while nodes.len() < p.nodes.len() {
            let adj = &p.adj[cur as usize];
            let mut next = None;
            if adj.len() == 2 {
                let pick = if nodes.len() == 1 && p.kind & 4 != 0 && p.kind & 0x10 == 0 { Some(adj[1]) } else {
                    adj.iter().copied().find(|&li| { let l = &p.links[li as usize]; let o = if l.a == cur { l.b } else { l.a }; Some(o) != prev })
                };
                if let Some(li) = pick { let l = &p.links[li as usize]; next = Some((if l.a == cur { l.b } else { l.a }, li)); }
            } else if adj.len() == 1 && nodes.len() == 1 {
                let li = adj[0];
                let l = &p.links[li as usize];
                next = Some((if l.a == cur { l.b } else { l.a }, li));
            }
            match next {
                Some((o, li)) => { prev = Some(cur); cur = o; nodes.push(o); links.push(li); }
                // ≠2 links past the first node: the chain ends here (the game's build-done jump). *suggested*
                // for the non-kind-8 reading — the ported levels' kind-4 patrols are 2-link loops, so this only
                // changes the mission chains the fix targets.
                None => break,
            }
        }
        let mode = if p.kind & 4 != 0 { RouteMode::Loop } else { RouteMode::OneWayEnd };
        let first_pos = p.nodes[first as usize].pos;
        let mut r = Route::new(path, mode, nodes, links, first_pos, first_pos);
        // Mode 1's end point (+0x9B0): the last node + 0.5 × the last segment's direction.
        if let [.., x, y] = r.nodes[..] {
            let (a, b) = (p.nodes[x as usize].pos, p.nodes[y as usize].pos);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            r.dest = [b[0] + 0.5 * d[0] / l, b[1] + 0.5 * d[1] / l, b[2] + 0.5 * d[2] / l];
            // The same branch writes the arrival threshold route+0x8C (drone+0x9FC) = 0.5
            // [M NDrone2_InitAIPath 0x153720:113], the value AINetwork_FollowRoute compares the
            // remaining distance against [M 0x15b110: `+0x8C <= distance` keeps following]. With
            // the constructor's 2.0 a mission route "arrived" 1.5 short of its end (07000014's
            // released guards then took ENEMY_MISSION's arrival arm into combat).
            r.radius = 0.5;
        }
        r.calc(net, 0);
        r.target = r.creep.a;
        r
    }

    /// A combat route to `dest` (`AINetwork_CalcRoute`): direct when `MoveTest(start, dest, near)` passes, else A* +
    /// `OptimiseRoute`. Err = the failure code (4/5/6/8).
    /// `AINetwork_SetupRouteToObject` (0x158948) / `AINetwork_SetupRouteToPosition` (0x158b10) /
    /// `AINetwork_CalcRouteToObject` (0x15aee8, via `NDrone2_MoveToObject` 0x151618) — the port's
    /// single route build. A fallback-goal route (the A*'s result 1: no goal node reaches the
    /// destination) then runs `AINetwork_AlterDestFor_DROUTE_Nearest` 0x156088 — both callers
    /// call it on `CalcRoute == 1` [M 0x15afa8-0x15afb4, 0x15afe0:33-35] — see
    /// [`Route::alter_dest_nearest`].
    pub fn to_position(net: &Network, world: &CollisionWorld, path: Option<usize>, start: V3, dest: V3, goal: &TargetNodes, used: &[u16], locked: &dyn Fn(usize, u16) -> bool) -> Result<(u8, Route), u8> {
        Self::to_position_cel(net, world, path, start, None, dest, goal, used, locked)
    }

    /// [`Route::to_position`] with the start CelPos's cel (the drone's obj+0x20), which the A*'s
    /// start-node search is confined to (see [`Network::astar`]).
    #[allow(clippy::too_many_arguments)]
    pub fn to_position_cel(net: &Network, world: &CollisionWorld, path: Option<usize>, start: V3, start_cel: Option<usize>, dest: V3, goal: &TargetNodes, used: &[u16], locked: &dyn Fn(usize, u16) -> bool) -> Result<(u8, Route), u8> {
        if net.move_test(world, start, dest, true, false).0 == 1 {
            let mut r = Route::new(path.unwrap_or(0), RouteMode::OneWay, Vec::new(), Vec::new(), start, dest);
            r.creep = Creep::new(start, dest, None);
            r.target = start;
            return Ok((follow::DIRECT, r));
        }
        let Some(pi) = path.filter(|&p| !net.paths[p].nodes.is_empty()) else { return Err(8) };
        let (res, mut nodes, mut links) = net.astar(world, pi, start, start_cel, dest, goal, used, locked)?;
        // OptimiseRoute 0x156760 (its two `NDrone2_MoveTestToNode` 0x155620 probes): trim the
        // first / last node when the next one is reachable directly.
        let p = &net.paths[pi];
        let pair_ok = |x: u16, y: u16| { let (fx, fy) = (p.nodes[x as usize].flags, p.nodes[y as usize].flags); !((fx & 2 != 0 && fy & 2 != 0) || (fx & 4 != 0 && fy & 4 != 0)) };
        if nodes.len() > 1 && pair_ok(nodes[0], nodes[1]) && net.move_test(world, start, p.nodes[nodes[1] as usize].pos, true, false).0 == 1 {
            nodes.remove(0);
            links.remove(0);
        }
        let n = nodes.len();
        if n > 1 && pair_ok(nodes[n - 2], nodes[n - 1]) && net.move_test(world, dest, p.nodes[nodes[n - 2] as usize].pos, true, false).0 == 1 {
            nodes.pop();
            links.pop();
        }
        let mut r = Route::new(pi, RouteMode::OneWay, nodes, links, start, dest);
        r.dest_cel = world.find_cel(dest);
        r.calc(net, 0);
        r.target = r.creep.a;
        // `CalcRoute` returns OptimiseRoute's pass-through of the A* result [M 0x156760:158], and
        // its `LinkCreep_Calc(route, 0)` runs before the pull-back [M 0x156ba8 tail], as here.
        if res == 1 { r.alter_dest_nearest(net, world); }
        Ok((res, r))
    }

    /// `AINetwork_AlterDestFor_DROUTE_Nearest` 0x156088 [M disasm 0x156088-0x15615c]: the route's
    /// LAST node (`route+0xF0[count−1]`, :0x1560b8-0x1560e4) move-tests to the destination
    /// (`NDrone2_MoveTestFromNode`, the hit out on the stack); when the line crosses a boundary
    /// (−1) the destination becomes the crossing pulled 1.0 back toward that node —
    /// `hit − Vec_Normalise(hit − node)` (two `vsub`s around the jal 0x1e3000). Then the
    /// destination's cel is re-found (`route+0x50 = NDrone2_FindCel(route+0x40)`) and the route's
    /// +0 flag gets 0x40 [M 0x156088:47-52] (`Route::flags`: no reader). So a guard whose target
    /// stands past an AI boundary heads for the boundary just short of it instead of the target
    /// behind it. The move test walks the cels (`bounds_test_cels`): only walls on the cels the
    /// node -> destination ray reaches pull it back. Returns true when the destination moved.
    pub fn alter_dest_nearest(&mut self, net: &Network, world: &CollisionWorld) -> bool {
        let Some(&last) = self.nodes.last() else { return false };
        let node = &net.paths[self.path].nodes[last as usize];
        let np = node.pos;
        let (res, hit) = net.move_test_from_node_hit(world, np, node.cel, self.dest, self.dest_cel);
        let (-1, Some(h)) = (res, hit) else { return false };
        let d = crate::trig::vec_normalise([h[0] - np[0], h[1] - np[1], h[2] - np[2]]);
        self.dest = [h[0] - d[0], h[1] - d[1], h[2] - d[2]];
        self.dest_cel = world.find_cel(self.dest);
        self.flags |= 0x40;
        true
    }

    fn node_pos(&self, net: &Network, k: usize) -> V3 { net.paths[self.path].nodes[self.nodes[k] as usize].pos }

    /// `LinkCreep_Calc(index)`. `pub(crate)`: `Drone::re_find_mission_path` re-creeps the
    /// re-anchored route [M 0x153a30:106, 174].
    pub(crate) fn calc(&mut self, net: &Network, i: i32) {
        let count = self.nodes.len() as i32;
        if count == 0 { self.creep = Creep::new(self.start, self.dest, None); return; }
        let j = match self.mode { RouteMode::Loop => (i + 1).rem_euclid(count), _ => (i + 1).min(count - 1) };
        self.creep = if i < 0 {
            Creep::new(self.start, self.node_pos(net, j as usize), None)
        } else if i == j || i >= count {
            // The last leg (the last node -> the route's dest): `LinkCreep_ForNodes` 0x159810 sets the
            // special hold +0xA1 from the node's flags (& 0xF007F) as on every leg, and on this leg ALSO
            // when the route's flag word & 7 is 1 [M the `param_2 == param_3` arm] - a mission route from
            // `NDrone2_InitAIPath` (the port's OneWayEnd). The Handler then holds the move target on the
            // node until `LinkCreep_AtSpecialNode` 0x159dd0 passes [M 0x15a2c8, the +0xA1 test ahead of Increment] before it creeps on to the
            // dest. [L audits/live-1126-14door/ps2-g3.txt: the 07000014 door walker's target sits on
            // node 6 (-51.069, 41.561) for 63 frames and takes the dest (-51.069, 41.061) at 0.38 from it.]
            let k = i.min(count - 1) as usize;
            let node = self.nodes[k];
            let special = (net.paths[self.path].nodes[node as usize].flags & SPECIAL != 0 || self.mode == RouteMode::OneWayEnd).then_some(node);
            Creep::new(self.node_pos(net, k), self.dest, special)
        } else {
            let node = self.nodes[i as usize];
            let special = (net.paths[self.path].nodes[node as usize].flags & SPECIAL != 0).then_some(node);
            Creep::new(self.node_pos(net, i as usize), self.node_pos(net, j as usize), special)
        };
    }

    /// `AINetwork_SetupNextNode(±1)`.
    /// `AINetwork_RouteNodeOffset` (0x15a820): flag&7 — 2 loops, 3 bounces, else clamp. The flag 3
    /// arm is DEAD on the shipped game: the route's flag word (DCVars+0x970, the AIRoute's first
    /// u16) is written ONLY by `NDrone2_InitAIPath` 0x153720:59-65 — `path+0x80 & 4` clear → 1,
    /// set → 2, never 3 (every other +0x970 writer ORs unrelated bits 0x20/0x80 or only calls
    /// LinkCreep_Calc [M decomp scan: AssignAIPath 0x154190, ReFindMissionPath 0x153a30, the
    /// AllyLead states, DefaultInit, Player_Init]). The port's RouteMode::{OneWayEnd, Loop} are
    /// exactly the game's 1/2 (inert-notes-world census: no on-foot level's data can reach the
    /// bounce either).
    fn next_node(&mut self, net: &Network, dir: i32) {
        let count = self.nodes.len() as i32;
        self.index += dir;
        match self.mode {
            RouteMode::Loop => { if self.index >= count { self.index = 0 } if self.index < 0 { self.index = count - 1 } }
            _ => {
                if self.index >= count {
                    // Past the last node the move target IS the route's destination: the
                    // non-loop arms clamp the index to the count and copy route+0x40 (the dest)
                    // into route+0x60 (the move target), with no creep recalc [M
                    // AINetwork_SetupNextNode 0x159668: `puVar12[0x40] = puVar12[0x41]`, then
                    // `puVar12+0x30 = puVar12+0x20`; LinkCreep_Calc is reached only by the loop
                    // and bounce arms (LAB_001597a4)]. The creep stays finished, so every later
                    // `LinkCreep_Increment` lands here again [M 0x159f28: step >= steps →
                    // SetupNextNode(1)]. The port used to re-creep target → dest in 0.4 steps, and a
                    // last leg of 0.4..1.0 got ZERO steps (trunc(trunc(len) × 2.5) [M 0x159cc8]): the
                    // target never left the last node, so a cover run (arrival 0.5, its in-cover
                    // point 0.8 off the goal) parked 0.55-0.8 short of its goal for thousands of
                    // ticks.
                    self.index = count;
                    self.target = self.dest;
                    self.creep.step = self.creep.step.max(self.creep.steps);
                    return;
                }
                if self.index < -1 { self.index = -1 }
            }
        }
        self.calc(net, self.index);
        self.target = self.creep.a;
    }

    /// `DroneMove_DistanceToNextRouteNode` and `DroneMove_NextRouteAngle`: the next node's 2D distance and the turn
    /// there (between feet → node and node → the one after, or the dest); `None` past the last node.
    /// Deviation (guard-nav-1129): the game reads the 2D distance to the MOVE TARGET (Drone+0x660,
    /// last written by `NDrone2_FollowRoute` 0x155be0 as Dist2D(feet, +0x670) [M disasm
    /// 0x155c84-0x155ca4]) and acos(Normalise(obj pos − move target) · Normalise(creep end − creep
    /// start)) [M 0x154568 disasm]. Swapping the game's pair in made a 07000001 stairwell guard step
    /// off the floor (walkreal_07000001 stairwell test): the step's own root motion has no ledge
    /// test in the port, so the swap waits on that.
    pub fn next_node_turn(&self, net: &Network, feet: V3) -> Option<(f32, f32)> {
        let next = (self.index + 1).max(0) as usize;
        let n = self.node_pos(net, *[next].iter().find(|&&k| k < self.nodes.len())?);
        let after = if next + 1 < self.nodes.len() { self.node_pos(net, next + 1) } else { self.dest };
        let a = crate::trig::atan2_approx(n[0] - feet[0], n[2] - feet[2]);
        let b = crate::trig::atan2_approx(after[0] - n[0], after[2] - n[2]);
        Some((dist2d(feet, n), crate::trig::angle_difference(a, b)))
    }

    /// `GetRouteDistance`.
    /// `AINetwork_GetRouteDistance` — the 3D variant `AINetwork_GetRouteDistance3D` (0x156540).
    pub fn distance(&self, net: &Network, feet: V3) -> f32 {
        let next = (self.index + 1).max(0) as usize;
        if next >= self.nodes.len() { return dist2d(feet, self.dest); }
        let p = &net.paths[self.path];
        let mut d = dist2d(feet, self.node_pos(net, next));
        for &l in self.links.iter().skip(next) { d += p.links[l as usize].len; }
        d + dist2d(self.node_pos(net, self.nodes.len() - 1), self.dest)
    }

    /// `AINetwork_FollowRoute` + `LinkCreep_Handler`: updates the move target. Returns the result code and the node
    /// reached when a special node was reached this tick (`NDrone2_ReachedDestNode`).
    /// `hit_door`: the drone's `+0xBA8` door binding stands. [M 0x15a2c8:67-69] the Handler then
    /// jumps straight to `LinkCreep_Increment` (LAB_0015a410), skipping the bounds flag, the 1.0
    /// escape, `BoundsNodeTest` and `LinkCreep_Decrement`: a drone bound to a door creeps through
    /// its doorway without the blocked test.
    pub fn follow(&mut self, net: &Network, feet: V3, near_pos: &dyn Fn(V3) -> bool, hit_door: bool) -> (u8, Option<u16>) {
        self.remaining = self.distance(net, feet);
        let count = self.nodes.len() as i32;
        if self.index >= count && self.mode != RouteMode::Loop && self.remaining < self.radius { return (follow::ARRIVED, None); }
        let mut reached = None;
        if let Some(node) = self.creep.special {
            let pos = net.paths[self.path].nodes[node as usize].pos;
            self.target = pos;
            // `LinkCreep_AtSpecialNode` 0x159dd0: d < 0.4 → at the node; 0.4 ≤ d < 1.0 →
            // `NDrone2_DroneNearPos` 0x143e68 decides; d ≥ 1.0 → not yet. The old port only had
            // the first tier, so a drone blocked at a closed door (the panel stops the body in
            // the 0.4-1.0 band) never reached its own door node and never opened the door.
            let dd = dist2d(feet, pos);
            if dd >= 0.4 && (dd >= 1.0 || !near_pos(pos)) { return (follow::MOVING, None); }
            self.creep.special = None;
            reached = Some(node);
        }
        // Blocked toward the target: step back (`LinkCreep_Decrement`).
        // [M 0x15a2c8] the Handler gates the whole block check on `Vec_SqDist2D(feet, target) < 1.0`
        // (2D) — within 1.0 of the step point the guard walks, no boundary read.
        // [M 0x15a2c8:67-69] skipped whole while `Drone+0xBA8` (hit_door) stands.
        if !hit_door && net.bounds && (feet[0] - self.target[0]).powi(2) + (feet[2] - self.target[2]).powi(2) >= 1.0
            && !net.bounds_node_test(0.2, feet, self.target) {
            // [M 0x15a148] the step-back's own test carries the same 1.0 escape: within 1.0 of the
            // PREVIOUS step point the game steps back without consulting the boundary posts
            // (`SqDist2D(feet, prev) < 1.0 → clear`).
            let prev = self.creep.point(self.creep.step - 1);
            let near_prev = dist2d(feet, prev) < 1.0;
            if self.creep.step >= 1 && (near_prev || net.bounds_node_test(0.1, feet, prev)) {
                self.creep.step -= 1;
                self.target = self.creep.point(self.creep.step);
                return (follow::MOVING, reached);
            }
            // [M 0x15a148 LinkCreep_Decrement] at creep step 0 the game does NOT hard-block: it calls
            // `AINetwork_SetupNextNode(-1)` — the route steps back one node and `LinkCreep_Calc`
            // re-creeps it, so the drone re-approaches (root motion slides it past grazed corners
            // while the creep holds). Only an index already past the start (`route+0x80 < 0`) fails,
            // and that is what surfaces as the follow's 9/0xc through the route+2 latch [M 0x15b110].
            // (The game's `LinkCreep_Calc(.., back = dir < 1)` flag's backward-creep half is not
            // modelled — the port re-creeps the stepped-back node forward; *suggested*.)
            if self.creep.step == 0 && self.index > 0 {
                self.next_node(net, -1);
                return (follow::MOVING, reached);
            }
            return (follow::BLOCKED, reached);
        }
        // `LinkCreep_Increment` [M 0x159f28]: the next step point q, `Vec_Dist2D(feet, q)`; the
        // boundary read carries the same 1.0 escape as the Handler — `SqDist2D(feet, q) < 1.0 →
        // pass` — and its post-test radius is 0.4 (0x3ecccccd [M :73-74]). A guard
        // walking a pinch between two boundary posts sits at 0.4..1.0 of the next point, where
        // the game advances WITHOUT the post test: without that band the creep never advances
        // and the guard freezes mid-patrol (0700000c drone 15's wedge at (9.30, 12.24, -220.82)).
        if self.creep.step >= self.creep.steps {
            self.next_node(net, 1);
            return (follow::MOVING, reached);
        }
        let q = self.creep.point(self.creep.step + 1);
        let d = dist2d(feet, q);
        if d < self.lookahead {
            let clear = !net.bounds || d * d < 1.0 || net.bounds_node_test(0.4, feet, q);
            if d < 0.4 || clear {
                self.creep.step += 1;
                self.target = q;
            }
        }
        (follow::MOVING, reached)
    }

    /// `AINetwork_UpdateLinksUsedCount` (0x15a490, from `AINetwork_FollowRoute` 0x15b110): every remaining link (from
    /// index − 1) gets its `MAPLINK+6` used counter incremented, so the next drone's A* costs the crowded links
    /// `len × (used + 1)` [M 0x15a490]. The game walks the node chain re-finding each pair's link object; the port
    /// keeps the link list on the Route (`Route::links`) and marks from `index − 1` [S fold].
    pub fn mark_used(&self, used: &mut [u16]) {
        let from = (self.index - 1).max(0) as usize;
        for &l in self.links.iter().skip(from) { if let Some(u) = used.get_mut(l as usize) { *u += 1 } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `AINetwork_SetupNextNode` 0x159668, non-loop arms: past the last node the move target is
    /// the route's destination itself (route+0x40 → route+0x60), not a re-crept leg. A last leg
    /// of 0.4..1.0 creeps in ZERO steps (trunc(trunc(len) × 2.5) [M 0x159cc8]), so the old
    /// re-creep left the target on the last node forever: a goal 0.67 past the node (a cover
    /// run's arrival is 0.5) was never reached. The direct (no-node) route has the same end.
    #[test]
    fn past_the_last_node_the_move_target_is_the_destination() {
        let n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], &[(0, 1)], 2);
        let dest = [10.0, 0.0, 0.67];
        // A one-node route (the cover run's shape): node 1, then the goal 0.67 off it.
        let mut r = Route::new(0, RouteMode::OneWay, vec![1], vec![], [9.0, 0.0, 0.0], dest);
        r.radius = 0.5;
        r.calc(&n, 0);
        r.target = r.creep.a;
        let far = |_: V3| false;
        let feet = [10.0, 0.0, 0.0];
        for _ in 0..8 { let _ = r.follow(&n, feet, &far, false); }
        assert_eq!(r.target, dest, "the target past the last node");
        assert_eq!(r.follow(&n, feet, &far, false).0, follow::MOVING, "0.67 is outside the 0.5 arrival");
        assert_eq!(r.follow(&n, [10.0, 0.0, 0.3], &far, false).0, follow::ARRIVED, "0.37 is inside it");
        // The direct route (`CalcToRouteEnd` start → dest, 0.7 long: zero steps too).
        let mut r = Route::new(0, RouteMode::OneWay, vec![], vec![], [0.0; 3], [0.0, 0.0, 0.7]);
        r.radius = 0.5;
        r.creep = Creep::new(r.start, r.dest, None);
        r.target = r.start;
        for _ in 0..8 { let _ = r.follow(&n, [0.0; 3], &far, false); }
        assert_eq!(r.target, [0.0, 0.0, 0.7], "the direct route's target");
    }

    /// `LinkCreep_AtSpecialNode` 0x159dd0's tier-2 through the port's route follow
    /// (`Drone::near_pos_fn`, the closure every `Route::follow` call site passes): a special
    /// node in the 0.4-1.0 band counts as reached when another class-2-gate drone stands within
    /// the CALLER's radius — 0.4, the 0x3ecccccd loaded into $f12 at 0x159eb8-0x159ec0 for the
    /// 0.4 compare and live at the jal 0x143e68 (0x159ef8), squared at 0x143eac — and 2.0 in y
    /// [M 0x143fd0-0x143fe8], the caller itself skipped [M 0x143f48]; the player tier runs
    /// first [M 0x143ec4-0x143f20, 0.55² = 0x3e9ae148's 0.3025]. The old call sites passed the
    /// player tier only (`ppos_near` — the replaced drone.rs comment said the list tier "stays
    /// unwired"), so a guard queued in the band behind a peer standing ON the node never counted
    /// the node as reached and froze behind it.
    #[test]
    fn special_node_band_counts_a_peer_on_the_node() {
        // Node 1 is special (flag 1 ∈ SPECIAL 0xF007F); the route creeps from node 0 toward it.
        let n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], &[(0, 1), (1, 2)], 2);
        let n = Network { paths: vec![NavPath { name: n.paths[0].name.clone(), kind: 2, nodes: {
            let mut ns = n.paths[0].nodes.clone(); ns[1].flags = 1; ns
        }, links: n.paths[0].links.clone(), adj: n.paths[0].adj.clone() }], ..n };
        let route_from = |special: Option<u16>| Route {
            path: 0, mode: RouteMode::OneWay, nodes: vec![0, 1, 2], links: vec![0, 1], index: 0, start: [0.0; 3], dest: [20.0, 0.0, 0.0],
            target: [0.0; 3], remaining: 0.0, radius: 2.0, lookahead: 0.5,
            creep: Creep { a: [0.0; 3], b: [10.0, 0.0, 0.0], vec: [0.4, 0.0, 0.0], step: 0, steps: 24, special },
            stamp: 0, dest_cel: None, flags: 0,
        };
        // The walker sits 0.5 from the special node: the 0.4-1.0 tier-2 band [M 0x159ed8-0x159eec].
        let feet = [9.5, 0.0, 0.0];
        let far_ppos = [1000.0, 0.0, 1000.0];
        // A class-2-gate peer ON the node (index 1 ≠ the walker's 0) → the node counts as reached.
        let (code, reached) = route_from(Some(1)).follow(&n, feet, &crate::drone::Drone::near_pos_fn(far_ppos, 0, &[(1, [10.0, 0.0, 0.0])]), false);
        assert_eq!((code, reached), (follow::MOVING, Some(1)));
        // The special consumed, the next tick walks on past it (no re-reach).
        let (code2, reached2) = route_from(None).follow(&n, feet, &crate::drone::Drone::near_pos_fn(far_ppos, 0, &[(1, [10.0, 0.0, 0.0])]), false);
        assert_eq!((code2, reached2), (follow::MOVING, None));
        // The radius is exactly 0.4 [M 0x159eb8]: a peer 0.5 from the node is OUTSIDE it.
        let (_, reached) = route_from(Some(1)).follow(&n, feet, &crate::drone::Drone::near_pos_fn(far_ppos, 0, &[(1, [10.5, 0.0, 0.0])]), false);
        assert_eq!(reached, None);
        // The y gate is 2.0 [M 0x143fd0-0x143fe8]: a peer 2.5 above the node is OUTSIDE it.
        let (_, reached) = route_from(Some(1)).follow(&n, feet, &crate::drone::Drone::near_pos_fn(far_ppos, 0, &[(1, [10.0, 2.5, 0.0])]), false);
        assert_eq!(reached, None);
        // The caller itself is skipped [M 0x143f48]: the only near record is the walker's own index.
        let (_, reached) = route_from(Some(1)).follow(&n, feet, &crate::drone::Drone::near_pos_fn(far_ppos, 0, &[(0, [10.0, 0.0, 0.0])]), false);
        assert_eq!(reached, None);
        // The player tier first [M 0x143ec4-0x143f20]: Bond within 0.55 of the node reaches it
        // with no peers at all (0.5 < 0.55, |dy| 0 < 2.0).
        let (code, reached) = route_from(Some(1)).follow(&n, feet, &crate::drone::Drone::near_pos_fn([10.0, 0.0, 0.5], 0, &[]), false);
        assert_eq!((code, reached), (follow::MOVING, Some(1)));
    }

    fn net(nodes: &[V3], links: &[(u16, u16)], kind: u32) -> Network {
        let nodes: Vec<NavNode> = nodes.iter().map(|&p| NavNode { pos: p, flags: 0, cel: None }).collect();
        let links: Vec<NavLink> = links.iter().map(|&(a, b)| NavLink { a, b, len: dist3(nodes[a as usize].pos, nodes[b as usize].pos) }).collect();
        let mut adj = vec![Vec::new(); nodes.len()];
        for (k, l) in links.iter().enumerate() { adj[l.a as usize].push(k as u16); adj[l.b as usize].push(k as u16); }
        Network { paths: vec![NavPath { name: "t".into(), kind, nodes, links, adj }], walls: Vec::new(), bounds: false, slope_dy: 2.0, max_slope: 0.8727 }
    }

    /// `AINetwork_AlterDestFor_DROUTE_Nearest` 0x156088 on a fallback-goal route (A* result 1,
    /// [M 0x15afa8-0x15afb4]): the last node's line to the target crosses a boundary, so the
    /// route's destination becomes the crossing pulled 1.0 back toward that node
    /// (`hit − normalise(hit − node)` [M disasm 0x1560fc-0x156128]); a real-goal route (0) and a
    /// clear line keep the destination.
    #[test]
    fn a_fallback_route_pulls_its_destination_back_from_the_boundary() {
        let mut n = net(&[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]], &[(0, 1)], 2);
        n.bounds = true;
        n.walls.push(Wall { a: [-5.0, 0.0, 2.0], b: [7.0, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        let w = CollisionWorld::empty();
        let (start, dest) = ([-1.0, 0.0, 0.0], [5.0, 0.0, 4.0]);
        let fallback = TargetNodes { found: None, fallback: Some(1) };
        let (res, r) = Route::to_position(&n, &w, Some(0), start, dest, &fallback, &[0], &|_, _| false).unwrap();
        assert_eq!(res, 1, "the fallback goal");
        assert_eq!(r.dest, [5.0, 0.0, 1.0], "the crossing (5, 0, 2) pulled 1.0 back toward node 1");
        // The pulled-back destination is what the route's remaining distance runs to.
        assert!((r.distance(&n, [5.0, 0.0, 0.0]) - 1.0).abs() < 1e-5);
        // A real goal keeps the destination [M: AlterDest only on CalcRoute == 1].
        let found = TargetNodes { found: Some(1), fallback: None };
        let (res, r) = Route::to_position(&n, &w, Some(0), start, dest, &found, &[0], &|_, _| false).unwrap();
        assert_eq!((res, r.dest), (0, dest));
        // A clear last leg keeps it too (MoveTestFromNode = 1, not −1).
        n.walls[0] = Wall { a: [-5.0, 0.0, 2.0], b: [4.0, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] };
        let (res, r) = Route::to_position(&n, &w, Some(0), start, dest, &fallback, &[0], &|_, _| false).unwrap();
        assert_eq!((res, r.dest), (1, dest));
    }

    /// The pull-back's move test walks the cels [M AINetwork_BoundsTest 0x157d80 disasm]: only
    /// walls on the +0x34 lists of the cels the node -> destination ray reaches (from the node's
    /// cel, `Collide_StraddleCels`) can pull the destination back, and the destination's cel must
    /// be among them. The moved destination gets its cel re-found and the route flag 0x40
    /// [M 0x156088:47-52].
    #[test]
    fn the_pull_back_tests_only_the_reached_cels_walls() {
        use crate::world::{ScopeGraph, ScopePortal};
        let mut n = net(&[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]], &[(0, 1)], 2);
        for nd in &mut n.paths[0].nodes { nd.cel = Some(0); }
        n.bounds = true;
        let wall = |cel: usize| Wall { a: [-5.0, 0.0, 2.0], b: [7.0, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [Some(cel); 2] };
        let (start, dest) = ([-1.0, 0.0, 0.0], [5.0, 0.0, 4.0]);
        let fallback = TargetNodes { found: None, fallback: Some(1) };
        let graph = |z_hi: f32, portal: bool| ScopeGraph {
            cells: vec![([-10.0, -8.0, -10.0], [10.0, 8.0, z_hi]), ([20.0, -8.0, -10.0], [30.0, 8.0, 10.0])],
            portals: if portal {
                vec![ScopePortal { tris: [[[0.0, -4.0, 3.0], [10.0, -4.0, 3.0], [10.0, 4.0, 3.0]], [[0.0, -4.0, 3.0], [10.0, 4.0, 3.0], [0.0, 4.0, 3.0]]], a: 0, b: 1, centre: [5.0, 0.0, 3.0] }]
            } else { Vec::new() },
            room: vec![true, true],
        };
        let run = |n: &Network, w: &CollisionWorld| {
            let (res, r) = Route::to_position(n, w, Some(0), start, dest, &fallback, &[0], &|_, _| false).unwrap();
            assert_eq!(res, 1, "the fallback goal");
            (r.dest, r.dest_cel, r.flags)
        };
        // The wall on the node's own cel: pulled back 1.0 from the crossing (5, 0, 2), cel re-found, 0x40 set.
        n.walls = vec![wall(0)];
        let w = CollisionWorld::empty_with_graph(graph(10.0, false));
        assert_eq!(run(&n, &w), ([5.0, 0.0, 1.0], Some(0), 0x40));
        // The same wall filed on cel 1, which the ray never reaches (no portal): not tested, the
        // destination stands. (The flat all-walls test pulled it back.)
        n.walls = vec![wall(1)];
        assert_eq!(run(&n, &w), (dest, Some(0), 0));
        // A portal 0 <-> 1 the ray A+1 -> B+1 crosses brings cel 1's list in: pulled back again.
        let wp = CollisionWorld::empty_with_graph(graph(10.0, true));
        assert_eq!(run(&n, &wp), ([5.0, 0.0, 1.0], Some(0), 0x40));
        // The destination's cel must be among the reached cels: a destination outside every
        // room cel (no cel) answers 0, so even the node cel's own wall moves nothing.
        n.walls = vec![wall(0)];
        let wz = CollisionWorld::empty_with_graph(graph(3.5, false));
        assert_eq!(run(&n, &wz), (dest, None, 0));
        // A node with no cel answers 0 as well [M 0x157e48].
        let mut nc = n.clone();
        nc.paths[0].nodes[1].cel = None;
        assert_eq!(run(&nc, &w), (dest, Some(0), 0));
    }

    #[test]
    fn astar_takes_the_short_way_and_used_links_cost_more() {
        // A square 0-1-2-3 with a long detour 0-4-2.
        let n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [0.0, 0.0, 10.0], [-20.0, 0.0, 30.0]], &[(0, 1), (1, 2), (2, 3), (3, 0), (0, 4), (4, 2)], 2);
        let w = CollisionWorld::empty();
        let goal = TargetNodes { found: Some(2), fallback: None };
        let (res, nodes, links) = n.astar(&w, 0, [0.0, 0.0, -1.0], None, [10.0, 0.0, 11.0], &goal, &[0; 6], &|_, _| false).unwrap();
        assert_eq!(res, 0);
        assert_eq!((nodes[0], nodes[2], nodes.len()), (0, 2, 3));
        assert_eq!(links.len(), 2);
        // Busy links 0→1 and 0→3 (used 9 times each) push the route onto the detour.
        let (_, nodes, _) = n.astar(&w, 0, [0.0, 0.0, -1.0], None, [10.0, 0.0, 11.0], &goal, &[9, 0, 0, 9, 0, 0], &|_, _| false).unwrap();
        assert_eq!(nodes, vec![0, 4, 2]);
        // No goal → 4.
        assert_eq!(n.astar(&w, 0, [0.0; 3], None, [1.0; 3], &TargetNodes::default(), &[0; 6], &|_, _| false).unwrap_err(), 4);
    }

    /// The A*'s start search walks the start CelPos's own cel only [M 0x1571b0 disasm
    /// 0x1572f0-0x1573b8 -> `AINetwork_NodeSearchCel` 0x156e18 on cel+0x24]: a start node filed
    /// under another cel is never taken, and with none in the drone's cel the answer is 5 (the
    /// chase's DroneStuck). The old search took the nearest node of any cel.
    #[test]
    fn astar_starts_only_from_a_node_in_the_drones_own_cel() {
        let mut n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0]], &[(0, 1), (1, 2)], 2);
        n.paths[0].nodes[0].cel = Some(1);
        n.paths[0].nodes[1].cel = Some(2);
        n.paths[0].nodes[2].cel = Some(2);
        let w = CollisionWorld::empty();
        let goal = TargetNodes { found: Some(2), fallback: None };
        let start = [1.0, 0.0, 0.0];
        // In cel 1 the nearest node (0) starts the route.
        let (_, nodes, _) = n.astar(&w, 0, start, Some(1), [10.0, 0.0, 11.0], &goal, &[0; 2], &|_, _| false).unwrap();
        assert_eq!(nodes, vec![0, 1, 2]);
        // In cel 2 node 0 is skipped: the start is node 1, 9 away.
        let (_, nodes, _) = n.astar(&w, 0, start, Some(2), [10.0, 0.0, 11.0], &goal, &[0; 2], &|_, _| false).unwrap();
        assert_eq!(nodes, vec![1, 2]);
        // A cel with no node of the path: 5 [M 0x1573ac-0x1573b8].
        assert_eq!(n.astar(&w, 0, start, Some(3), [10.0, 0.0, 11.0], &goal, &[0; 2], &|_, _| false).unwrap_err(), 5);
        // The route build hands the drone's cel to the A* (a wall forces the A*: no direct line).
        let mut nw = n.clone();
        nw.bounds = true;
        nw.walls.push(Wall { a: [5.0, 0.0, -50.0], b: [5.0, 0.0, 50.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        assert_eq!(Route::to_position_cel(&nw, &w, Some(0), start, Some(3), [10.0, 0.0, 11.0], &goal, &[0; 2], &|_, _| false).err(), Some(5));
        // A clear direct line needs no start node.
        assert!(Route::to_position_cel(&n, &w, Some(0), start, Some(3), [10.0, 0.0, 11.0], &goal, &[0; 2], &|_, _| false).is_ok());
    }

    /// `AINetwork_SetLinksFlagInCircle` 0x15b548 + `AINetwork_ClearLinkFlags` 0x15b498: the flag
    /// lands on the links whose closest point is inside the radius (2D), the ±2 height gate holds
    /// [M 0x15b548:51-63], the clear-then-set order of one call holds [M 0x15b548:31-33], and the
    /// cycle reset (0x310 = 0x100 | 0x200 [M `Drone_InitComms` 0x139520:125]) wipes both bits.
    #[test]
    fn scary_links_flag_inside_the_radius_and_the_cycle_clears_them() {
        let n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [0.0, 0.0, 10.0]], &[(0, 1), (1, 2), (2, 3), (3, 0)], 2);
        // A hazard at the midpoint of link 0-1, radius 4: only that link is inside.
        let mut flags: LinkFlags = vec![vec![0; 4]];
        n.set_links_flag_in_circle(&mut flags, [5.0, 0.0, 0.0], 4.0, 0x100, 0);
        assert_eq!(flags[0], vec![0x100, 0, 0, 0]);
        // Height gate: 3.0 above the link (|3.0| > 2.0) → nothing flagged.
        let mut flags: LinkFlags = vec![vec![0; 4]];
        n.set_links_flag_in_circle(&mut flags, [5.0, 3.0, 0.0], 4.0, 0x100, 0);
        assert_eq!(flags[0], vec![0, 0, 0, 0]);
        // Closest-point gate: the hazard sits 5 from the whole segment although node 1's x is close.
        let mut flags: LinkFlags = vec![vec![0; 4]];
        n.set_links_flag_in_circle(&mut flags, [5.0, 0.0, -5.0], 4.0, 0x100, 0);
        assert_eq!(flags[0], vec![0, 0, 0, 0]);
        // Clear-then-set: clear 0x100 everywhere, set 0x200 in-circle, in ONE call.
        let mut flags: LinkFlags = vec![vec![0x100; 4]];
        n.set_links_flag_in_circle(&mut flags, [5.0, 0.0, 0.0], 4.0, 0x200, 0x100);
        assert_eq!(flags[0], vec![0x200, 0, 0, 0]);
        // The cycle reset with the game's mask.
        n.clear_link_flags(&mut flags, 0x310);
        assert_eq!(flags[0], vec![0, 0, 0, 0]);
    }

    /// Sister: the A* must NOT avoid scary-flagged links — the game's route search reads only the
    /// link's used counter (+6), endpoints (+8/+0xa) and length (+0xc) [M `AINetwork_DoAStarPath`
    /// 0x1571b0 edge loop, disasm 0x1575e4-0x1575e8; the write-only census covers every net+0x3c
    /// accessor in ACTION.ELF]. A future "honour the flags" change to the A* contradicts the
    /// decompile and fails here.
    #[test]
    fn astar_still_walks_a_scary_flagged_link() {
        let n = net(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [0.0, 0.0, 10.0], [-20.0, 0.0, 30.0]], &[(0, 1), (1, 2), (2, 3), (3, 0), (0, 4), (4, 2)], 2);
        let w = CollisionWorld::empty();
        let goal = TargetNodes { found: Some(2), fallback: None };
        let mut flags: LinkFlags = vec![vec![0; 6]];
        n.set_links_flag_in_circle(&mut flags, [5.0, 0.0, 0.0], 4.0, 0x100, 0);
        assert_eq!(flags[0][0], 0x100, "the short way is the flagged way");
        let (res, nodes, _) = n.astar(&w, 0, [0.0, 0.0, -1.0], None, [10.0, 0.0, 9.5], &goal, &[0; 6], &|_, _| false).unwrap();
        assert_eq!((res, nodes), (0, vec![0, 1, 2]), "through the 0x100 link, like the game");
    }

    /// `LinkCreep_Increment`'s 1.0 escape and far band [M 0x159f28]: within 1.0 (2D) of the next
    /// step point the game advances WITHOUT reading the boundary posts (`SqDist2D < 1.0 → pass`),
    /// and past 1.0 its post test runs at r = 0.4 (0x3ecccccd [M :73-74]). The port ran the post
    /// test with no escape, so a guard whose next creep point sat 0.4..1.0 ahead of a post froze
    /// mid-patrol (0700000c drone 15's wedge). Sister: past 1.0 a post within the radius still
    /// holds the step — the far band is what keeps a genuinely sealed approach from marching.
    #[test]
    fn creep_increment_escapes_the_post_test_within_1_and_holds_beyond() {
        // A corridor along +x; a boundary post line whose near post sits 0.1 off the creep line.
        let mut n = net(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]], &[(0, 1)], 4);
        n.bounds = true;
        n.walls.push(Wall { a: [1.65, 0.0, 0.1], b: [1.65, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        let mut r = Route::for_path(&n, 0, 0);
        r.creep.step = 3; // target (1.2, 0, 0), next point q ≈ (1.6, 0, 0)
        r.target = r.creep.point(3);
        // Feet 0.4 from q, post within the post-test radius of the feet→q segment: the game's
        // escape (0.4² = 0.16 < 1.0) advances anyway. The old port ran the test and froze here.
        let feet = [1.2, 0.0, 0.0];
        assert!(!n.bounds_node_test(0.4, feet, r.creep.point(4)), "the post really blocks the segment — the case is live");
        let (code, _) = r.follow(&n, feet, &|_| false, false);
        assert_eq!((code, r.creep.step), (follow::MOVING, 4), "within 1.0 of q the game advances without the post test [M 0x159f28]");
        // Sister: feet 1.1 from the same q (past the escape band) — the post holds the step.
        let mut r = Route::for_path(&n, 0, 0);
        r.creep.step = 3;
        r.target = r.creep.point(3);
        let feet = [0.5, 0.0, 0.0];
        let (code, _) = r.follow(&n, feet, &|_| false, false);
        assert_eq!((code, r.creep.step), (follow::MOVING, 3), "past 1.0 the 0.4 post test holds the step [M 0x159f28]");
    }

    /// `LinkCreep_Decrement`'s 1.0 escape on the step-back test [M 0x15a148]: blocked toward the
    /// target but within 1.0 of the PREVIOUS step point, the game steps back without the post
    /// read (`SqDist2D(feet, prev) < 1.0 → clear`). The old port ran the 0.1 test bare and
    /// latched BLOCKED instead.
    #[test]
    fn creep_decrement_steps_back_within_1_of_the_previous_point() {
        let mut n = net(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]], &[(0, 1)], 4);
        n.bounds = true;
        // A post 0.03 off the line right at the previous step point (0.8): the 0.1 post test on
        // feet(0.1)→prev(0.8) fails, and the same post blocks the feet→target read at 0.2.
        n.walls.push(Wall { a: [0.83, 0.0, 0.03], b: [0.83, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        let mut r = Route::for_path(&n, 0, 0);
        r.creep.step = 3; // target (1.2, 0, 0), prev (0.8, 0, 0)
        r.target = r.creep.point(3);
        let feet = [0.1, 0.0, 0.0];
        assert!(!n.bounds_node_test(0.2, feet, r.creep.point(3)), "blocked toward the target");
        assert!(!n.bounds_node_test(0.1, feet, r.creep.point(2)), "the bare 0.1 test on prev fails — only the 1.0 escape steps back");
        let (code, _) = r.follow(&n, feet, &|_| false, false);
        assert_eq!((code, r.creep.step), (follow::MOVING, 2), "within 1.0 of prev the game steps back without the post read [M 0x15a148]");
    }

    /// The blocked follow's code is 9, not 0xc: `AINetwork_FollowRoute` 0x15b110 picks 0xc only on
    /// the route's byte +2, which nothing in the game writes [M disasm scan] and which reads 0 on
    /// every snapshot drone [L work/ee_*.bin, sp_*.bin]. A route blocked at its first creep step
    /// with no node to step back to (`LinkCreep_Decrement` 0x15a148, route+0x80 < 0) returns 9,
    /// which `NDrone2_MoveToObject` 0x151618 / `NDrone2_MoveToGoalPosition` 0x1517d8 map to 0
    /// (keep moving). The old 0xc made a blocked chaser stop and aim.
    #[test]
    fn a_blocked_follow_answers_9() {
        let mut n = net(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]], &[(0, 1)], 4);
        n.bounds = true;
        // A post 0.03 off the line at 1.6: the feet(0)->target(1.6) 0.2 post test fails, there is
        // no previous step (step 0) and no node behind (index 0).
        n.walls.push(Wall { a: [1.55, 0.0, 0.03], b: [1.55, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        let mut r = Route::new(0, RouteMode::OneWay, vec![0, 1], vec![0], [0.0; 3], [4.0, 0.0, 0.0]);
        r.calc(&n, 0);
        r.creep.step = 0;
        r.target = [1.6, 0.0, 0.0];
        let feet = [0.0, 0.0, 0.0];
        assert!(!n.bounds_node_test(0.2, feet, r.target), "blocked toward the target");
        let (code, _) = r.follow(&n, feet, &|_| false, false);
        assert_eq!(code, 9, "the game's blocked code with route+2 = 0 [M 0x15b110]");
    }

    /// `LinkCreep_Handler` 0x15a2c8:67-69: while the drone's `+0xBA8` door binding stands the
    /// Handler jumps to `LinkCreep_Increment` and never runs the blocked test or the step-back.
    /// Same blocked setup as the decrement test above: unbound, the drone steps back to 2; bound,
    /// no step-back (the Increment runs with its own post test).
    #[test]
    fn a_door_bound_drone_skips_the_blocked_test() {
        let mut n = net(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]], &[(0, 1)], 4);
        n.bounds = true;
        n.walls.push(Wall { a: [0.83, 0.0, 0.03], b: [0.83, 0.0, 2.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        let feet = [0.1, 0.0, 0.0];
        let mut r = Route::for_path(&n, 0, 0);
        r.creep.step = 3;
        r.target = r.creep.point(3);
        assert!(!n.bounds_node_test(0.2, feet, r.creep.point(3)), "blocked toward the target");
        let (_, _) = r.follow(&n, feet, &|_| false, false);
        assert_eq!(r.creep.step, 2, "unbound: the blocked test steps back [M 0x15a148]");
        let mut r = Route::for_path(&n, 0, 0);
        r.creep.step = 3;
        r.target = r.creep.point(3);
        let (code, _) = r.follow(&n, feet, &|_| false, true);
        assert_eq!(code, follow::MOVING);
        assert!(r.creep.step >= 3, "bound to a door: no step-back, the Increment runs [M 0x15a2c8:67-69] (step {})", r.creep.step);
    }

    #[test]
    fn walls_block_moves_and_the_creep_walks_a_loop() {
        let mut n = net(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 4.0], [0.0, 0.0, 4.0]], &[(0, 1), (1, 2), (2, 3), (3, 0)], 4);
        let w = CollisionWorld::empty();
        assert_eq!(n.move_test(&w, [0.0; 3], [2.0, 0.0, 0.0], false, false).0, 1);
        assert_eq!(n.move_test(&w, [0.0; 3], [2.0, 5.0, 0.0], false, false).0, 0, "|dy| > 4");
        n.bounds = true;
        n.walls.push(Wall { a: [1.0, 0.0, -1.0], b: [1.0, 0.0, 1.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] });
        assert_eq!(n.move_test(&w, [0.0; 3], [2.0, 0.0, 0.0], false, false).0, 0, "through the wall");
        assert_eq!(n.move_test(&w, [0.0; 3], [2.0, 0.0, 0.0], false, true).0, -1);
        n.walls.clear();
        n.bounds = false;
        // Patrol from node 0: kind 4 → the first node leaves by its second link (3), then around.
        let mut r = Route::for_path(&n, 0, 0);
        assert_eq!(r.nodes, vec![0, 3, 2, 1]);
        assert_eq!(r.mode, RouteMode::Loop);
        // Walk the feet onto the target each tick: the route must come back to node 0.
        let mut feet = [0.0, 0.0, 0.0];
        let mut visited = vec![];
        for _ in 0..400 {
            r.follow(&n, feet, &|_| false, false);
            feet = r.target;
            if !visited.contains(&r.index) { visited.push(r.index) }
        }
        assert_eq!(visited.len(), 4, "all four links walked: {visited:?}");
    }

    /// `AINetwork_HitBoundry` 0x157780 via `push_out`: the hit distance is XZ-ONLY
    /// (`Vec_SqDist2D` [M 0x157780:94]) — a feet-Y gap does not defeat the push while the
    /// y-band holds. Sister: beyond the radius in XZ there is no push.
    #[test]
    fn boundary_push_distance_is_xz_only() {
        let n = Network {
            paths: vec![],
            walls: vec![Wall { a: [2.0, 0.0, 0.0], b: [2.0, 0.0, 10.0], ha: 2.0, hb: 2.0, flags: 0, cels: [None; 2] }],
            bounds: true, slope_dy: 2.0, max_slope: 0.8727,
        };
        // Feet 0.3 east of the wall at y=1 (inside the band [−0.4, +2]): 3D d² = 1.09 > r²
        // would skip; the game's XZ d² = 0.09 ≤ 0.16 pushes to 0.4 east [M 0x157780:94,96-104].
        let p = n.push_out([2.3, 1.0, 5.0], 0.4);
        assert!((p[0] - 2.4).abs() < 1e-4 && (p[2] - 5.0).abs() < 1e-4, "pushed east to 0.4: {p:?}");
        // Sister: 0.5 away in XZ (no Y trickery) stays put.
        let p = n.push_out([2.5, 1.0, 5.0], 0.4);
        assert_eq!(p, [2.5, 1.0, 5.0], "beyond r: no push");
    }

    /// `push_out_in_cel`: only the walls filed under the object's own cel push it
    /// [M AINetwork_GetBoundsPushVectorForSphere 0x157bd0:83-133 walks cel+0x34; AIBounds_Prepare
    /// 0x1d3008:17-29 files a wall under both posts' cels]; no linked cel, no push. Sister: the
    /// flat every-wall `push_out` moves the same point (the port's old drone call).
    #[test]
    fn boundary_push_walks_only_the_own_cels_walls() {
        let n = Network {
            paths: vec![],
            walls: vec![
                Wall { a: [2.0, 0.0, 0.0], b: [2.0, 0.0, 10.0], ha: 2.0, hb: 2.0, flags: 0, cels: [Some(1), Some(1)] },
                Wall { a: [0.0, 0.0, 5.2], b: [10.0, 0.0, 5.2], ha: 2.0, hb: 2.0, flags: 0, cels: [Some(2), Some(3)] },
            ],
            bounds: true, slope_dy: 2.0, max_slope: 0.8727,
        };
        let p = [2.3, 1.0, 5.0];
        let own1 = n.push_out_in_cel(p, 0.4, Some(1));
        assert!((own1[0] - 2.4).abs() < 1e-4 && (own1[2] - 5.0).abs() < 1e-4, "cel 1: the x wall only: {own1:?}");
        let own3 = n.push_out_in_cel(p, 0.4, Some(3));
        assert!((own3[0] - 2.3).abs() < 1e-4 && (own3[2] - 4.8).abs() < 1e-4, "cel 3 (post B's): the z wall only: {own3:?}");
        assert_eq!(n.push_out_in_cel(p, 0.4, Some(7)), p, "a cel with no walls: no push");
        assert_eq!(n.push_out_in_cel(p, 0.4, None), p, "no linked cel: no push");
        let flat = n.push_out(p, 0.4);
        assert!(flat != own1 && flat != own3, "the flat walk takes both walls: {flat:?}");
    }

    /// The y-band top is `Q.y + (hB − hA)·t + hA` — the post heights LERPed by the same clamped
    /// t as Q [M 0x157780:96-104 — `*(iVar2+8) − *(iVar1+8)) * t + *(iVar1+8)`, disasm
    /// 0x157904-0x157920]. Sister: above the lerped post top there is no push.
    #[test]
    fn boundary_band_top_is_the_post_height_lerp() {
        let n = Network {
            paths: vec![],
            walls: vec![Wall { a: [0.0, 0.0, 0.0], b: [10.0, 0.0, 0.0], ha: 1.0, hb: 3.0, flags: 0, cels: [None; 2] }],
            bounds: true, slope_dy: 2.0, max_slope: 0.8727,
        };
        // Mid-segment: top = 0 + 1.0 + 0.5·(3.0 − 1.0) = 2.0 — feet at 0.9 are inside → pushed
        // north to 0.4.
        let p = n.push_out([5.0, 0.9, 0.1], 0.4);
        assert!((p[2] - 0.4).abs() < 1e-4, "inside node A's band: pushed: {p:?}");
        // Sister: feet at 1.9 sit under the lerped top (2.0) → the game's band still holds them
        // [M 0x157780:99] — pushed (the 2026-10-21 "node A's height alone" reading would have
        // left them; the decompile and its disasm both read the lerp).
        let p = n.push_out([5.0, 1.9, 0.1], 0.4);
        assert!((p[2] - 0.4).abs() < 1e-4, "under the lerped top: pushed: {p:?}");
        // Sister: feet at 2.1 sit above the lerped top (2.0), though below hB (3.0) → unchanged.
        let p = n.push_out([5.0, 2.1, 0.1], 0.4);
        assert_eq!(p, [5.0, 2.1, 0.1], "above the lerped top: no push (hB alone would have pushed)");
    }
}
