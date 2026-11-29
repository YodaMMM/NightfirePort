//! The IOP sound driver (`SFX.IRX`) for sound effects: `SFXStart3D`, `SFXSetup`, `StartSample`, `SFXUpdate`,
//! `PS2_SFXCalculate3D`, `ES_CombineVolumes`, `SFXRemove`, `SFXSetPositionAndVelocity`, `SFXSetupListener`.
//! Spec: docs/systems/sound.md "IOP driver". All arithmetic is the driver's 32-bit integer arithmetic.
//!
//! Positions arrive as the EE packs them: world units × 1000, truncated to integers (`SFXStart3D` /
//! `SFXSetupListener` in ACTION.ELF). The SPU stand-in is [`crate::Output`]: a 3-D sound uses a front voice (left,
//! right) and a rear voice whose right volume is phase-inverted (`0x7FFF − s`).

use crate::{Cmd, Output, Pcm, PlayTail};
use nf_formats::soundbank::{Bank, Effect, SubTrack};
use std::collections::HashMap;
use std::sync::Arc;

/// `PS2_SquareRoot` (0x10250): 10 Newton steps from 1 with truncating 64-bit division — not converged for large
/// inputs (√1e6 → 1297), reproduced exactly.
pub fn ps2_sqrt(n: u32) -> u32 {
    if n == 0 { return 0; }
    let (mut x, nn) = (1i64, n as i32 as i64);
    for _ in 0..10 { x -= (x * x - nn) / (2 * x); }
    x as u32
}

/// The driver's random generator (`SFXrnd` 0x2efc): seeds 12341234 / 13123123.
#[derive(Clone, Debug)]
pub struct Rnd { s1: i32, s2: i32 }

impl Default for Rnd { fn default() -> Rnd { Rnd { s1: 12_341_234, s2: 13_123_123 } } }

impl Rnd {
    pub fn rnd(&mut self, n: i32) -> i32 {
        if n < 1 { return 0; }
        self.s1 = self.s1.wrapping_add(self.s2);
        self.s2 = self.s2.wrapping_add(self.s1).wrapping_add(self.s1 >> 31);
        (((self.s1 as u32) >> 16) % n as u32) as i32
    }
    /// `SFXsfrnd`: −1024..1024.
    pub fn sfrnd(&mut self) -> i32 { self.rnd(0x801) - 0x400 }
}

type P3 = [i32; 3];

/// FNV-1a over a started voice's decoded PCM (LE i16 bytes) — the test probe's sample identity
/// (fix-weapon-sounds, numbers only).
pub fn pcm_hash(p: &Pcm) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for s in &p.data { for b in s.to_le_bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } }
    h
}

/// One hardware voice pair (`ES_VoiceHandleData` → SPU voices): front, and rear for 3-D sounds.
#[derive(Clone, Debug)]
struct Voice { front: u32, rear: Option<u32>, looping: bool, playing: bool, pitch: u32, stream: bool,
    /// Keyed on in this batch: `PS2_CheckKeyOn2` counts it as playing [M §6]. An end reported now is
    /// the voice's last occupant, killed a batch ago.
    fresh: bool }

#[derive(Clone, Debug)]
struct Item {
    id: u32,
    counter: i32,
    vh: [Option<usize>; 10],
    base_volume: [i32; 10],
    pitch: [i32; 10],
    pan: [i32; 10],
    cue_pos: usize,
    csw: [i32; 50],
    cued: Vec<usize>,
    fx: Arc<Effect>,
    slot: usize,
    updated: i32,
    real_pos: P3,
    pos: P3,
    handle: u32,
    inner: i32,
    outer: i32,
    delete: bool,
    fade_kill: bool,
    fade_kill_vol: i32,
    /// `StartedWhenNisPlaying` (SFXItem+0x294): sampled from the IOP's `NisPlaying` at start init
    /// (`SFXStart3D`@3aac step 5). While `NisQuitten` stands, every item with this flag gets
    /// `FadeAndKill = 1` — the cut-scene's own sounds (the mid-line dialogue) die in the skip's
    /// fade window [M sound.md §6 step 3].
    started_when_nis: bool,
    streamed: bool,
    /// `Paused` (SFXItem+0x290): a `PauseInNis` sound while an NIS plays — pitch 0, skipped by `SFXUpdate` [M §8].
    paused: bool,
    /// `KeyOnFrameDelay` (SFXItem+0x2B4): the precache countdown; `HasSampleEnded` reports false while ≥ 1 [M §3.2].
    key_on_delay: i32,
    /// The key-ons a precache set up but did not send: `StartSample` skips the KeyOn while
    /// `KeyOnFrameDelay != 0` [M sound.md §3.2 SFXPreCache@39f4]; the real start's takeover keys
    /// them on (`SampleKeyOn` [M §3.2 step 3]).
    held: Vec<Cmd>,
    /// The global pause (`SFXPause` op 9 — the second user of SFXItem+0x290): set on every item live
    /// at the pause (`ES_PauseSfx` 0x1648), skipped by `SFXUpdate`, cleared by the unpause [M §8].
    /// Its own flag next to `paused` (the NIS pause): the port recomputes that one every update,
    /// while the global pause is a held state.
    gpaused: bool,
    /// FNV-1a over the started voice's decoded PCM bytes (the port's test probe, fix-weapon-sounds):
    /// the sample the voice plays, checkable against the owning bank's decode (numbers only).
    sample_hash: u64,
    /// The port's sound log (`NF_SOUND_LOG`): why the item was marked `DeleteMe` (numbers only).
    why: &'static str,
    /// The line ledger (`Driver::line_ledger`, tests): the item's `counter` when channel 0 keyed on
    /// with the sim frame (None while a precache holds it), and that sample's length in game frames.
    keyed_at: Option<(i32, u32)>,
    expect_frames: u32,
}

/// One item's life in the line ledger (tests, the voice-cut sweep): what started, how long its
/// first sample lasts on the frame clock, and how many updates it ran before the kill pass took it.
#[derive(Clone, Debug)]
pub struct LineRec {
    pub id: u32,
    pub handle: u32,
    pub streamed: bool,
    pub looped: bool,
    /// 0 = one sample; else the effect's multi-sample cue (a sequence or chord).
    pub multi: bool,
    /// The sim frame (`log_frame`) of the key-on and of the kill.
    pub start_frame: u32,
    pub end_frame: u32,
    /// The first sample's length in game frames on the frame clock (`VoiceClock::advance`).
    pub expect_frames: u32,
    /// Updates between the key-on and the kill pass.
    pub played_frames: u32,
    /// Why the kill pass took it (`Item::why`); "" = still alive at the read.
    pub why: &'static str,
    /// The item's channel-0 voice still sounded at the kill (no end flag yet).
    pub voice_live: bool,
    /// False: the start never keyed a voice (the setup rejected it, or a precache expired).
    pub keyed: bool,
}

/// frame-hitches: one background decode's input (`Driver::predecode_in_background`).
struct PredecodeJob { slot: usize, bank: Bank, sbf: Vec<u8>, streams: Vec<usize>, table: Option<(Vec<[u32; 4]>, Arc<Vec<u8>>)> }

/// Its output: the same `Pcm` values the first-use decodes (`Driver::pcm`, `Driver::stream`) build.
struct Predecoded { slot: usize, samples: Vec<(usize, Arc<Pcm>)>, streams: Vec<(usize, Arc<Pcm>)> }

impl PredecodeJob {
    fn run(self) -> Predecoded {
        let samples = (0..self.bank.samples.len())
            .filter_map(|k| self.bank.decode(&self.sbf, k).ok().map(|(data, loop_start)| (k, Arc::new(Pcm { data, loop_start }))))
            .collect();
        let streams = match &self.table {
            Some((lut, bin)) => self.streams.iter().filter_map(|&k| {
                let data = nf_formats::soundbank::stream_data(bin, *lut.get(k)?).ok()?;
                Some((k, Arc::new(Pcm { data: nf_formats::vag::decode(data), loop_start: None })))
            }).collect(),
            None => Vec::new(),
        };
        Predecoded { slot: self.slot, samples, streams }
    }
}

/// Bank slot data: the parsed bank, its decoded samples (lazily) and the raw ADPCM.
struct Slot { bank: Bank, sbf: Vec<u8>, pcm: HashMap<usize, Arc<Pcm>> }

/// The driver state (`SFX.IRX` globals).
pub struct Driver {
    slots: HashMap<usize, Slot>,
    /// The level's own bank (`Sound_Ready` 0x1dceb8's single `SFXLoadSoundBank`): the first `load_bank`
    /// call. Every id it carries resolves here first, so a level that natively has a sample keeps the
    /// bit-identical one-bank behaviour; only ids it lacks fall through to the spare banks
    /// (`load_spare_bank`, the port's extension for the dev tools' give-any-weapon path) [M + S].
    primary: Option<usize>,
    /// Active list, head (index 0) = newest (`NewSFX` pushes at the head). At most 40.
    items: Vec<Item>,
    voices: Vec<Option<Voice>>,
    rnd: Rnd,
    started: i32,
    pub mode: i32,
    pub master: i32,
    pub music_master: i32,
    mute_sfx: i32,
    /// `SFXIndoorsVolume` (current), moves ±4/frame toward `indoors_target` (`SFXUpdateEnvironment`@e60) [M].
    indoors: i32,
    /// `SFXNewIndoorsVolume` (target): 50 indoors, 100 outdoors [M `SFXSetEnvironment`].
    indoors_target: i32,
    /// `SFXReverb` (current, 0..100), moves +16/−4 per frame toward `reverb_target` [M].
    reverb: i32,
    /// `SFXNewReverb` (target, 0..100) [M].
    reverb_target: i32,
    /// `SFXUnderWater` (0/1) [M].
    underwater: bool,
    /// `FadeVolume` (0..10000), the SFX class fade [M `SFXFadeUpdate`@f8c].
    fade: i32,
    /// `FadeMusicVolume` (0..10000), copied from `FadeVolume` when `fade_music` is set [M].
    fade_music_volume: i32,
    /// `FadeStatus`: 0 inactive, 1 fade-down, 2 fade-up [M].
    fade_status: i32,
    /// `FadeRate` (init 30) — the dead `10000/(status*rate)` term is overwritten; kept for fidelity [M].
    fade_rate: i32,
    /// `FadeMusic` (init 1): copy `FadeVolume`→`FadeMusicVolume` while fading [M].
    fade_music: i32,
    /// `FadeStartTimer` (ms at fade start) [M].
    fade_start: i32,
    /// `DuckerCurrentVolume` (0..100) [M]. Music ducks to this; SFX get 1/3 of the duck.
    ducker_current: i32,
    /// `DuckerVolume` (target) [M `ES_StartDucker`@83c8].
    ducker_volume: i32,
    /// `DuckerDuration` (ms) [M].
    ducker_duration: i32,
    /// `DuckerStartTime` (ms) [M].
    ducker_start: i32,
    /// `SFXTimerValue`*100 → ms; advances ~17 ms per SFXUpdate (the port's fixed 60 Hz; the IOP's TimerThread ticks
    /// every 100 000 µs, so the original quantises to 100 ms — the audible 2 s fade is preserved) [M + S quantisation].
    timer_ms: i32,
    /// `NisQuitten`: when set, `ES_StopDucker` runs (Duration=0 → fast recovery) [M sound.md §6 step 2].
    nis_quitten: bool,
    /// `SFXKeyOnFrameDelay` (gp −0x7f18): the pending precache countdown, read and cleared by the next start [M].
    key_on_frame_delay: i32,
    /// `NisPlaying` (gp 0x339b0): a cut-scene is playing — `PauseInNis` sounds pause [M §8, ES_HandleNisPauseSfx].
    nis_playing: bool,
    listener_pos: P3,
    listener_dir: P3,
    listener_norm: P3,
    /// The {id, handle} list the EE reads back after each batch (`SFXActiveData`).
    pub active: Vec<(u32, u32)>,
    /// Streamed effects: `STREAMS.LUT` and `STREAMS.BIN`, decoded entries.
    streams: Option<(Vec<[u32; 4]>, Arc<Vec<u8>>)>,
    stream_pcm: HashMap<usize, Arc<Pcm>>,
    /// frame-hitches: the background decode of the level bank's samples and the streams its effects
    /// name (`predecode_in_background`). Its results only pre-fill the two first-use caches above;
    /// every lookup still decodes on a miss, so the voices play the same PCM either way.
    predecoded: Option<std::sync::mpsc::Receiver<Predecoded>>,
    /// Per hardware voice: freed by the end test on the frame clock (`unlock`, no key-off) and not
    /// keyed off since. The next key-on carries it (`PlayTail::after_end`): only such a re-use may
    /// let the mixer play the old occupant out. A steal or a stop keys off (the kill pass) and
    /// clears it [M SFX.IRX `KillSFX` 0x1ea4].
    clock_freed: Vec<bool>,
    /// A remove-all ran since the last update: the update keys off every detached tail.
    stop_tails: bool,
    /// The global pause (`SFXPaused` on the IOP — the batch's op 9/0xa state): the items live at the
    /// pause are held [M sound.md §8]. The EE keeps the batch flowing while paused; the port's host
    /// stops ticking under a menu, so the pause reaches the output through `set_paused` at once.
    paused: bool,
    /// The SPU's end flags when no output device runs the voices (`crate::VoiceClock`): `Sound::batch`
    /// reads it in place of `Output::take_ended`. Kept beside the driver so every `Sound` has one.
    pub clock: crate::VoiceClock,
    /// The sound log's frame tag (`NF_SOUND_LOG`): the host writes the sim frame before each batch.
    pub log_frame: u32,
    /// Test hook (the voice-cut sweep): when set, every item is logged here at its kill (or its rejected start).
    pub line_ledger: Option<Vec<LineRec>>,
}

/// `Streams[1..2]`: at most two streamed effects at once (slot 0 is the music) [M `SFXInitialiseStream`].
pub const STREAM_SLOTS: usize = 2;
/// A streamed effect's base pitch: 22 050 Hz (0x759) [M `StartSample`].
pub const STREAM_PITCH: i32 = 0x759;

pub const MAX_ITEMS: usize = 40;
pub const HW_VOICES: usize = 48;
/// `ES_VoiceHandleData`: 100 ES handles.
pub const ES_HANDLES: usize = 100;

/// The port's fixed logic rate (59.94/60 Hz, docs/PLAN.md "Timing"); the IOP's `TimerThread` ticks every 100 000 µs,
/// so the original quantises `psiSFXGetTimer()` to 100 ms. We advance ~17 ms/frame — the 2 s fade/duck durations hold
/// (10000/5 = 2000 ms) [M sound.md §6; S 100 ms quantisation].
pub const FRAME_MS: i32 = 17;

/// `IsUnderWaterSFX`: the ids not halved under water (`BonbUnderWaterSFX`).
const UNDERWATER_EXEMPT: [u32; 23] = [335, 331, 332, 333, 334, 330, 279, 278, 277, 253, 1303, 137, 1492, 1491, 136, 514, 10, 40, 33, 310, 311, 39, 9];

impl Default for Driver { fn default() -> Driver { Driver::new() } }

impl Driver {
    pub fn new() -> Driver {
        Driver { slots: HashMap::new(), primary: None, items: Vec::new(), voices: vec![None; HW_VOICES], rnd: Rnd::default(), started: 0, mode: 1, master: 100,
            music_master: 70, mute_sfx: 1, indoors: 100, indoors_target: 100, reverb: 0, reverb_target: 0, underwater: false,
            fade: 10000, fade_music_volume: 10000, fade_status: 0, fade_rate: 30, fade_music: 1, fade_start: 0,
            ducker_current: 100, ducker_volume: 100, ducker_duration: 1, ducker_start: 0, timer_ms: 0, nis_quitten: false, nis_playing: false,
            key_on_frame_delay: 0, paused: false, clock: Default::default(), log_frame: 0, line_ledger: None,
            listener_pos: [0; 3], listener_dir: [0, 1000, 0], listener_norm: [-1000, 0, 0], active: Vec::new(), streams: None, stream_pcm: HashMap::new(), predecoded: None,
            clock_freed: vec![false; HW_VOICES], stop_tails: false }
    }

    /// `STREAMS.LUT` / `STREAMS.BIN` (`SFXInitialiseAudioStreamSystem`).
    pub fn load_streams(&mut self, lut: Vec<[u32; 4]>, bin: Arc<Vec<u8>>) { self.streams = Some((lut, bin)); }

    fn stream(&mut self, k: usize) -> Option<Arc<Pcm>> {
        if let Some(p) = self.stream_pcm.get(&k) { return Some(p.clone()); }
        if self.absorb_predecoded() { if let Some(p) = self.stream_pcm.get(&k) { return Some(p.clone()); } }
        let (lut, bin) = self.streams.as_ref()?;
        let data = nf_formats::soundbank::stream_data(bin, *lut.get(k)?).ok()?;
        let p = Arc::new(Pcm { data: nf_formats::vag::decode(data), loop_start: None });
        nf_formats::workcount::add("snd: stream decode (first use)", p.data.len() as u64 * 2);
        self.stream_pcm.insert(k, p.clone());
        Some(p)
    }

    /// frame-hitches: decodes the level bank's samples and every stream its effects name on a
    /// worker thread, so a sound's first start mid-play finds its PCM ready instead of decoding it in
    /// the frame (the first-use decodes were the largest one-off work of a play frame: up to ~0.5 MB of
    /// PCM for a dialogue line). Port-side only: the caches hold exactly what the first-use decode
    /// would store, a decode the worker could not make stays a first-use miss, and a lookup before
    /// the worker is done decodes as before. No-op without a level bank.
    pub fn predecode_in_background(&mut self) {
        let Some(job) = self.predecode_job() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("sound predecode".into()).spawn(move || { let _ = tx.send(job.run()); });
        if spawned.is_ok() { self.predecoded = Some(rx); }
    }

    /// `predecode_in_background`'s work run on this thread (tests and probes: the caches full now).
    pub fn predecode_now(&mut self) {
        let Some(job) = self.predecode_job() else { return };
        let done = job.run();
        self.absorb(done);
    }

    /// The decoded PCM held by the first-use caches, in bytes (all banks and streams; a measuring aid).
    pub fn cached_pcm_bytes(&self) -> usize {
        self.slots.values().flat_map(|s| s.pcm.values()).chain(self.stream_pcm.values()).map(|p| p.data.len() * 2).sum()
    }

    fn predecode_job(&self) -> Option<PredecodeJob> {
        let slot = self.primary?;
        let s = self.slots.get(&slot)?;
        let mut streams: Vec<usize> = Vec::new();
        if self.streams.is_some() {
            for &(id, _) in &s.bank.effects {
                let Some(fx) = s.bank.effect(id).and_then(|b| Effect::parse(b).ok()) else { continue };
                for sub in &fx.subs { if sub.file < 0 { streams.push((-1 - sub.file) as usize); } }
            }
            streams.sort_unstable();
            streams.dedup();
        }
        Some(PredecodeJob { slot, bank: s.bank.clone(), sbf: s.sbf.clone(), streams, table: self.streams.clone() })
    }

    /// Takes a finished background decode into the caches (entries already decoded stay as they are).
    fn absorb_predecoded(&mut self) -> bool {
        let Some(rx) = self.predecoded.as_ref() else { return false };
        match rx.try_recv() {
            Ok(done) => { self.predecoded = None; self.absorb(done); true }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.predecoded = None; false }
        }
    }

    fn absorb(&mut self, done: Predecoded) {
        if let Some(s) = self.slots.get_mut(&done.slot) {
            for (k, p) in done.samples { s.pcm.entry(k).or_insert(p); }
        }
        for (k, p) in done.streams { self.stream_pcm.entry(k).or_insert(p); }
    }

    /// `SFXLoadSoundBank` into `slot` (the index of its hash in `SBINFO.SBI`). The first call names the
    /// level's own bank — the primary lookup slot [M `Sound_Ready` 0x1dceb8].
    pub fn load_bank(&mut self, slot: usize, bank: Bank, sbf: Vec<u8>) {
        if self.primary.is_none() { self.primary = Some(slot); }
        self.slots.insert(slot, Slot { bank, sbf, pcm: HashMap::new() });
    }

    /// A spare bank (`SB_<slot>` of another level set), loaded by the port so a weapon given on a level
    /// whose own bank lacks its sounds still plays: only ids the primary lacks resolve here. The owning
    /// bank's own effect record (radii, `MaxVoices`, priority) and VAG data ride with it, so the voice
    /// limits are the owning bank's, never the level's [S — the game loads one bank; the port extends].
    pub fn load_spare_bank(&mut self, slot: usize, bank: Bank, sbf: Vec<u8>) { self.slots.insert(slot, Slot { bank, sbf, pcm: HashMap::new() }); }

    /// frontend-music: `Sound_Ready`'s front-end case re-points the primary bank on every
    /// front-end load [M 0x1dceb8 case 0x7000048: bank 0xc / 0x38 by `DAT_002e1b11`, so the
    /// jingle pair resolves only its id]. The port keeps the banks resident (the spare-bank
    /// extension above), so the flip just re-points the first lookup. A no-op when the slot is
    /// not resident.
    pub fn set_primary(&mut self, slot: usize) { if self.slots.contains_key(&slot) { self.primary = Some(slot); } }

    /// `SFXSetupListener` (one listener): eye position and the camera's forward and left axes, all × 1000 as the EE
    /// packs them. `Norm` is the camera matrix's row 0, which points to the screen left.
    ///
    /// The companion batch op `SFXSetNumberOfListeners` 0x116ec0 (op 0x18) is single-listener
    /// here by construction: `Sound_Ready` 0x1dceb8 passes 1 in SP and the MPSettings count in
    /// MP, but the EE itself only encodes the first `SFXSetupListener` per batch
    /// (`LimitSFXSetupListenerCount`, docs/systems/sound.md §4), so the PS2 also effectively
    /// rendered one listener [M grep + docs].
    pub fn set_listener(&mut self, pos: [f32; 3], dir: [f32; 3], left: [f32; 3]) {
        let k = |v: [f32; 3]| v.map(|x| (x * 1000.0) as i32);
        (self.listener_pos, self.listener_dir, self.listener_norm) = (k(pos), k(dir), k(left));
    }

    fn pcm(&mut self, slot: usize, k: usize) -> Option<Arc<Pcm>> {
        if self.slots.get(&slot)?.pcm.get(&k).is_none() { self.absorb_predecoded(); }
        let s = self.slots.get_mut(&slot)?;
        if let Some(p) = s.pcm.get(&k) { return Some(p.clone()); }
        let (data, loop_start) = s.bank.decode(&s.sbf, k).ok()?;
        let p = Arc::new(Pcm { data, loop_start });
        nf_formats::workcount::add(if Some(slot) == self.primary { "snd: bank sample decode (first use)" } else { "snd: spare bank sample decode (first use)" }, p.data.len() as u64 * 2);
        s.pcm.insert(k, p.clone());
        Some(p)
    }

    /// `SFXStart3D(id, pos, vel, handle, volume, inner, outer)`; `pos = None` is `SFXStart` (2-D, position zero).
    /// Radii −1 = the effect's. Returns 0 ok, 1 not found / setup failed, 2 list full.
    pub fn start(&mut self, out: &mut Vec<Cmd>, id: u32, pos: Option<[f32; 3]>, handle: u32, radii: Option<(i32, i32)>) -> u32 {
        // `kd = SFXKeyOnFrameDelay; SFXKeyOnFrameDelay = 0` — read and cleared on every start [M §3.2 step 1].
        let kd = std::mem::replace(&mut self.key_on_frame_delay, 0);
        // Slot lookup order: the level's own bank first (bit-identical one-bank behaviour for every id it
        // carries — `Sound_Ready` loads exactly one), then the spares by ascending SBINFO slot (a stable,
        // game-derived order; slot 2, the multiplayer bank, is the weapons superset) [S].
        let mut slots: Vec<usize> = self.primary.into_iter().collect();
        let mut rest: Vec<usize> = self.slots.keys().copied().filter(|s| Some(*s) != self.primary).collect();
        rest.sort();
        slots.extend(rest);
        let Some((slot, fx)) = slots.into_iter().find_map(|s| self.slots[&s].bank.effect(id).and_then(|b| Effect::parse(b).ok()).map(|e| (s, e))) else { return 1 };
        // Precache (§3.2 step 3): only 1-sample streams can be precached. A live countdown item with the same id
        // is taken over by a real start (kd == 0; the port's zero-latency stand-in keyed it on at once, so the
        // audible voice just keeps playing) and a second precache of the same id is refused [M].
        if let Some(k) = self.items.iter().position(|it| it.id == id && it.key_on_delay > 0 && !it.delete) {
            if kd != 0 { return 1; }
            // The takeover keys the set-up voice on now, from the start of the line
            // (`SampleKeyOn(VoiceHandle[0], …)` [M §3.2 step 3]).
            self.items[k].key_on_delay = 0;
            self.items[k].started_when_nis = self.nis_playing;
            if self.items[k].keyed_at.is_none() { self.items[k].keyed_at = Some((self.items[k].counter, self.log_frame)); }
            let held = std::mem::take(&mut self.items[k].held);
            // The key-on clears the voice's end state: the SPU's KON resets ENDX, and a stream's
            // end test (`ES_HasStreamEnded`, HasSampleEnded@6ac's stream arm) starts over with the
            // stream [M sound.md §3.2 step 3, §6]. The voice was set up frames + 5 batches ago, so
            // an end flag the last occupant's key-off release raised after that set-up (the
            // output reports it whenever its callback runs) sits on this voice now; left in
            // place, the next update read the line as ended the batch after its key-on, freed its
            // voice without a key-off, and the next start on that voice cut the line short.
            for c in &held {
                if let Cmd::Play { voice, .. } = c {
                    if let Some(Some(v)) = self.voices.get_mut(*voice as usize) {
                        if crate::sound_log() && !v.playing { eprintln!("[snd] f{} takeover {id:#x}: voice {voice} carried a stale end (cleared by the key-on)", self.log_frame); }
                        v.playing = true;
                        v.fresh = true;
                    }
                }
            }
            if crate::sound_log() { eprintln!("[snd] f{} takeover {id:#x} handle {} keys on {} voice(s)", self.log_frame, self.items[k].handle, held.len()); }
            out.extend(held);
            return 0;
        }
        if kd != 0 && !(fx.count == 1 && fx.subs[0].file < 0) { return 1; }
        if self.items.len() >= MAX_ITEMS { return 2; }
        let p = pos.map_or([0; 3], |v| v.map(|x| (x * 1000.0) as i32));
        let (inner, outer) = radii.unwrap_or((-1, -1));
        let item = Item {
            id, counter: 0, vh: [None; 10], base_volume: [0; 10], pitch: [0; 10], pan: [0; 10], cue_pos: 0, csw: [0; 50], cued: Vec::new(),
            inner: if inner == -1 { fx.inner } else { inner }, outer: if outer == -1 { fx.outer } else { outer }, fx: Arc::new(fx), slot,
            updated: 0, real_pos: p, pos: p, handle, delete: false, fade_kill: false, fade_kill_vol: 100,
            paused: false, key_on_delay: kd, held: Vec::new(),
            gpaused: false,
            sample_hash: 0,
            why: "",
            keyed_at: None,
            expect_frames: 0,
            started_when_nis: self.nis_playing,
            streamed: false,
        };
        self.items.insert(0, item);
        if self.setup(out, 0) { return 0; }
        // A start `SFXSetup` rejected (the distance/budget reject, `max_reject`, or the per-id
        // `max_voices` limit) never keyed a voice and never cued a sample: it goes now, and the
        // start reports the failure. Left in the list it reached the next `update` before the kill
        // pass, and the polyphonic arm indexed its empty `cued` — a crash (at
        // sfx.rs `fx.subs[cued[k]]`) when the front end restarted its music pair over the live one.
        if self.items[0].delete {
            if let Some(r) = self.line_ledger.is_some().then(|| self.line_rec(0)).flatten() { if let Some(l) = self.line_ledger.as_mut() { l.push(r); } }
            self.items.remove(0);
        }
        1
    }

    /// `ES_GetDist`: world units (`√(min Σ(Δ/100)²) / 10`).
    fn dist(&self, it: &Item) -> i32 {
        let s: i64 = (0..3).map(|k| { let d = (self.listener_pos[k] - it.real_pos[k]) / 100; d as i64 * d as i64 }).sum();
        ps2_sqrt(s as u32) as i32 / 10
    }

    /// Other items' live ES handles (`CountAllVoicesActive`).
    fn count_voices(&self, except: usize) -> i32 {
        self.items.iter().enumerate().filter(|(i, _)| *i != except).map(|(_, it)| it.vh.iter().flatten().count() as i32).sum()
    }

    /// `SFXSetup` (0x4220): rejection, budget stealing, the per-id limit, then the sample choice.
    fn setup(&mut self, out: &mut Vec<Cmd>, i: usize) -> bool {
        let fx = self.items[i].fx.clone();
        self.items[i].vh = [None; 10];
        self.started = self.started.min(2000);
        self.items[i].delete = false;
        self.items[i].streamed = false;
        let budget = 15 - self.started / 400;
        let n = self.count_voices(i);
        if fx.tracking == 2 && fx.priority < 100 {
            let it = &self.items[i];
            let d = self.dist(it);
            let mut reject = d > it.outer;
            if !reject {
                let r = (it.outer - it.inner).max(1);
                let v = (100 - ((d - it.inner) * 100) / r).clamp(0, 100);
                reject = v * fx.priority < (n * budget * 2000) / (budget * budget);
            }
            if reject { self.items[i].delete = true; self.items[i].why = "distance-reject"; return false; }
        }
        if n > budget {
            let n2 = self.count_voices(i);
            for _ in 0..(n2 - budget) {
                let mut best: Option<(i32, usize)> = None;
                for (k, it) in self.items.iter().enumerate() {
                    if it.delete || it.streamed || it.fx.tracking == 3 { continue; }
                    if best.is_none_or(|b| it.fx.priority < b.0) { best = Some((it.fx.priority, k)); }
                }
                if let Some((_, k)) = best { self.items[k].delete = true; self.items[k].why = "budget-steal"; }
            }
            if fx.max_reject != 0 { self.items[i].delete = true; self.items[i].why = "max-reject"; return false; }
            if self.items[i].delete { return false; }
        }
        if fx.max_voices != 0 {
            let id = self.items[i].id;
            let same: Vec<usize> = (0..self.items.len()).filter(|&k| k != i && self.items[k].id == id).collect();
            if same.len() as i32 >= fx.max_voices {
                if fx.max_reject != 0 { self.items[i].delete = true; self.items[i].why = "max-reject"; return false; }
                let mut oldest: Option<(i32, usize)> = None;
                for &k in &same { if oldest.is_none_or(|o| self.items[k].counter > o.0) { oldest = Some((self.items[k].counter, k)); } }
                if let Some((_, k)) = oldest { self.items[k].delete = true; self.items[k].why = "max-voices-oldest"; }
            }
        }
        self.started += 100;
        self.items[i].cue_pos = 0;
        if fx.ducker != 0 && (fx.tracking == 0 || fx.tracking == 3) { self.start_ducker(100 - fx.ducker as i32, fx.ducker_length); }
        if fx.multi_sample == 0 {
            let k = self.rnd.rnd(fx.count as i32) as usize;
            if !self.start_sample(out, i, fx.subs[k], 0) { self.items[i].delete = true; self.items[i].why = "no-voice"; return false; }
            self.items[i].csw[0] = self.cue_timer(&fx);
        } else if fx.polyphonic == 0 {
            let n = fx.count;
            self.items[i].cue_pos = n;
            self.items[i].csw[0] = 0;
            let cued: Vec<usize> = if fx.shuffled == 0 { (0..n).map(|k| n - 1 - k).collect() } else {
                let (mut used, mut rem, mut v) = ([false; 50], n as i32, Vec::new());
                for _ in 0..n {
                    let mut r = self.rnd.rnd(rem);
                    let mut idx = 0usize;
                    loop { if r > 0 { idx += 1; } while used[idx] { idx += 1; } let go = r > 0; r -= 1; if !go { break; } }
                    used[idx] = true;
                    rem -= 1;
                    v.push(idx);
                }
                v
            };
            self.items[i].cued = cued;
            self.items[i].cue_pos -= 1;
            let k = self.items[i].cued[self.items[i].cue_pos];
            self.start_sample(out, i, fx.subs[k], 0);
            self.items[i].csw[0] = self.cue_timer(&fx);
        } else {
            for k in 0..fx.count.min(50) {
                self.items[i].csw[k] = self.cue_timer(&fx);
            }
            self.items[i].cued = (0..fx.count).collect();
        }
        true
    }

    fn cue_timer(&mut self, fx: &Effect) -> i32 { fx.min_delay + self.rnd.rnd(fx.max_delay - fx.min_delay) }

    /// `StartSample` (0x3524): a voice (pair), the randomised pitch / volume / pan, then key on.
    fn start_sample(&mut self, out: &mut Vec<Cmd>, i: usize, sub: SubTrack, ch: usize) -> bool {
        let fx = self.items[i].fx.clone();
        let is3d = fx.tracking != 0;
        let slot = self.items[i].slot;
        // A streamed sound (FileRef < 0): `STREAMS.LUT` entry −1 − FileRef, 22 050 Hz, one of two stream slots.
        let streamed = sub.file < 0;
        let (base, looped, pcm) = if streamed {
            self.items[i].streamed = true;
            let busy = self.items.iter().filter(|it| it.vh.iter().flatten().any(|&v| self.voices[v].as_ref().is_some_and(|x| x.stream))).count();
            if busy >= STREAM_SLOTS { return false; }
            let Some(p) = self.stream((-1 - sub.file) as usize) else { return false };
            (STREAM_PITCH, false, Some(p))
        } else {
            let Some(hdr) = self.slots.get(&slot).and_then(|s| s.bank.samples.get(sub.file as usize).copied()) else { return false };
            (hdr.pitch as i32, hdr.looped & 1 != 0, None)
        };
        // ES handles (100) and hardware voices (48; a 3-D sound needs two).
        let es_used: usize = self.items.iter().map(|it| it.vh.iter().flatten().count()).sum();
        if es_used >= ES_HANDLES { return false; }
        let free: Vec<usize> = (0..HW_VOICES).filter(|&v| self.voices[v].is_none()).collect();
        if free.len() < if is3d { 2 } else { 1 } { return false; }
        let Some(pcm) = (match pcm { Some(p) => Some(p), None => self.pcm(slot, sub.file as usize) }) else { return false };
        let (r1, r2, r3) = (self.rnd.sfrnd(), self.rnd.sfrnd(), self.rnd.sfrnd());
        let vol = (sub.volume + ((r2 * sub.volume_rnd) >> 10)).clamp(0, 100);
        let pitch = base + (base * (sub.pitch + ((r1 * sub.pitch_rnd) >> 10))) / 0x3000;
        let pan = (sub.pan + ((r3 * sub.pan_rnd) >> 10)).clamp(-100, 100);
        let (front, rear) = (free[0] as u32, is3d.then(|| free[1] as u32));
        let tail = |after_end| PlayTail { after_end, nis: self.items[i].started_when_nis, pause_in_nis: fx.pause_in_nis != 0 };
        let (tail_f, tail_r) = (tail(self.clock_freed[front as usize]), tail(rear.is_some_and(|r| self.clock_freed[r as usize])));
        self.clock_freed[front as usize] = false;
        if let Some(r) = rear { self.clock_freed[r as usize] = false; }
        let it = &mut self.items[i];
        (it.base_volume[ch], it.pitch[ch], it.pan[ch]) = (vol, pitch, pan);
        if ch == 0 { it.sample_hash = pcm_hash(&pcm); }
        let v = Voice { front, rear, looping: looped, playing: true, pitch: pitch.max(0) as u32, stream: streamed, fresh: true };
        self.voices[front as usize] = Some(v);
        it.vh[ch] = Some(front as usize);
        it.pos = it.real_pos;
        self.get_my_pos(i);
        let (l, r, b) = self.levels(i, ch);
        // `ReverbSend` (SFXParameters+0x00): non-zero at key-on sets the voice's reverb-send bit (VMIXEL/VMIXER) [M].
        let reverb = fx.reverb_send != 0;
        // A precached item (`KeyOnFrameDelay != 0`) is set up but not keyed on [M §3.2]: its key-ons
        // wait on the item for the real start.
        let hold = self.items[i].key_on_delay > 0;
        if crate::sound_log() {
            let it = &self.items[i];
            eprintln!("[snd] f{} start {:#x} handle {} voice {front} rear {:?} len {} pitch {:#x} stream {streamed} held {hold} nis {}",
                self.log_frame, it.id, it.handle, rear, pcm.data.len(), pitch.max(0), it.started_when_nis);
        }
        if ch == 0 && self.items[i].keyed_at.is_none() {
            let step = pitch.max(1) as f64 / 4096.0;
            self.items[i].expect_frames = (pcm.data.len() as f64 / step / crate::CLOCK_FRAME as f64).ceil() as u32;
            if !hold { self.items[i].keyed_at = Some((self.items[i].counter, self.log_frame)); }
        }
        let front_cmd = Cmd::Play { voice: front, pcm: pcm.clone(), pitch: pitch.max(0) as u32, left: l, right: r, delay: 0.0, reverb, tail: tail_f };
        if hold { self.items[i].held.push(front_cmd) } else { out.push(front_cmd) }
        if let Some(rv) = rear {
            self.voices[rv as usize] = Some(Voice { front: rv, rear: None, looping: looped, playing: true, pitch: pitch.max(0) as u32, stream: streamed, fresh: true });
            // Mode ≠ 0: the rear voices are keyed on after `DelayThread(500)` (µs); mode 0 keys them with the front.
            let rear_cmd = Cmd::Play { voice: rv, pcm, pitch: pitch.max(0) as u32, left: b, right: if self.mode == 0 { b } else { -b }, delay: if self.mode == 0 { 0.0 } else { 0.0005 }, reverb, tail: tail_r };
            if hold { self.items[i].held.push(rear_cmd) } else { out.push(rear_cmd) }
        }
        true
    }

    /// `ES_GetMyPos`: the effective position (one listener).
    fn get_my_pos(&mut self, i: usize) {
        let (lp, ld) = (self.listener_pos, self.listener_dir);
        let it = &mut self.items[i];
        match it.fx.tracking {
            3 => { it.inner = 2; it.outer = 3; it.pos = [lp[0] + ld[0], lp[1] + ld[1], lp[2] + ld[2]]; }
            1 => {
                let s: i64 = (0..3).map(|k| { let d = (lp[k] - it.real_pos[k]) / 100; d as i64 * d as i64 }).sum();
                let d = ps2_sqrt(s as u32) as i32 * 100;
                it.pos = [0, 1, 2].map(|k| lp[k] + (d * ld[k]) / 1000);
            }
            _ => it.pos = it.real_pos,
        }
    }

    /// `ES_CombineVolumes` (0x1300) for channel `ch`.
    fn combine(&self, it: &Item, ch: usize) -> i32 {
        let fx = &it.fx;
        let mut v = it.base_volume[ch];
        if it.id == 0x1d7 || it.id == 0x470 { v = (v * self.music_master) / 100; } else {
            v = (((v * self.master * self.mute_sfx) / 100) * 100) / 100;
            if fx.outdoors != 0 { v = (v * self.indoors) / 100; }
            if self.underwater && !UNDERWATER_EXEMPT.contains(&it.id) { v /= 2; }
        }
        v = (((((v * self.fade) / 10000) * it.fade_kill_vol) / 100) * fx.master_volume) / 100;
        if fx.ducker == 0 { v = (v * (100 - (100 - self.ducker_current) / 3)) / 100; }
        (v * v) / 100
    }

    /// `PS2_SFXCalculate3D` (0x1060c) + `PS2_SFXSetup3D` / `Setup2D`: the voice volumes (front left, front right,
    /// rear), each `GSV(level) / 0x3FFF` as a fraction.
    fn levels(&self, i: usize, ch: usize) -> (f32, f32, f32) {
        let it = &self.items[i];
        let vol = self.combine(it, ch);
        let gsv = |v: i32| (((v * 0x3fff) / 100).clamp(0, 0x3fff)) as f32 / 0x3fff as f32;
        match it.fx.tracking {
            0 => {
                let pan = it.pan[ch];
                let (mut l, mut r) = (((-((pan - 100) / 2)) * vol / 100).clamp(0, 100), ((((pan + 100) / 2) * vol) / 100).clamp(0, 100));
                if self.mode == 0 { l = (l + r) / 2; r = l; }
                (gsv(l), gsv(r), 0.0)
            }
            3 => (gsv(vol / 2), gsv(vol / 2), gsv((vol * 30) / 100)),
            _ => {
                let lp = self.listener_pos;
                let dv = [0, 1, 2].map(|k| it.pos[k] - lp[k]);
                let mut u = dv.map(|x| x / 100);
                let s: i64 = u.iter().map(|&x| x as i64 * x as i64).sum();
                let mut d = ps2_sqrt(s as u32) as i32;
                d = (d - it.inner * 10).max(0);
                let rng = ((it.outer - it.inner) * 10).max(10);
                let a = ((1000 - (d * 1000) / rng).max(0) / 10).min(100);
                let att = (a * a) / 100;
                let m = ps2_sqrt(s as u32) as i32;
                if m != 0 { u = u.map(|x| (x * 1000) / m); }
                let dot = |a: P3, b: P3| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / 1000;
                let n = self.listener_norm;
                // `PS2_DotProduct` = Σ / 1000: −1000..1000 for these length-1000 vectors.
                let dl = dot(n, u);
                let dr = dot(n.map(|x| -x), u);
                let db = dot(self.listener_dir.map(|x| -x), u);
                let rear = ((db + 1000) * att) / 2000;
                let front = 100 - rear;
                let mut l = ((((dl + 1000) * att) / 2000) * front) / 100;
                let mut r = ((((dr + 1000) * att) / 2000) * front) / 100;
                let mut b = (rear * 75) / 100;
                if self.mode == 0 { let m = (l + r + b) / 3; (l, r, b) = (m, m, m); }
                (gsv((l.clamp(0, 100) * vol) / 100), gsv((r.clamp(0, 100) * vol) / 100), gsv((b.clamp(0, 100) * vol) / 100))
            }
        }
    }

    /// `SFXSetPositionAndVelocity(pos, vel, handle, id)`: handle 0 / id −1 match everything.
    pub fn set_position(&mut self, handle: u32, id: Option<u32>, pos: [f32; 3]) {
        let p = pos.map(|x| (x * 1000.0) as i32);
        for it in &mut self.items { if (handle == 0 || it.handle == handle) && id.is_none_or(|i| it.id == i) { it.real_pos = p; } }
    }

    /// `SFXRemove(handle, id)`: marked, killed in the next update's kill pass.
    pub fn remove(&mut self, handle: u32, id: Option<u32>) {
        // A remove-all (`Sound_Kill` / `SFXReset`, the level's reset) ends every sound, the
        // tails the mixer still plays out included.
        if handle == 0 && id.is_none() { self.stop_tails = true; }
        for it in &mut self.items { if (handle == 0 || it.handle == handle) && id.is_none_or(|i| it.id == i) { it.delete = true; it.why = "remove"; } }
    }

    fn ended(&self, v: Option<usize>) -> bool {
        match v { None => true, Some(v) => self.voices[v].as_ref().is_none_or(|x| !x.playing && !x.looping) }
    }

    /// `HasSampleEnded` (0x6ac) for the item's first channel: 0 (not ended) while `KeyOnFrameDelay` ≥ 1 [M §3.2].
    fn sample_ended(&self, i: usize) -> bool { self.items[i].key_on_delay <= 0 && self.ended(self.items[i].vh[0]) }

    fn unlock(&mut self, i: usize, ch: usize, out: &mut Vec<Cmd>) {
        if let Some(v) = self.items[i].vh[ch].take() {
            if let Some(x) = self.voices[v].take() {
                self.clock_freed[v] = true;
                if let Some(r) = x.rear { self.voices[r as usize] = None; self.clock_freed[r as usize] = true; let _ = out; }
            }
        }
    }

    /// The global state detached tails follow (`Cmd::Tails`): the sfx level `combine` applies to
    /// every non-music sound (master, mute, fade, under water) as the final-volume factor (the
    /// level is squared, `combine`'s tail), the global pause and the NIS hold.
    fn tails_cmd(&self) -> Cmd {
        let mut f = (self.master * self.mute_sfx) as f32 / 100.0 * self.fade as f32 / 10000.0;
        if self.underwater { f *= 0.5; }
        Cmd::Tails { gain: (f * f).max(0.0), hold: self.paused, nis_hold: self.nis_playing }
    }

    /// `SFXPreCache(id, frames)` (RPC cmd 0x26, IOP 0x39f4): `SFXKeyOnFrameDelay = frames + 5` then `SFXStart(id, 0)`.
    /// Only streams can be precached: the start finds an existing same-id item with a countdown to take over, else
    /// marks the new one `DeleteMe` [M sound.md §3.2 step 3].
    pub fn pre_cache(&mut self, out: &mut Vec<Cmd>, id: u32, frames: i32) {
        self.key_on_frame_delay = frames + 5;
        self.start(out, id, None, 0, None);
    }

    /// `SFXSetEnvironment(reverb, indoors)` (RPC cmd 0x1D; called by `Sound_UpdateListeners`@1dce10 [M]).
    /// `reverb == -0x6768` (-26472) → underwater on, target 0; else target = clamp(reverb, 0, 100).
    /// `indoors != 0` → `SFXNewIndoorsVolume = 50`, else 100.
    pub fn set_environment(&mut self, reverb: i32, indoors: i32) {
        if reverb == -0x6768 { self.underwater = true; self.reverb_target = 0; }
        else { self.underwater = false; self.reverb_target = reverb.clamp(0, 100); }
        self.indoors_target = if indoors != 0 { 50 } else { 100 };
    }

    /// The last `SFXSetEnvironment` state: (reverb target, underwater, indoors target) — the reverb
    /// target is what `SFXUpdateEnvironment` ramps `SFXReverb` toward, the indoors target is what the
    /// EE's second argument selects (50 = the muffled mix). Test accessor for the env-feed tests
    /// (`fix-room-sound`) [M 0x0db4, 0x0e60].
    pub fn environment(&self) -> (i32, bool, i32) { (self.reverb_target, self.underwater, self.indoors_target) }

    /// `SFXFadeDown(fadeMusic)` (RPC cmd 6): start a fade-down. `music` copies `FadeVolume`→`FadeMusicVolume` [M].
    pub fn fade_down(&mut self, music: bool) {
        self.fade_status = 1;
        self.fade_start = self.timer_ms;
        self.fade_music = music as i32;
    }

    /// A fade-down is running (`FadeStatus` 1).
    pub fn fading_down(&self) -> bool { self.fade_status == 1 }

    /// `SFXFadeUp(fadeMusic)` (RPC cmd 7): fade-up always starts from 0 [M].
    pub fn fade_up(&mut self, music: bool) {
        self.fade = 0;
        self.fade_status = 2;
        self.fade_start = self.timer_ms;
        self.fade_music = music as i32;
    }

    /// `ES_StartDucker(target, len)` (0x83c8): StartTime = now, Duration = len, DuckerVolume = target [M].
    fn start_ducker(&mut self, target: i32, len: i32) {
        self.ducker_start = self.timer_ms;
        self.ducker_duration = len;
        self.ducker_volume = target;
    }

    /// `ES_StopDucker` (on `NisQuitten`): Duration = 0, so `passed` is true and the duck recovers fast [M].
    fn stop_ducker(&mut self) { self.ducker_duration = 0; self.ducker_start = self.timer_ms; }

    /// Sets the `NisQuitten` flag (a cut-scene is quitting); `ES_StopDucker` runs next `SFXUpdate` [M].
    pub fn set_nis_quitten(&mut self, on: bool) { self.nis_quitten = on; }

    /// Sets `NisPlaying` (RPC op 0x19, emitted by `SFXUpdate` when it changed): `PauseInNis` sounds pause while
    /// it is set [M sound.md §8, `ES_HandleNisPauseSfx`].
    pub fn set_nis_playing(&mut self, on: bool) { self.nis_playing = on; }

    /// `SFXUpdateEnvironment` (0xe60): `SFXReverb` moves toward `reverb_target` by at most +16 (rising) / −4 (falling)
    /// per frame; `SFXIndoorsVolume` moves ±4. Returns the new reverb depth 0..1 (EVOL = r·80/100·0x3FFF) [M].
    fn update_environment(&mut self) -> f32 {
        if self.reverb < self.reverb_target { self.reverb = (self.reverb + 16).min(self.reverb_target); }
        else if self.reverb > self.reverb_target { self.reverb = (self.reverb - 4).max(self.reverb_target); }
        if self.indoors < self.indoors_target { self.indoors = (self.indoors + 4).min(self.indoors_target); }
        else if self.indoors > self.indoors_target { self.indoors = (self.indoors - 4).max(self.indoors_target); }
        // `psiSetReverb`: EVOL = (((r*80)/100)*0x3FFF)/100 → 0..0x3FFF; the 80 % ceiling is the game's max send depth [M].
        let evol = ((self.reverb * 80) / 100 * 0x3fff) / 100;
        evol as f32 / 0x3fff as f32
    }

    /// `ES_UpdateDucker` (0x8438): once per `SFXUpdate` [M].
    fn update_ducker(&mut self) {
        let now = self.timer_ms;
        // `passed = (now-StartTime >= -0x40000000) && (now-StartTime > Duration)`: the first term guards against
        // wrap (a huge negative means StartTime is in the future); with i32 ms this is always satisfied post-start.
        let elapsed = now.wrapping_sub(self.ducker_start);
        let passed = elapsed >= -0x4000_0000 && elapsed > self.ducker_duration;
        let s = (self.ducker_volume - self.ducker_current) * 1024;
        if s != 0 {
            // `s = (passed ? s/15 : s/6) >> 10`, then if 0 take the sign (so a tiny step still creeps) [M].
            let div = if passed { 15 } else { 6 };
            let mut step = (s / div) >> 10;
            if step == 0 { step = if s > 0 { 1 } else { -1 }; }
            self.ducker_current += step;
        }
        if passed { self.ducker_volume = 100; }
    }

    /// `SFXFadeUpdate` (0xf8c): when `FadeStatus != 0`, `FadeVolume = 10000 - 5*(t-t0)` (down) or `5*(t-t0)` (up),
    /// clamped 0..10000; at the limit `FadeStatus = 0` (a 2 s fade). `FadeMusic` copies into `FadeMusicVolume` [M].
    fn fade_update(&mut self) {
        if self.fade_status == 0 { return; }
        let t = self.timer_ms - self.fade_start;
        let v = if self.fade_status == 1 { 10000 - 5 * t } else { 5 * t };
        if v <= 0 { self.fade = 0; self.fade_status = 0; }
        else if v >= 10000 { self.fade = 10000; self.fade_status = 0; }
        else { self.fade = v; }
        if self.fade_music != 0 { self.fade_music_volume = self.fade; }
    }

    /// `SFXUpdate` (0x4ee4): once per game frame. `ended`: hardware voices that reached their end flag.
    /// Returns the reverb depth 0..1 (`EVOL`) the output should apply this frame [M §6 step 2].
    pub fn update(&mut self, out: &mut Vec<Cmd>, ended: &[u32]) -> f32 {
        for &e in ended {
            if let Some(Some(v)) = self.voices.get_mut(e as usize) {
                if crate::sound_log() {
                    let owner = self.items.iter().find(|it| it.vh.iter().flatten().any(|&h| h == e as usize));
                    eprintln!("[snd] f{} end flag voice {e} fresh {} -> {}", self.log_frame, v.fresh,
                        owner.map_or("no item".to_string(), |it| format!("item {:#x} handle {} after {} updates held {}", it.id, it.handle, it.counter, it.key_on_delay > 0)));
                }
                v.playing = v.fresh && v.playing;
            }
        }
        for v in self.voices.iter_mut().flatten() { v.fresh = false; }
        if self.started > 0 { self.started = self.started * 9 / 10; }
        // §6 step 2: `SFXUpdateEnvironment; ES_UpdateDucker; SFXFadeUpdate; if NisQuitten: ES_StopDucker` [M].
        // The timer advances ~17 ms/frame (the port's fixed 60 Hz; the IOP quantises to 100 ms — the 2 s fade holds).
        self.timer_ms = self.timer_ms.wrapping_add(FRAME_MS);
        let reverb_depth = self.update_environment();
        self.update_ducker();
        self.fade_update();
        if self.nis_quitten { self.stop_ducker(); }
        // §6 step 3's second half: `For all items: if NisQuitten && StartedWhenNisPlaying:
        // FadeAndKill=1` — the skip's dialogue kill. `NisPlaying` has already dropped by then (the
        // EE's event 5 cleared it), so only the lines that started before the skip are hit; the
        // step-4 loop then spends FadeAndKillVolume (−5/frame from 100, ≈21 frames) [M §6].
        if self.nis_quitten {
            for it in &mut self.items { if it.started_when_nis { it.fade_kill = true; } }
        }
        for it in &mut self.items { it.updated = 0; }
        let mut i = 0;
        while i < self.items.len() {
            let fx = self.items[i].fx.clone();
            {
                let it = &mut self.items[i];
                // The global pause skips the item entirely — no counter, no 3-D update, no end test,
                // no recompute (`SFXUpdate`'s Paused check, item+0x290) [M sound.md §8].
                if it.gpaused { i += 1; continue; }
                // `ES_HandleNisPauseSfx` (§8): a `PauseInNis` sound pauses while an NIS plays — the live voices get
                // pitch 0 and the item is skipped (no counter, no 3-D update, no end test); unpausing restores the
                // pitch on the next full update [M].
                let want = self.nis_playing && fx.pause_in_nis != 0;
                if want && !it.paused {
                    Self::pause_item_voices(&self.voices, it, out);
                }
                it.paused = want;
                // The precache countdown (`KeyOnFrameDelay`): counts down once per frame; a silent pre-setup
                // that reaches 0 without a real start is deleted [M §3.2].
                if it.key_on_delay > 0 {
                    it.key_on_delay -= 1;
                    if it.key_on_delay == 0 && !it.held.is_empty() { it.held.clear(); it.delete = true; it.why = "precache-expired"; }
                }
                if it.paused { i += 1; continue; }
                if it.fade_kill { it.fade_kill_vol -= 5; if it.fade_kill_vol < 0 { it.fade_kill_vol = 0; it.delete = true; it.why = "nis-quit-fade"; } }
                it.updated += 1;
                it.counter += 1;
            }
            let mut rerun = false;
            if fx.multi_sample == 0 {
                if self.sample_ended(i) { self.unlock(i, 0, out); rerun = self.ending(out, i); }
            } else if fx.polyphonic == 0 {
                if self.sample_ended(i) {
                    self.unlock(i, 0, out);
                    if self.items[i].cue_pos == 0 { rerun = self.ending(out, i); } else {
                        let c = self.items[i].csw[0];
                        self.items[i].csw[0] -= 1;
                        if c < 1 {
                            self.items[i].cue_pos -= 1;
                            let k = self.items[i].cued[self.items[i].cue_pos];
                            self.start_sample(out, i, fx.subs[k], 0);
                            self.items[i].csw[0] = self.cue_timer(&fx);
                        }
                    }
                }
            } else {
                let (mut started, mut busy) = (false, false);
                for k in 0..fx.count.min(10) {
                    let c = self.items[i].csw[k];
                    if c == 0 { let s = fx.subs[self.items[i].cued[k]]; self.start_sample(out, i, s, k); self.items[i].csw[k] = -1; started = true; }
                    else if c < 1 { if self.ended(self.items[i].vh[k]) { self.unlock(i, k, out); } else { busy = true; } }
                    else { self.items[i].csw[k] -= 1; busy = true; }
                }
                if !started && !busy { rerun = self.ending(out, i); }
            }
            // Recompute every live channel's volumes (3-D position, attenuation and globals).
            self.get_my_pos(i);
            for ch in 0..10 {
                let Some(v) = self.items[i].vh[ch] else { continue };
                let (l, r, b) = self.levels(i, ch);
                let Some(vx) = self.voices[v].clone() else { continue };
                out.push(Cmd::Set { voice: vx.front, pitch: vx.pitch, left: l, right: r });
                if let Some(rv) = vx.rear { out.push(Cmd::Set { voice: rv, pitch: vx.pitch, left: b, right: if self.mode == 0 { b } else { -b } }); }
            }
            if !rerun { i += 1; }
        }
        // Kill pass: key off and free.
        let mut k = 0;
        while k < self.items.len() {
            if self.items[k].delete {
                if crate::sound_log() {
                    let it = &self.items[k];
                    eprintln!("[snd] f{} kill {:#x} handle {} why {} after {} updates", self.log_frame, it.id, it.handle, if it.why.is_empty() { "?" } else { it.why }, it.counter);
                }
                if self.line_ledger.is_some() || crate::line_log() {
                    if let Some(r) = self.line_rec(k) {
                        if crate::line_log() {
                            eprintln!("[line] id {:#x} handle {} f{}-f{} played {} expect {} why {} live {} stream {} loop {} multi {} keyed {}",
                                r.id, r.handle, r.start_frame, r.end_frame, r.played_frames, r.expect_frames, r.why, r.voice_live, r.streamed, r.looped, r.multi, r.keyed);
                        }
                        if let Some(l) = self.line_ledger.as_mut() { l.push(r); }
                    }
                }
                for ch in 0..10 {
                    if let Some(v) = self.items[k].vh[ch].take() {
                        if let Some(x) = self.voices[v].take() {
                            out.push(Cmd::Stop { voice: x.front });
                            self.clock_freed[x.front as usize] = false;
                            if let Some(r) = x.rear { out.push(Cmd::Stop { voice: r }); self.voices[r as usize] = None; self.clock_freed[r as usize] = false; }
                        }
                    }
                }
                self.items.remove(k);
            } else { k += 1; }
        }
        self.active = self.items.iter().map(|it| (it.id, it.handle)).collect();
        // Detached tails (the mixer's one-shots that outlived the frame clock's end): the skip's /
        // NIS end's fade-kill reaches those of NIS-started sounds like the items above, a
        // remove-all reaches every one, and they follow the global level and pause.
        if self.nis_quitten { out.push(Cmd::StopTails { nis_only: true }); }
        if std::mem::take(&mut self.stop_tails) { out.push(Cmd::StopTails { nis_only: false }); }
        out.push(self.tails_cmd());
        reverb_depth
    }

    /// The ledger row of item `k` (`keyed` false when it never keyed a voice).
    fn line_rec(&self, k: usize) -> Option<LineRec> {
        let it = &self.items[k];
        let (c0, f0, keyed) = match it.keyed_at { Some((c, f)) => (c, f, true), None => (it.counter, self.log_frame, false) };
        Some(LineRec { keyed, id: it.id, handle: it.handle, streamed: it.streamed || it.fx.subs.first().is_some_and(|s| s.file < 0),
            looped: it.fx.looped != 0 || it.vh.iter().flatten().any(|&v| self.voices[v].as_ref().is_some_and(|x| x.looping)),
            multi: it.fx.multi_sample != 0, start_frame: f0, end_frame: self.log_frame, expect_frames: it.expect_frames,
            played_frames: (it.counter - c0).max(0) as u32, why: it.why,
            voice_live: it.vh[0].is_some_and(|v| self.voices[v].as_ref().is_some_and(|x| x.playing)) })
    }

    /// The ledger rows of the items still alive (tests): `why` "".
    pub fn live_line_recs(&self) -> Vec<LineRec> {
        (0..self.items.len()).filter_map(|k| self.line_rec(k).map(|mut r| { r.why = ""; r })).filter(|r| r.keyed).collect()
    }

    /// `SFXUpdateEnding` (0x4e20): delete, or for `Loop` re-trigger after the cue delay. True = process again now.
    fn ending(&mut self, out: &mut Vec<Cmd>, i: usize) -> bool {
        let fx = self.items[i].fx.clone();
        if fx.looped == 0 { self.items[i].delete = true; self.items[i].why = "sample-ended"; return false; }
        let c = self.items[i].csw[0];
        self.items[i].csw[0] -= 1;
        c < 1 && self.setup(out, i) && self.items[i].updated < 2
    }

    /// `SFXIsSFXPlaying(handle, −1)`: the handle is in the active data.
    pub fn is_playing(&self, handle: u32) -> bool { self.active.iter().any(|a| a.1 == handle) }

    /// Live items (tests).
    pub fn items(&self) -> usize { self.items.len() }

    /// Probe (read-only, tests): every item's (id, delete, fade_kill, started_when_nis, looping) —
    /// the skip's dialogue kill is asserted through these; `looping` (any live voice's loop bit)
    /// tells the NIS score (which never ends on its own) from the one-shot lines.
    pub fn items_probe(&self) -> Vec<(u32, bool, bool, bool, bool)> {
        self.items.iter().map(|it| (it.id, it.delete, it.fade_kill, it.started_when_nis,
            it.vh.iter().flatten().any(|v| self.voices[*v].as_ref().is_some_and(|vo| vo.looping)))).collect()
    }

    /// The pitch-0 pause of one item's live voices (front + rear): the NIS pause's edge and the
    /// global pause's edge [M sound.md §8]. The port adds volume 0 — the SPU's pitch 0 alone would
    /// hold one sample audible — the NIS-pause precedent [S].
    fn pause_item_voices(voices: &[Option<Voice>], it: &Item, out: &mut Vec<Cmd>) {
        for ch in 0..10 {
            if let Some(v) = it.vh[ch] { if let Some(vx) = voices[v].as_ref() { out.push(Cmd::Set { voice: vx.front, pitch: 0, left: 0.0, right: 0.0 }); if let Some(r) = vx.rear { out.push(Cmd::Set { voice: r, pitch: 0, left: 0.0, right: 0.0 }); } } }
        }
    }

    /// The global pause: `SFXPause` (batch op 9) / `SFXUnPause` (op 0xa) [M sound.md §0 table, §8].
    /// Pausing pitch-0s every item live NOW (`ES_PauseSfx` 0x1648 walks the active list); items
    /// started while paused are left alone — the menu's own sounds play under the pause [M §3.2
    /// `StartedWhenPaused`]. The unpause emits nothing: the next full update's per-channel recompute
    /// restores pitch and volumes (the NIS pause's restore) [M]. `out` takes the edge commands — the
    /// host stops ticking the sim while a menu is up, so the pause must reach the output at once.
    pub fn set_paused(&mut self, on: bool, out: &mut Vec<Cmd>) {
        if self.paused == on { return; }
        self.paused = on;
        if on {
            // `ES_PauseSfx`: every item on the active list gets Paused (+0x290) and pitch-0 voices [M §8].
            for it in &mut self.items { it.gpaused = true; Self::pause_item_voices(&self.voices, it, out); }
        } else {
            for it in &mut self.items { it.gpaused = false; }
        }
        // The pause edge reaches the detached tails at once too (no update runs under the menu).
        out.push(self.tails_cmd());
    }

    /// The pause state (tests; the host's re-apply after a level reload swaps the driver).
    pub fn paused(&self) -> bool { self.paused }
    /// The bank slot each live item's effect resolved from (tests): the level's own slot for every id it
    /// carries, a spare's slot only for ids it lacks.
    pub fn item_slots(&self) -> Vec<usize> { self.items.iter().map(|it| it.slot).collect() }

    /// The FNV-1a hash of channel 0's started sample for `id` (tests, fix-weapon-sounds): the played
    /// VAG's decoded PCM, checkable against the owning bank's own decode (numbers only).
    pub fn played_sample_hash(&self, id: u32) -> Option<u64> { self.items.iter().find(|it| it.id == id).map(|it| it.sample_hash).filter(|&h| h != 0) }

    /// The bank slot `id`'s live item resolved from (tests): the level's own slot for ids it carries,
    /// a spare's slot only for ids it lacks.
    pub fn item_slot(&self, id: u32) -> Option<usize> { self.items.iter().find(|it| it.id == id).map(|it| it.slot) }

    /// rocket-sound-leak test hook: the live item's tracked 3-D position (`SFXSetPositionAndVelocity`'s
    /// target, item `real_pos`, /1000 back to units), first item with the id.
    pub fn item_pos(&self, id: u32) -> Option<[f32; 3]> { self.items.iter().find(|it| it.id == id).map(|it| it.real_pos.map(|x| x as f32 / 1000.0)) }

    /// The ids of the live items (tests).
    pub fn ids(&self) -> Vec<u32> { self.items.iter().map(|it| it.id).collect() }

    /// The hardware voices of live LOOPED items (tests, bathhouse-voices-02b): the headless stand-in
    /// ends every non-looping voice each tick (the stream slots free for the next start) but must
    /// keep the looped ambients the game keeps (a looped sample never reports its end on hardware).
    pub fn looping_voice_ids(&self) -> Vec<u32> {
        let mut out = Vec::new();
        for it in &self.items {
            if it.vh.iter().flatten().any(|&v| self.voices[v].as_ref().is_some_and(|x| x.looping)) {
                for v in it.vh.iter().flatten() {
                    if let Some(x) = self.voices[*v].as_ref() { out.push(x.front); if let Some(r) = x.rear { out.push(r); } }
                }
            }
        }
        out
    }
}

/// The driver plus the sound output, fed by the EE layer's commands once per game tick.
pub struct Sound {
    pub driver: Driver,
    pub output: Option<Output>,
    /// bathhouse-voices-02b test hook: when set, every batch's commands are appended here too (the
    /// real path with `output: None` drops them) — the mixer's Play/Set volumes per voice, asserted
    /// as "what reaches the mixer" ([M] the mixer's gain for a voice is exactly these fields).
    pub captured: Option<std::sync::Arc<std::sync::Mutex<Vec<Cmd>>>>,
    /// The level's music: track number, marker file and SSD; the stream player once started; the EE's music
    /// commands of the last frame (sent with this frame's batch).
    pub music_files: Option<(i32, nf_formats::music::Smf, std::sync::Arc<Vec<u8>>)>,
    pub music: Option<crate::music::Player>,
    pub music_pending: Vec<(i32, i32, i32)>,
}

impl Sound {
    /// Runs one batch: the EE commands, then `SFXUpdate`, and sends the voice changes to the output.
    ///
    /// The game transports these EE→IOP command buffers over SIF RPC: `isceSifSendCmd` 0x23dab0
    /// wraps `_sceSifSendCmd` inside the RPC handlers `_request_rdata` 0x23e020 (jal 0x23e078) /
    /// `_request_bind` 0x23e0d0 (jal 0x23e178), both registered by `sceSifInitRpc` 0x23dcc8 at
    /// boot [M scan+decompile; docs/systems/ps2-sdk-glue.md]. The port executes the batch in
    /// process — this fn is the send.
    pub fn batch(&mut self, f: impl FnOnce(&mut Driver, &mut Vec<Cmd>)) {
        let mut out = Vec::new();
        f(&mut self.driver, &mut out);
        // No device: the clock stands in for the SPU's end flags, so one-shots end by their length.
        // The end flags come from the frame clock, device or not: the SPU runs in lockstep with the
        // game's frames (800 samples per 60 Hz frame), so `Sound_IsFinnished` and every voice-busy
        // gate read the same frame on every machine. The device's own end list (its wall clock)
        // is drained and dropped — it drifts with the render rate and the audio thread.
        if let Some(o) = &self.output { let _ = o.take_ended(); }
        let ended = self.driver.clock.advance();
        let reverb_depth = self.driver.update(&mut out, &ended);
        // `PS2_SetupReverb`'s EVOL depth (the reverb send level), written to the output [M sound.md §5.5].
        out.push(Cmd::Reverb { depth: reverb_depth });
        // The music commands queued last frame (op 0x11 start / 0x13 jump), then `SFXUpdateStreams`.
        for (kind, a, b) in std::mem::take(&mut self.music_pending) {
            match kind {
                0 => if let Some((track, smf, ssd)) = &self.music_files { if *track == a { self.music = Some(crate::music::Player::start(smf.clone(), ssd.clone(), b, &mut out)); } },
                _ => if let Some(p) = self.music.as_mut() { p.request(a, b != 0); },
            }
        }
        if let Some(p) = self.music.as_mut() {
            // A device's playhead runs on the audio thread (the IOP streams in real time on the PS2);
            // with no device the frame clock stands in (music-section-parity).
            let played = match &self.output { Some(o) => o.music_played(), None => self.driver.clock.music_played() };
            p.update(played, &mut out);
            // `ES_MusicSetVolume`: music ducks to `DuckerCurrentVolume` and fades with `FadeMusicVolume` [M §5.5].
            out.push(Cmd::MusicGain(p.gain(self.driver.music_master, self.driver.ducker_current, self.driver.fade_music_volume)));
        }
        if let Some(c) = &self.captured { c.lock().unwrap().extend(out.iter().cloned()); }
        self.driver.clock.apply(&out);
        if let Some(o) = &self.output { o.send(out); }
    }

    /// The pause page's sound hold: `MenuManager_Create` with `pause_sound` runs `SFXPause` (op 9) +
    /// `SFXPauseAllStreams` (op 0x16); `MenuManager_Delete` runs the unpause pair (0xa / 0x17)
    /// [M 0x21b908:121-124, 0x21c2b0:11-22]. The host stops ticking the sim while a menu is up, so
    /// the commands go to the output here and now — the next `batch` only runs after the menu closes.
    /// `SFXStopMusic` (op 0x12): the stream ends now, its queued buffers with it [M 0x1168e8].
    pub fn stop_music(&mut self) {
        self.music = None;
        self.music_pending.clear();
        if let Some(c) = &self.captured { c.lock().unwrap().push(Cmd::MusicStop); }
        if let Some(o) = &self.output { o.send([Cmd::MusicStop]); }
    }

    /// `SFXReset` (`Sound_Kill` [M 0x1ddfd0]): every item and the music end now.
    pub fn reset(&mut self) {
        self.stop_music();
        self.batch(|drv, _| drv.remove(0, None));
    }

    pub fn set_paused(&mut self, paused: bool) {
        let mut out = Vec::new();
        self.driver.set_paused(paused, &mut out);
        self.driver.clock.apply(&out);
        if let Some(o) = &self.output { o.set_paused(paused); o.send(out); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqrt_and_rng_match_the_driver() {
        // `PS2_SquareRoot`: overshoots by one for small squares, unconverged for large inputs (sqrtsim).
        assert_eq!([0, 2, 3, 5, 8, 15, 24, 100, 10000, 250_000, 1_000_000, 4_000_000].map(ps2_sqrt), [0, 1, 2, 3, 3, 4, 5, 11, 101, 518, 1297, 4243]);
        let mut r = Rnd::default();
        let a = (r.rnd(100), r.rnd(100), r.rnd(0));
        let mut r2 = Rnd::default();
        assert_eq!(a, (r2.rnd(100), r2.rnd(100), 0));
        // Sister: an exact square root would give 1000 for 1e6.
        assert_ne!(ps2_sqrt(1_000_000), 1000);
    }

    /// A bank with one sample (two ADPCM frames, end flag) and effect 7: full 3-D, inner 2, outer 30, priority 50, volume 100.
    fn one_sound_bank() -> (Bank, Vec<u8>) {
        let mut shf = 1u32.to_le_bytes().to_vec();
        for w in [0u32, 0, 32, 0x1000, 0, 1, 4, 0, 0] { shf.extend(w.to_le_bytes()); }
        let mut sbf = vec![0u8; 32];
        sbf[2..16].fill(0x77);
        sbf[17] = 1; // end flag on the second frame
        let mut sfx = 1u32.to_le_bytes().to_vec();
        sfx.extend(7u32.to_le_bytes());
        sfx.extend(12u32.to_le_bytes());
        let mut blk = vec![0u8; 0x44 + 28 * 2];
        for (o, v) in [(4usize, 2i32), (8, 2), (0xc, 30), (0x14, 50), (0x28, 100), (0x40, 1), (0x44 + 12, 100)] { blk[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
        sfx.extend(blk);
        (Bank::parse(&shf, &sfx).unwrap(), sbf)
    }

    fn front_levels(pos: [f32; 3]) -> (f32, f32) {
        let mut d = Driver::new();
        let (b, sbf) = one_sound_bank();
        d.load_bank(4, b, sbf);
        // Facing +z; the screen-left axis is +x (up × forward).
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 7, Some(pos), 1, None), 0);
        match out.first() { Some(Cmd::Play { left, right, .. }) => (*left, *right), o => panic!("{o:?}") }
    }

    #[test]
    fn a_sound_on_the_left_is_louder_on_the_left_and_fades_with_distance() {
        let (l, r) = front_levels([5.0, 0.0, 0.0]);
        assert!(l > r && r >= 0.0, "{l} {r}");
        let (l2, _) = front_levels([20.0, 0.0, 0.0]);
        assert!(l2 < l, "{l2} {l}");
        // Sister: beyond the outer radius the sound is rejected (no voice).
        let mut d = Driver::new();
        let (b, sbf) = one_sound_bank();
        d.load_bank(4, b, sbf);
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 7, Some([40.0, 0.0, 0.0]), 1, None), 1);
        assert!(out.is_empty());
    }

    /// `SFXFadeUpdate` (0xf8c): a fade-down reaches 0 after ~2 s (≈120 frames at 60 Hz) and clears `FadeStatus`;
    /// the music volume tracks it when `fade_music` is set. Sister: with `fade_music` off, music stays full.
    #[test]
    fn fade_down_reaches_zero_in_two_seconds_and_tracks_music() {
        let mut d = Driver::new();
        d.fade_down(true);
        assert_eq!(d.fade_status, 1);
        // 100 frames (< 2 s): still fading, not yet 0.
        for _ in 0..100 { d.update(&mut Vec::new(), &[]); }
        assert!(d.fade > 0 && d.fade < 10000, "mid-fade: {}", d.fade);
        assert_eq!(d.fade_music_volume, d.fade, "music tracks the SFX fade");
        // Past 2 s: clamped to 0, status cleared.
        for _ in 0..40 { d.update(&mut Vec::new(), &[]); }
        assert_eq!(d.fade, 0);
        assert_eq!(d.fade_status, 0);
        // Sister: fade-up starts from 0 and reaches 10000.
        d.fade_up(false);
        assert_eq!(d.fade, 0, "fade-up starts from 0");
        for _ in 0..200 { d.update(&mut Vec::new(), &[]); }
        assert_eq!(d.fade, 10000);
        assert_eq!(d.fade_music_volume, 0, "music not touched when fade_music is off");
    }

    /// The global pause (`SFXPause` batch op 9 / `SFXUnPause` op 0xa — what `MenuManager_Create`
    /// with `pause_sound` runs [M 0x21b908:121-124]): every item live at the pause gets pitch 0 and
    /// is skipped by `SFXUpdate` (no recompute, no counter, no end test); a start *while* paused
    /// still keys on (the menu's own sounds); the unpause restores on the next full update
    /// [M sound.md §8, `ES_PauseSfx` 0x1648, `psiSamplePause` 0xf46c].
    #[test]
    fn the_global_pause_holds_items_and_a_start_while_paused_still_keys_on() {
        let mut d = Driver::new();
        let (b, sbf) = one_sound_bank();
        d.load_bank(4, b, sbf);
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None);
        d.update(&mut out, &[]);
        assert!(out.iter().any(|c| matches!(c, Cmd::Play { .. })), "the ambient keyed on: {out:?}");
        // Sister (unpaused): each update recomputes the live channels at the item's pitch.
        let mut out = Vec::new();
        d.update(&mut out, &[]);
        assert!(out.iter().any(|c| matches!(c, Cmd::Set { pitch: p, .. } if *p != 0)), "unpaused the recompute runs: {out:?}");
        // The pause edge: the live voices get pitch 0 (the NIS-pause shape, + volume 0).
        let mut edge = Vec::new();
        d.set_paused(true, &mut edge);
        assert!(edge.iter().any(|c| matches!(c, Cmd::Set { pitch: 0, left: 0.0, right: 0.0, .. })), "the pause pitches the live voices to 0: {edge:?}");
        // While paused the item is skipped: no recompute, no key-ons.
        let mut out = Vec::new();
        d.update(&mut out, &[]);
        assert!(!out.iter().any(|c| matches!(c, Cmd::Set { pitch: p, .. } if *p != 0)), "paused the item is skipped: {out:?}");
        assert!(!out.iter().any(|c| matches!(c, Cmd::Play { .. })), "paused no key-ons: {out:?}");
        // A start while the pause is up still keys on — the menu's own sounds.
        let mut out = Vec::new();
        d.start(&mut out, 7, None, 2, None);
        assert!(out.iter().any(|c| matches!(c, Cmd::Play { .. })), "a start while paused keys on: {out:?}");
        let mut out = Vec::new();
        d.update(&mut out, &[]);
        assert!(out.iter().any(|c| matches!(c, Cmd::Set { pitch: p, .. } if *p != 0)), "the while-paused start plays: {out:?}");
        // The unpause: the next full update restores the pitch/volume recompute.
        let mut edge = Vec::new();
        d.set_paused(false, &mut edge);
        let mut out = Vec::new();
        d.update(&mut out, &[]);
        assert!(out.iter().any(|c| matches!(c, Cmd::Set { pitch: p, .. } if *p != 0)), "unpaused the recompute returns: {out:?}");
        // Sister: the pause is a state, not a level — a second set emits no edge.
        let mut e1 = Vec::new();
        d.set_paused(true, &mut e1);
        assert!(!e1.is_empty(), "the re-pause re-pitches the live voices: {e1:?}");
        let mut e2 = Vec::new();
        d.set_paused(true, &mut e2);
        assert!(e2.is_empty(), "the second pause edge is empty: {e2:?}");
    }

    /// `ES_StartDucker` / `ES_UpdateDucker` (0x83c8/0x8438): `DuckerCurrentVolume` creeps toward the target while
    /// within the duration (rate s/6), then fast (s/15) once passed; at 100 it stops. Sister: a sound with no ducker
    /// flag never starts one.
    #[test]
    fn ducker_creeps_toward_target_then_recovers() {
        let mut d = Driver::new();
        // target = 100 - ducker(80) = 20; duration 0 ms → passed immediately → fast recovery toward 100, but the
        // target is 20 first, then 100 once passed. Use a positive duration so the slow phase runs.
        d.start_ducker(20, 1000);
        assert_eq!(d.ducker_volume, 20);
        // Within the 1000 ms duration: slow phase (s/6) toward 20 — ducker_current drops below 100.
        for _ in 0..5 { d.update(&mut Vec::new(), &[]); }
        assert!(d.ducker_current < 100, "ducked: {}", d.ducker_current);
        assert!(d.ducker_current > 20, "not yet at target: {}", d.ducker_current);
        // Past the duration: DuckerVolume becomes 100 and it recovers back up.
        for _ in 0..200 { d.update(&mut Vec::new(), &[]); }
        assert_eq!(d.ducker_volume, 100);
        assert!(d.ducker_current > 20, "recovering: {}", d.ducker_current);
        // Sister: without a ducker, ducker_current stays at 100 (full music volume).
        let mut d2 = Driver::new();
        for _ in 0..50 { d2.update(&mut Vec::new(), &[]); }
        assert_eq!(d2.ducker_current, 100);
    }

    /// `SFXSetEnvironment` (0x1D) + `SFXUpdateEnvironment` (0xe60): the underwater flag, the reverb target clamp,
    /// the ±16/−4 envelope, and the indoors volume. Sister: reverb falls slower than it rises.
    #[test]
    fn environment_envelope_and_underwater() {
        let mut d = Driver::new();
        // Underwater: reverb == -0x6768 → underwater on, target 0.
        d.set_environment(-0x6768, 1);
        assert!(d.underwater);
        assert_eq!(d.reverb_target, 0);
        assert_eq!(d.indoors_target, 50, "indoors → 50");
        // A normal reverb target of 90.
        d.set_environment(90, 0);
        assert!(!d.underwater);
        assert_eq!(d.reverb_target, 90);
        assert_eq!(d.indoors_target, 100, "outdoors → 100");
        // Rising at +16/frame from 0: after 3 frames, 48 (not yet 90).
        for _ in 0..3 { d.update(&mut Vec::new(), &[]); }
        assert_eq!(d.reverb, 48, "rising +16: {}", d.reverb);
        // Sister: falling is at −4/frame (slower). Drop the target to 0 and check it falls by 4 in one frame.
        d.set_environment(0, 0);
        let before = d.reverb;
        d.update(&mut Vec::new(), &[]);
        assert_eq!(d.reverb, before - 4, "falling −4");
        // Out-of-range reverb is clamped.
        d.set_environment(500, 0);
        assert_eq!(d.reverb_target, 100);
    }

    /// `SFXRemove(0, id)` kills EVERY instance of the id — the IOP's KillSFX walks the whole
    /// item list [M IRX 0x1f88:11-16 → KillSFX 0x1ea4]; the menu-music pair (0x1d7/0x470) is
    /// looped by design and dies only this way (menu-audio-leaks).
    #[test]
    fn remove_kills_every_instance_of_the_id() {
        let (b, sbf) = one_sound_bank();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 7, None, 0, None), 0);
        assert_eq!(d.start(&mut out, 7, None, 0, None), 0, "a second instance keys on too");
        assert_eq!(d.ids(), vec![7, 7]);
        // Sister: a remove of another id touches nothing [M the (handle, id) match].
        d.remove(0, Some(9));
        d.update(&mut Vec::new(), &[]);
        assert_eq!(d.ids(), vec![7, 7], "the other id's remove is a no-op");
        d.remove(0, Some(7));
        d.update(&mut Vec::new(), &[]);
        assert!(d.ids().is_empty(), "SFXRemove(0, id) removes every matching item [M 0x1f88]");
    }

    /// sim-audio-determinism: the voices end on the frame clock with or without an output device.
    /// A device's own end flags arrive on the audio thread's wall clock; the game's arrive once per
    /// frame from the SPU running in lockstep. Two Sounds fed the same batches — one with no device,
    /// one with a real-time null mixer whose batches are spaced irregularly — must report the same
    /// live items on every batch (the guards' voice-busy gates read exactly this).
    #[test]
    fn voices_end_on_the_frame_clock_with_or_without_a_device() {
        let mk = |output: Option<crate::Output>| {
            let (b, sbf) = one_sound_bank();
            let mut driver = Driver::new();
            driver.load_bank(4, b, sbf);
            Sound { driver, output, captured: None, music_files: None, music: None, music_pending: Vec::new() }
        };
        let mut headless = mk(None);
        let mut device = mk(Some(crate::Output::open_null(48_000, 64)));
        let mut seen_live = false;
        for frame in 0..90u32 {
            let start = frame == 0 || frame == 40;
            headless.batch(|d, out| if start { d.start(out, 7, None, 0, None); });
            device.batch(|d, out| if start { d.start(out, 7, None, 0, None); });
            // The device's thread runs on: some frames take 0 ms, some 25 ms of wall time.
            std::thread::sleep(std::time::Duration::from_millis(if frame % 3 == 0 { 25 } else { 0 }));
            assert_eq!(headless.driver.ids(), device.driver.ids(), "frame {frame}: the live items match");
            seen_live |= !headless.driver.ids().is_empty();
        }
        assert!(seen_live, "the effect played");
        assert!(headless.driver.ids().is_empty(), "and ended on the clock");
    }

    /// A killed voice's release ends in the mixer a few ms later, and the driver hears of it at the
    /// next update. A start that re-used the voice in that batch must not take the old end for its
    /// own: `PS2_CheckKeyOn2` counts a voice keyed on this batch as playing [M §6]. Sister: its
    /// real end, one update later, still lands.
    #[test]
    fn a_reused_voice_ignores_the_old_sounds_end() {
        let (b, sbf) = one_sound_bank();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None);
        let Some(Cmd::Play { voice, .. }) = out.first().cloned() else { panic!("{out:?}") };
        d.remove(1, None);
        d.update(&mut Vec::new(), &[]);
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 2, None);
        assert!(matches!(out.first(), Some(Cmd::Play { voice: v, .. }) if *v == voice), "the lowest free voice is re-used: {out:?}");
        d.update(&mut Vec::new(), &[voice]);
        assert!(d.is_playing(2), "the new sound lives past the old one's end");
        d.update(&mut Vec::new(), &[voice]);
        assert!(!d.is_playing(2), "its own end reaps it");
    }

    /// A bank with the sample effect 7 (one_sound_bank's) and a streamed effect 8: 2-D, one sub-track
    /// with FileRef -1 (STREAMS.LUT entry 0), so the cut-scene precache accepts it [M §3.2 step 3].
    /// The stream holds 256 zero ADPCM frames (7 168 samples) behind an end marker (kind 9).
    fn sample_and_stream() -> (Bank, Vec<u8>, Vec<[u32; 4]>, Vec<u8>) {
        let mut shf = 1u32.to_le_bytes().to_vec();
        for w in [0u32, 0, 32, 0x1000, 0, 1, 4, 0, 0] { shf.extend(w.to_le_bytes()); }
        let mut sbf = vec![0u8; 32];
        sbf[2..16].fill(0x77);
        sbf[17] = 1;
        let blk_len = 0x44 + 28 * 2;
        let mut sfx = 2u32.to_le_bytes().to_vec();
        for (id, off) in [(7u32, 20u32), (8, 20 + blk_len as u32)] { sfx.extend(id.to_le_bytes()); sfx.extend(off.to_le_bytes()); }
        let mut a = vec![0u8; blk_len];
        for (o, v) in [(4usize, 2i32), (8, 2), (0xc, 30), (0x14, 50), (0x28, 100), (0x40, 1), (0x44 + 12, 100)] { a[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
        let mut b = vec![0u8; blk_len];
        for (o, v) in [(4usize, 0i32), (8, 2), (0xc, 30), (0x14, 50), (0x28, 100), (0x40, 1), (0x44, -1), (0x44 + 12, 100)] { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
        sfx.extend(a);
        sfx.extend(b);
        // STREAMS.BIN: a 0x30-byte header (1 marker at 0x10: end 0x1000, kind 9), the data at 0x100.
        let mut bin = vec![0u8; 0x100 + 0x1000];
        bin[4..8].copy_from_slice(&1u32.to_le_bytes());
        bin[0xc..0x10].copy_from_slice(&0x10u32.to_le_bytes());
        bin[0x14..0x18].copy_from_slice(&0x1000u32.to_le_bytes());
        bin[0x18..0x1c].copy_from_slice(&9i32.to_le_bytes());
        (Bank::parse(&shf, &sfx).unwrap(), sbf, vec![[0, 0x30, 0x100, 0x1000]], bin)
    }

    /// The cut-scene line's precache (`SFXPreCache`: `KeyOnFrameDelay = frames + 5`) sets the line
    /// up on a voice the batch before had keyed off. The old occupant's release end reaches the
    /// driver during the hold (the output reports it whenever its callback runs; logged on
    /// 07000002's opening line: voice 1 keyed off at f1, the line set up on it at f2, the end read at
    /// f5). The takeover's key-on clears it (`SampleKeyOn`; a stream's end test starts over with the
    /// stream [M sound.md §3.2 step 3, §6 HasSampleEnded@6ac]). Before, the update after the
    /// takeover read the line as ended, freed its voice without a key-off and the next start on the
    /// voice cut the line off. Sister: the line's own end still reaps it.
    #[test]
    fn a_precached_line_survives_an_end_flag_raised_during_its_hold() {
        let (b, sbf, lut, bin) = sample_and_stream();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        d.load_streams(lut, Arc::new(bin));
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        // A 3-D sound on voices 0 (front) and 1 (rear); the EE removes it: the kill pass keys off.
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None), 0);
        d.update(&mut Vec::new(), &[]);
        d.remove(1, None);
        let mut out = Vec::new();
        d.update(&mut out, &[]);
        assert!(out.iter().any(|c| matches!(c, Cmd::Stop { voice: 0 })), "the kill pass keyed voice 0 off: {out:?}");
        // The next batch precaches the line: it is set up on the freed voice 0, not keyed on.
        let mut out = Vec::new();
        d.pre_cache(&mut out, 8, 20);
        assert!(out.is_empty(), "a precache keys nothing on: {out:?}");
        assert!(d.ids().contains(&8), "the precache item is live");
        d.update(&mut Vec::new(), &[]);
        // Two batches later the output reports the key-off release's end on voice 0.
        d.update(&mut Vec::new(), &[]);
        d.update(&mut Vec::new(), &[0]);
        for _ in 0..10 { d.update(&mut Vec::new(), &[]); }
        assert!(d.ids().contains(&8), "the held line waits for its takeover");
        // The authored frame: the real start takes the precached item over and keys the line on.
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 8, None, 3, None), 0);
        assert!(matches!(out.first(), Some(Cmd::Play { voice: 0, .. })), "the takeover keys voice 0 on: {out:?}");
        for k in 0..5 {
            d.update(&mut Vec::new(), &[]);
            assert!(d.ids().contains(&8), "update {k} after the key-on: the line still plays");
        }
        // Sister: the line's own end (the output's flag after its key-on) ends it.
        d.update(&mut Vec::new(), &[0]);
        assert!(!d.ids().contains(&8), "its own end reaps it");
    }

    /// The game frees a voice only when the SPU reports it done (`HasSampleEnded` SFX.IRX 0x6ac:
    /// a sample's ENVX silence bit from `PS2_SendKeyONKeyOff` 0xd544 via `PS2_CheckKeyOn2` 0xda1c,
    /// a stream's state 10 from `SFXUpdateStreams` 0xa1a0 on the hardware play position
    /// `psiStreamGetPlayPos` 0x143f4) [M]. The port's driver ends voices on the 60 Hz frame clock.
    /// Here the device falls behind the logic: a long frame whose catch-up ticks run with no mix in
    /// between, so the clock ends the streamed line while the mixer has played only its first
    /// frames, and the next start re-uses the line's voice. Before, that key-on replaced the line
    /// mid-sample (the line cut off, its voice stolen); now the line plays to its last sample beside
    /// the new sound on the re-used voice. Sister: with no lag the line ends on its own.
    #[test]
    fn a_line_the_mixer_has_not_finished_survives_its_voice_being_re_used() {
        let (b, sbf, lut, bin) = sample_and_stream();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        d.load_streams(lut, Arc::new(bin));
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let mut s = crate::Shared::default();
        let mut m = crate::Mixer::new(48_000, 2);
        let batch = |d: &mut Driver, s: &mut crate::Shared, out: Vec<Cmd>| {
            let mut out = out;
            let ended = d.clock.advance();
            d.update(&mut out, &ended);
            d.clock.apply(&out);
            s.queue(out.clone());
            out
        };
        // The line (id 8, streamed, 2-D) keys on.
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 8, None, 3, None), 0);
        let out = batch(&mut d, &mut s, out);
        let Some(Cmd::Play { voice: line_voice, pcm: line, pitch, .. }) = out.iter().find(|c| matches!(c, Cmd::Play { .. })).cloned() else { panic!("the line keys on: {out:?}") };
        let step = pitch as f64 * m.step_scale;
        let mut buf = vec![0.0f32; crate::CLOCK_FRAME * 2];
        m.mix(&mut s, &mut buf);
        // The long frame: the logic runs its catch-up ticks with no mix in between, until the frame
        // clock ends the line and the driver frees its voice.
        let mut ticks = 0;
        while d.ids().contains(&8) && ticks < 600 { batch(&mut d, &mut s, Vec::new()); ticks += 1; }
        assert!(!d.ids().contains(&8), "the frame clock ended the line");
        let pos_at_free = m.voices.iter().find(|v| Arc::ptr_eq(&v.pcm, &line)).map(|v| v.pos).expect("the mixer still holds the line");
        assert!((pos_at_free as usize) < line.data.len() / 2, "the mixer is behind: {pos_at_free} of {}", line.data.len());
        // The next start re-uses the line's voice.
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None), 0);
        let out = batch(&mut d, &mut s, out);
        assert!(out.iter().any(|c| matches!(c, Cmd::Play { voice, .. } if *voice == line_voice)), "the new sound keys on the line's voice: {out:?}");
        // The mixer catches up in small blocks: the line must play to its last sample.
        let mut small = vec![0.0f32; 64 * 2];
        let mut last = pos_at_free;
        for _ in 0..(line.data.len() as f64 / step / 64.0) as usize + 50 {
            m.mix(&mut s, &mut small);
            match m.voices.iter().find(|v| Arc::ptr_eq(&v.pcm, &line)) { Some(v) => last = v.pos, None => break }
        }
        assert!(s.cmds.is_empty(), "the mixer took the new sound's key-on");
        assert!(last + step * 64.0 >= line.data.len() as f64, "the line played to its end: cut at {last:.0} of {}", line.data.len());
        assert!(!m.voices.iter().any(|v| Arc::ptr_eq(&v.pcm, &line)), "and then left the mixer");
        // Sister: no lag. The mixer keeps pace (one 800-sample mix per tick) and the line ends on
        // its own before any re-use, so nothing is detached.
        let mut d = Driver::new();
        let (b, sbf, lut, bin) = sample_and_stream();
        d.load_bank(4, b, sbf);
        d.load_streams(lut, Arc::new(bin));
        let (mut s, mut m) = (crate::Shared::default(), crate::Mixer::new(48_000, 2));
        let mut out = Vec::new();
        d.start(&mut out, 8, None, 3, None);
        batch(&mut d, &mut s, out);
        let mut t = 0;
        while d.ids().contains(&8) && t < 600 { m.mix(&mut s, &mut buf); batch(&mut d, &mut s, Vec::new()); t += 1; }
        m.mix(&mut s, &mut buf);
        assert!(m.voices.is_empty(), "in step, the line's voice is gone when the driver frees it");
    }

    /// The lag set-up the detached-tail tests share: the driver, the shared queue and the mixer
    /// with the streamed line (id 8) keyed on, mixed once, then the catch-up ticks with no mix until
    /// the frame clock frees it (`nis`: the line starts while an NIS plays). Returns the line's
    /// voice and PCM.
    fn lagged_line(nis: bool) -> (Driver, crate::Shared, crate::Mixer, u32, Arc<Pcm>) {
        let (b, sbf, lut, bin) = sample_and_stream();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        d.load_streams(lut, Arc::new(bin));
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        d.set_nis_playing(nis);
        let (mut s, mut m) = (crate::Shared::default(), crate::Mixer::new(48_000, 2));
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 8, None, 3, None), 0);
        let out = lag_batch(&mut d, &mut s, out);
        let Some(Cmd::Play { voice, pcm, .. }) = out.iter().find(|c| matches!(c, Cmd::Play { .. })).cloned() else { panic!("{out:?}") };
        m.mix(&mut s, &mut vec![0.0f32; crate::CLOCK_FRAME * 2]);
        let mut t = 0;
        while d.ids().contains(&8) && t < 600 { lag_batch(&mut d, &mut s, Vec::new()); t += 1; }
        assert!(!d.ids().contains(&8), "the frame clock ended the line");
        (d, s, m, voice, pcm)
    }

    /// One driver batch onto the shared queue (no mix): the frame clock's ends, the update, the clock.
    fn lag_batch(d: &mut Driver, s: &mut crate::Shared, mut out: Vec<Cmd>) -> Vec<Cmd> {
        let ended = d.clock.advance();
        d.update(&mut out, &ended);
        d.clock.apply(&out);
        s.queue(out.clone());
        out
    }

    fn line_pos(m: &crate::Mixer, line: &Arc<Pcm>) -> Option<f64> { m.voices.iter().find(|v| Arc::ptr_eq(&v.pcm, line)).map(|v| v.pos) }

    /// A detached line obeys the skip: the NIS's quit fade-kills the sounds started while it
    /// played (`SFXUpdate` §6 step 3: `NisQuitten && StartedWhenNisPlaying → FadeAndKill`) [M], so
    /// the line's tail is keyed off with them and leaves the mixer within its release. Sister: a
    /// tail of a sound started outside the NIS is not touched by the skip, but a remove-all (the
    /// level's reset, `Sound_Kill`) stops it.
    #[test]
    fn a_detached_line_stops_on_a_cutscene_skip() {
        let (mut d, mut s, mut m, voice, line) = lagged_line(true);
        let mut out = Vec::new();
        d.set_nis_playing(false);
        assert_eq!(d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None), 0);
        let out = lag_batch(&mut d, &mut s, out);
        assert!(out.iter().any(|c| matches!(c, Cmd::Play { voice: v, tail, .. } if *v == voice && tail.after_end)), "re-used after its clock end: {out:?}");
        let mut buf = vec![0.0f32; 64 * 2];
        m.mix(&mut s, &mut buf);
        let at = line_pos(&m, &line).expect("the line plays on, detached");
        // The skip.
        d.set_nis_quitten(true);
        lag_batch(&mut d, &mut s, Vec::new());
        for _ in 0..8 { m.mix(&mut s, &mut buf); }
        assert!(line_pos(&m, &line).is_none(), "the skip stopped the detached line (it was at {at:.0} of {})", line.data.len());

        // Sister: a non-NIS line's tail survives the skip, and the remove-all stops it.
        let (mut d, mut s, mut m, _, line) = lagged_line(false);
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None);
        lag_batch(&mut d, &mut s, out);
        m.mix(&mut s, &mut buf);
        d.set_nis_quitten(true);
        lag_batch(&mut d, &mut s, Vec::new());
        for _ in 0..8 { m.mix(&mut s, &mut buf); }
        assert!(line_pos(&m, &line).is_some(), "the skip leaves a non-NIS tail");
        d.set_nis_quitten(false);
        d.remove(0, None);
        lag_batch(&mut d, &mut s, Vec::new());
        for _ in 0..8 { m.mix(&mut s, &mut buf); }
        assert!(line_pos(&m, &line).is_none(), "the remove-all stopped it");
    }

    /// A detached line obeys the global pause (`SFXPause`: pitch 0 on every sound [M sound.md §8]):
    /// it holds its place while paused and goes on after; and the global level reaches it (a
    /// mute silences it). Sister: a steal or a stop is never detached — the kill pass keys the
    /// victim off (`KillSFX` 0x1ea4) and the re-use's key-on carries no clock end, so the old
    /// sample is cut like the SPU's key-on cuts it.
    #[test]
    fn a_detached_line_pauses_and_a_stopped_voice_is_never_detached() {
        let (mut d, mut s, mut m, voice, line) = lagged_line(false);
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None);
        lag_batch(&mut d, &mut s, out);
        let mut buf = vec![0.0f32; 64 * 2];
        m.mix(&mut s, &mut buf);
        let mut out = Vec::new();
        d.set_paused(true, &mut out);
        s.queue(out);
        m.mix(&mut s, &mut buf);
        let held = line_pos(&m, &line).expect("detached");
        for _ in 0..20 { m.mix(&mut s, &mut buf); }
        assert_eq!(line_pos(&m, &line), Some(held), "paused, the tail holds its place");
        let mut out = Vec::new();
        d.set_paused(false, &mut out);
        s.queue(out);
        m.mix(&mut s, &mut buf);
        assert!(line_pos(&m, &line).unwrap() > held, "unpaused, it goes on");
        // The global level: a mute (mute_sfx 0) takes the tail to silence.
        d.mute_sfx = 0;
        lag_batch(&mut d, &mut s, Vec::new());
        let mut loud = vec![0.0f32; 64 * 2];
        m.mix(&mut s, &mut loud);
        assert!(loud.iter().all(|x| *x == 0.0), "muted, the tail is silent");

        // Sister: an explicit stop during the lag keys the line off; the re-use is not a clock end.
        let (b, sbf, lut, bin) = sample_and_stream();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        d.load_streams(lut, Arc::new(bin));
        d.set_listener([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let (mut s, mut m) = (crate::Shared::default(), crate::Mixer::new(48_000, 2));
        let mut out = Vec::new();
        d.start(&mut out, 8, None, 3, None);
        let out = lag_batch(&mut d, &mut s, out);
        let Some(Cmd::Play { voice: lv, pcm: line, .. }) = out.iter().find(|c| matches!(c, Cmd::Play { .. })).cloned() else { panic!() };
        m.mix(&mut s, &mut vec![0.0f32; crate::CLOCK_FRAME * 2]);
        d.remove(3, None);
        let out = lag_batch(&mut d, &mut s, Vec::new());
        assert!(out.iter().any(|c| matches!(c, Cmd::Stop { voice } if *voice == lv)), "the stop keys the line off");
        let mut out = Vec::new();
        d.start(&mut out, 7, Some([5.0, 0.0, 0.0]), 1, None);
        let out = lag_batch(&mut d, &mut s, out);
        assert!(out.iter().any(|c| matches!(c, Cmd::Play { voice, tail, .. } if *voice == lv && !tail.after_end)), "re-used after a key-off: {out:?}");
        for _ in 0..8 { m.mix(&mut s, &mut buf); }
        assert!(line_pos(&m, &line).is_none(), "the stopped line is cut, not detached");
        let _ = voice;
        // The mixer alone: a key-on without the clock-end flag replaces an unfinished one-shot.
        let mut s = crate::Shared::default();
        let mut m = crate::Mixer::new(48_000, 2);
        let pcm = Arc::new(Pcm { data: vec![100; 48_000], loop_start: None });
        s.queue([Cmd::Play { voice: 2, pcm: pcm.clone(), pitch: 0x1000, left: 1.0, right: 1.0, delay: 0.0, reverb: false, tail: PlayTail::default() }]);
        m.mix(&mut s, &mut buf);
        s.queue([Cmd::Play { voice: 2, pcm: Arc::new(Pcm { data: vec![1; 100], loop_start: None }), pitch: 0x1000, left: 1.0, right: 1.0, delay: 0.0, reverb: false, tail: PlayTail::default() }]);
        m.mix(&mut s, &mut buf);
        assert!(line_pos(&m, &pcm).is_none(), "no clock end: the key-on cuts the old sample");
    }

    /// A start whose id no loaded bank holds returns 1 and starts nothing — the game's lookup
    /// miss [M the IOP lookup, docs/systems/sound.md §2]. Per front-end visit only ONE half of
    /// the open pair resolves (SB_0 holds 0x1d7, SB_1 holds 0x470 [D]); the other half must not
    /// leave an item behind.
    #[test]
    fn a_bank_miss_starts_nothing() {
        let (b, sbf) = one_sound_bank();
        let mut d = Driver::new();
        d.load_bank(4, b, sbf);
        let mut out = Vec::new();
        assert_eq!(d.start(&mut out, 0x1d7, None, 0, None), 1, "the id is not in the bank");
        assert!(out.is_empty(), "no voice command either");
        assert!(d.ids().is_empty(), "no item, no leak");
    }
}
