//! Sound output: the SPU's voices mixed in software and played through cpal. Spec: docs/systems/sound.md.
//!
//! The PS2 SPU2 plays each voice at its pitch (0x1000 = one sample per 48 kHz output tick) with a left and right
//! volume (0..0x3FFF); the driver (`SFX.IRX`, ported in `sfx`) decides which samples play at which pitch and volume.
//! This module is the hardware stand-in: 48 kHz voices resampled to the device rate through the SPU's 4-point
//! Gaussian interpolation (G-032d: the nocash PSX-SPX coefficient table), summed and clamped.

pub mod music;
pub mod reverb;
pub mod sfx;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

/// A decoded sample: 16-bit mono PCM and, for looping samples, the loop start (in samples).
#[derive(Debug)]
pub struct Pcm { pub data: Vec<i16>, pub loop_start: Option<usize> }

/// The key-on's re-use reason and the sound's global obligations, for a detached tail.
///
/// The game frees a voice only on the SPU's own end, so on the PS2 a voice still sounding is never
/// re-keyed by a free; a steal keys the victim off first (`SFXSetup` 0x4220 sets the victim's
/// delete flag item+0x28c, `SFXUpdate` 0x4ee4's kill loop runs `KillSFX` 0x1ea4 = `SampleKeyOff`
/// 0x978 + `ES_UnLockVoiceHandle` 0x4e4 per channel) [M SFX.IRX]. The port's driver frees on its
/// frame clock; `after_end` marks a key-on to a voice the driver freed that way (no key-off), the
/// only case the mixer may let the old occupant play out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayTail {
    /// The voice was freed by the driver's end test on the frame clock, not by a key-off.
    pub after_end: bool,
    /// The sound started while an NIS played (`StartedWhenNisPlaying`).
    pub nis: bool,
    /// The sound's effect pauses while an NIS plays (`PauseInNis`).
    pub pause_in_nis: bool,
}

/// A command to the voices.
#[derive(Clone, Debug)]
pub enum Cmd {
    /// Key on: `voice` (the caller's handle) starts `pcm` at SPU `pitch` (0x1000 = 48 kHz) with volumes 0..1, after
    /// `delay` seconds (the driver keys rear voices on 500 µs after the front ones, `PS2_SendKeyONKeyOff`).
    /// `reverb`: the voice's reverb-send bit (SFXParameters+0x00 `ReverbSend` != 0) routes it through the SPU reverb [M].
    /// `tail`: why the voice was free and what the sound obeys once detached (see [`PlayTail`]).
    Play { voice: u32, pcm: Arc<Pcm>, pitch: u32, left: f32, right: f32, delay: f32, reverb: bool, tail: PlayTail },
    /// New pitch and volumes for a playing voice.
    Set { voice: u32, pitch: u32, left: f32, right: f32 },
    /// Key off (the voice stops at once — *deviation*: no ADSR release).
    Stop { voice: u32 },
    /// Every voice off.
    StopAll,
    /// The driver's global state for detached tails (sent every update and on the pause edge):
    /// `gain` the global sfx level (master, mute, fade, under water) as a final-volume factor,
    /// `hold` the global pause, `nis_hold` an NIS playing (holds `PauseInNis` tails).
    Tails { gain: f32, hold: bool, nis_hold: bool },
    /// Key off detached tails: all of them (`nis_only` false: a remove-all, the level's reset) or
    /// those of sounds started while an NIS played (the skip's / NIS end's fade-kill).
    StopTails { nis_only: bool },
    /// Music (the stream's two SPU voices): append stereo PCM at 32 kHz to the queue.
    MusicAppend(Vec<[i16; 2]>),
    /// Drop queued music from absolute music sample `at` on (an instant jump's new data replaces it).
    MusicTruncate(u64),
    /// Music gain per channel (0..1).
    MusicGain(f32),
    /// Key off the music and empty its queue; the sample counter restarts at 0.
    MusicStop,
    /// `psiSetReverb` / `PS2_SetupReverb`: the SPU reverb depth (EVOL, 0..1) applied to voices with
    /// `ReverbSend`. The SPU's effect preset is mode 4 STUDIO_3 — the exact 32-register set lives in
    /// [`crate::reverb`] (ps2sdk libsd `effect.c`'s Sony preset tables, cross-checked against PCSX2's
    /// SPU2 `V_Reverb`/`DoReverb`), and the wet output runs the SPU2 reverb equations at that preset.
    Reverb { depth: f32 },
}

/// The music stream's output rate (MFX streams are 32 kHz).
pub const MUSIC_RATE: f64 = 32_000.0;

/// The SPU's fixed ADSR for every SFX voice (`psiRequestVoiceHandle2`@e420 sets ADSR1=0x000F,
/// ADSR2=0x1FC0: instant attack, no decay → max sustain, fastest linear release) [M sound.md §3.4].
/// Attack reaches peak in one step; sustain holds at peak while keyed on; on key-off the envelope releases
/// linearly to silence over `RELEASE_SAMPLES` (≈4 ms, the SPU's fastest release — the exact rate-table step count
/// is pending a disc cross-check, GAPS G-032d) [S].
const RELEASE_SAMPLES: f64 = 192.0;

struct Voice {
    id: u32,
    pcm: Arc<Pcm>,
    pos: f64,
    pitch: u32,
    left: f32,
    right: f32,
    wait: usize,
    /// The envelope (0..1): 1.0 while keyed on (instant attack, max sustain); ramps to 0 in release.
    env: f32,
    /// In the linear release phase (key-off received, envelope decaying) [M ADSR2 RR].
    releasing: bool,
    /// Samples consumed during the release (drives the linear ramp) [M].
    rel_pos: f64,
    /// Reverb-send bit (SFXParameters+0x00 `ReverbSend` != 0): routes the voice through the SPU reverb [M].
    reverb: bool,
    /// A one-shot whose voice the driver re-used before the mixer finished it (see `Cmd::Play` in
    /// `Mixer::mix`): it plays out its own samples; per-voice commands for its id go to the new
    /// occupant, the global ones (`Tails`, `StopTails`, `StopAll`) still reach it.
    detached: bool,
    /// The key-on's flags: for a detached tail, what its sound obeys.
    tail: PlayTail,
    /// The global tail gain when this voice was keyed on (its volumes already carry it).
    gain0: f32,
}

/// The SPU reverb: the SPU2 effect area running the game's mode-4 (STUDIO_3) preset through the
/// reverb equations ([`reverb::ReverbCore`]; PCSX2 `V_Core::DoReverb`). The per-voice wet sends
/// (VMIXEL/VMIXER) enter at full scale; the EVOL depth scales the wet return into the mix [M
/// sound.md §5.5; reverb.rs module comment]. The core runs at the SPU's own 48 kHz (PCSX2's
/// `spu2Mix` calls `DoReverb` once per SPU sample, `spu2sys.cpp` TimeUpdate): one core tick is one
/// 48 kHz sample, so its delay offsets are in 48 kHz samples. The output device may run at another
/// rate (44.1 or 96 kHz), so the core is ticked by a 48 kHz phase accumulator and its wet output is
/// linearly interpolated between ticks — ticking it once per DEVICE frame ran every delay at the
/// wrong length (half at 96 kHz), a fast comb/flutter on reverb-routed voices.
struct Reverb {
    /// The reverb delay RAM and equations, at the game's registers.
    core: reverb::ReverbCore,
    /// The current `EVOL` send depth (0..1), scaling the wet return [M].
    depth: f32,
    /// SPU ticks per device frame (`SPU_RATE / device rate`).
    step: f64,
    /// The fraction of an SPU tick elapsed since the last core tick.
    phase: f64,
    /// The core's last two wet outputs (the interpolation ends).
    prev: [f32; 2],
    cur: [f32; 2],
}

impl Reverb {
    fn new(rate: u32) -> Reverb {
        Reverb {
            core: reverb::ReverbCore::new(reverb::ReverbRegs::from_mode(reverb::GAME_EFFECT_MODE), reverb::game_area(0)),
            depth: 0.0,
            step: SPU_RATE / rate.max(1) as f64,
            phase: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
        }
    }
    /// Process one stereo frame: `send` is the dry signal of a reverb-routed voice; returns the wet
    /// output on both channels (PCSX2 `DoReverb` → `ReverbUpsample`: both sides every tick).
    fn process(&mut self, send: [f32; 2]) -> [f32; 2] {
        let to_i16 = |x: f32| (x * 32_767.0).clamp(-32_768.0, 32_767.0) as i16;
        // Run the core for every 48 kHz tick this device frame spans (the send is held across them).
        self.phase += self.step;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            let wet = self.core.tick([to_i16(send[0]), to_i16(send[1])]);
            self.prev = self.cur;
            self.cur = [wet[0] as f32 / 32_768.0, wet[1] as f32 / 32_768.0];
        }
        // Between core ticks: the straight line from the previous tick's wet to the latest one.
        let t = (1.0 - self.phase / self.step.max(1.0)).clamp(0.0, 1.0) as f32;
        let w = |k: usize| (self.prev[k] + (self.cur[k] - self.prev[k]) * t) * self.depth;
        [w(0), w(1)]
    }
}

#[derive(Default)]
struct Shared {
    cmds: Vec<Cmd>,
    ended: Vec<u32>,
    playing: Vec<u32>,
    music_played: u64,
    /// The stream hold (`SFXPauseAllStreams` op 0x16 — `MenuManager_Create`/`Delete` with
    /// `pause_sound`): the music playhead freezes while set [M music.md §3.7 `GamePausedMe`].
    paused: bool,
}

impl Shared {
    /// The batch's commands, queued for the next mix. A key-on drops the voice's pending end flags:
    /// the SPU's KON clears the voice's ENDX bit [M sound.md §7 `PS2_SendKeyONKeyOff`], so an end
    /// the last occupant's key-off release raised after the driver re-used the voice is not read as
    /// the new sound's end. The mixer drains the key-on before it mixes again, so no later end of
    /// the old occupant can follow.
    fn queue(&mut self, cmds: impl IntoIterator<Item = Cmd>) {
        for c in cmds {
            if let Cmd::Play { voice, .. } = &c {
                let v = *voice;
                if sound_log() && self.ended.contains(&v) { eprintln!("[mix] key-on voice {v} drops a pending end flag"); }
                self.ended.retain(|&e| e != v);
            }
            self.cmds.push(c);
        }
    }
}

/// The mix state the cpal callback owns — the SPU voices, the music queue and the reverb — extracted
/// verbatim from `Output::open`'s closure (fix-pause-audio) so the pause hold is testable headless.
struct Mixer { voices: Vec<Voice>, music: MusicVoice, reverb: Reverb, rate: u32, channels: usize, music_step: f64, step_scale: f64,
    /// Device frames mixed so far (the sound log's output clock, `NF_SOUND_LOG`).
    frames: u64,
    /// The driver's last `Cmd::Tails`: the global gain, the pause and the NIS hold.
    tail_gain: f32, tail_hold: bool, tail_nis_hold: bool }

impl Mixer {
    fn new(rate: u32, channels: usize) -> Mixer {
        Mixer { voices: Vec::new(), music: MusicVoice::default(), reverb: Reverb::new(rate), rate, channels,
            music_step: MUSIC_RATE / rate as f64, step_scale: SPU_RATE / rate as f64 / 4096.0, frames: 0,
            tail_gain: 1.0, tail_hold: false, tail_nis_hold: false }
    }

    fn mix(&mut self, s: &mut Shared, out: &mut [f32]) {
        for c in s.cmds.drain(..) {
            match c {
                Cmd::Play { voice, pcm, pitch, left, right, delay, reverb, tail } => {
                    if sound_log() {
                        if let Some(v) = self.voices.iter().find(|v| v.id == voice && !v.detached) {
                            eprintln!("[mix] t{} voice {voice} replaced at {:.0}/{} releasing {}", self.frames, v.pos, v.pcm.data.len(), v.releasing);
                        }
                        eprintln!("[mix] t{} key-on voice {voice} len {} pitch {pitch:#x}", self.frames, pcm.data.len());
                    }
                    // The game frees a voice only when the SPU says it is done: `HasSampleEnded`
                    // (SFX.IRX 0x6ac) reads `psiIsSamplePlaying` → `PS2_CheckKeyOn2` 0xda1c, whose
                    // silence bits `PS2_SendKeyONKeyOff` 0xd544 fills each update from the voice's
                    // hardware ENVX (`sceSdGetParam(voice<<1 | 0x500)` == 0); a streamed voice ends on
                    // `ES_HasStreamEnded` 0x7b24 (state 10), which `SFXUpdateStreams` 0xa1a0 sets when
                    // the hardware play position (`psiStreamGetPlayPos` 0x143f4, SD_VA_NAX) passes the
                    // end marker. The port's driver ends voices on the 60 Hz frame clock instead (the
                    // sim reads the same frame on every machine), which matches the SPU while the
                    // device keeps pace with the logic. When the device runs behind (a long frame and
                    // its catch-up ticks), the driver frees and re-keys a voice the mixer is still
                    // playing; on the SPU that one-shot would still hold its voice. So the old
                    // occupant, an un-released one-shot with samples left, is detached and plays out
                    // to its last sample instead of being cut off by the new key-on.
                    // Only a re-key after the driver's own end test (`tail.after_end`): a steal or a
                    // stop keyed the old occupant off first, and the SPU's key-on cuts that one.
                    for v in self.voices.iter_mut().filter(|v| v.id == voice && !v.detached) {
                        let unfinished = tail.after_end && !v.releasing && v.pcm.loop_start.is_none() && (v.pos as usize) < v.pcm.data.len();
                        if unfinished {
                            if sound_log() { eprintln!("[mix] t{} voice {voice} detached at {:.0}/{} (re-keyed before its end)", self.frames, v.pos, v.pcm.data.len()); }
                            v.detached = true;
                        }
                    }
                    self.voices.retain(|v| v.id != voice || v.detached);
                    self.voices.push(Voice { id: voice, pcm, pos: 0.0, pitch, left, right, wait: (delay * self.rate as f32).round() as usize,
                        env: 1.0, releasing: false, rel_pos: 0.0, reverb, detached: false, tail, gain0: self.tail_gain });
                }
                Cmd::Set { voice, pitch, left, right } => if let Some(v) = self.voices.iter_mut().find(|v| v.id == voice && !v.detached) { (v.pitch, v.left, v.right) = (pitch, left, right); },
                // Key-off: begin the ADSR release (the voice stays until `env` reaches 0) [M ADSR2 RR].
                Cmd::Stop { voice } => if let Some(v) = self.voices.iter_mut().find(|v| v.id == voice && !v.detached) {
                    if sound_log() && !v.releasing { eprintln!("[mix] t{} key-off voice {voice} at {:.0}/{}", self.frames, v.pos, v.pcm.data.len()); }
                    v.releasing = true;
                },
                Cmd::StopAll => { for v in &mut self.voices { v.releasing = true; } }
                Cmd::Tails { gain, hold, nis_hold } => (self.tail_gain, self.tail_hold, self.tail_nis_hold) = (gain, hold, nis_hold),
                Cmd::StopTails { nis_only } => for v in self.voices.iter_mut().filter(|v| v.detached && (!nis_only || v.tail.nis)) {
                    if sound_log() && !v.releasing { eprintln!("[mix] t{} detached voice {} stopped at {:.0}/{}", self.frames, v.id, v.pos, v.pcm.data.len()); }
                    v.releasing = true;
                },
                Cmd::MusicAppend(pcm) => self.music.queue.extend(pcm),
                Cmd::MusicTruncate(at) => { let keep = at.saturating_sub(self.music.front) as usize; self.music.queue.truncate(keep); }
                Cmd::MusicGain(g) => self.music.gain = g,
                Cmd::MusicStop => self.music = MusicVoice { gain: self.music.gain, ..Default::default() },
                Cmd::Reverb { depth } => self.reverb.depth = depth,
            }
        }
        out.iter_mut().for_each(|x| *x = 0.0);
        let channels = self.channels;
        let frames = out.len() / channels;
        // Per voice slot: did it end this mix (a detached tail shares its id with the new occupant).
        let mut done = vec![false; self.voices.len()];
        // The per-frame dry signal of every reverb-routed voice (fed to the reverb delay line after the mix).
        let mut rev_buf: Vec<[f32; 2]> = vec![[0.0; 2]; frames];
        for (vi, v) in self.voices.iter_mut().enumerate() {
            let n = v.pcm.data.len();
            // A detached tail obeys the driver's global pause and NIS hold (pitch 0: it waits) and
            // follows the global level relative to its key-on's.
            if v.detached && (self.tail_hold || (self.tail_nis_hold && v.tail.pause_in_nis)) { continue; }
            let tg = if v.detached { if v.gain0 > 0.0 { self.tail_gain / v.gain0 } else { 0.0 } } else { 1.0 };
            let step = v.pitch as f64 * self.step_scale;
            let mut fi = 0usize;
            while fi < frames {
                if v.wait > 0 { v.wait -= 1; fi += 1; continue; }
                let i = v.pos as usize;
                if i >= n {
                    if let Some(l) = v.pcm.loop_start { if l < n { v.pos = l as f64 + (v.pos - n as f64); continue; } }
                    if !v.releasing { done[vi] = true; break; }
                }
                if v.releasing && v.env <= 0.0 { done[vi] = true; break; }
                // The SPU's 4-point Gaussian interpolation (G-032d): i = the pitch counter's bit 4–11 [M nocash].
                let smp = resample_gauss(&v.pcm.data, v.pos) as f32 / 32768.0;
                let g = smp * v.env * tg;
                let (li, ri) = (fi * channels, fi * channels + 1);
                match channels { 1 => out[li] += g * (v.left + v.right) * 0.5, _ => { out[li] += g * v.left; out[ri] += g * v.right; } }
                if v.reverb { rev_buf[fi][0] += g * v.left; rev_buf[fi][1] += g * v.right; }
                // Advance the envelope: linear release over RELEASE_SAMPLES [M ADSR2 RR].
                if v.releasing { v.rel_pos += 1.0; v.env = ((1.0 - v.rel_pos / RELEASE_SAMPLES).max(0.0)) as f32; }
                v.pos += step;
                fi += 1;
            }
        }
        if sound_log() {
            for v in self.voices.iter().zip(&done).filter(|x| *x.1).map(|x| x.0) {
                eprintln!("[mix] t{} voice {}{} ended at {:.0}/{} ({})", self.frames, v.id, if v.detached { " (detached)" } else { "" }, v.pos, v.pcm.data.len(), if v.releasing { "released" } else { "sample end" });
            }
        }
        self.frames += frames as u64;
        // The end flags the driver reads are its own voices' (a detached tail's id now names the new occupant).
        let ended: Vec<u32> = self.voices.iter().zip(&done).filter(|x| *x.1 && !x.0.detached).map(|x| x.0.id).collect();
        let mut k = 0;
        self.voices.retain(|_| { k += 1; !done[k - 1] });
        // The SPU reverb: each reverb-routed voice's dry signal feeds the effect area at full send;
        // the wet output returns scaled by EVOL (reverb.rs has the register-exact preset) [M §5.5].
        if self.reverb.depth > 0.0 && channels > 1 {
            for fi in 0..frames {
                let wet = self.reverb.process(rev_buf[fi]);
                let (li, ri) = (fi * channels, fi * channels + 1);
                out[li] += wet[0];
                out[ri] += wet[1];
            }
        }
        // Music: linear resampling 32 kHz → device rate; silence when the queue runs dry. The stream
        // hold (op 0x16) freezes the drain — the playhead waits and the resume continues exactly
        // (`GamePausedMe`; `SFXUpdateStreams` 0xa1a0 won't auto-resume while it is set) [M music.md §3.7].
        if !s.paused {
            for frame in out.chunks_mut(channels) {
                let (Some(a), b) = (self.music.queue.front().copied(), self.music.queue.get(1).copied()) else { break };
                let b = b.unwrap_or(a);
                let f = self.music.frac as f32;
                let smp = [0, 1].map(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * f) / 32768.0 * self.music.gain);
                match channels { 1 => frame[0] += (smp[0] + smp[1]) * 0.5, _ => { frame[0] += smp[0]; frame[1] += smp[1]; } }
                self.music.frac += self.music_step;
                while self.music.frac >= 1.0 && !self.music.queue.is_empty() { self.music.frac -= 1.0; self.music.queue.pop_front(); self.music.front += 1; }
            }
        }
        for x in out.iter_mut() { *x = (*x * OUTPUT_GAIN).clamp(-1.0, 1.0); }
        s.ended.extend(ended);
        s.playing = self.voices.iter().filter(|v| !v.detached).map(|v| v.id).collect();
        s.music_played = self.music.front;
    }
}

/// The music voices: queued stereo samples, the absolute index of the queue's front, the fractional read position.
#[derive(Default)]
struct MusicVoice { queue: std::collections::VecDeque<[i16; 2]>, front: u64, frac: f64, gain: f32 }

/// The SPU stand-in: a cpal output stream and its voices.
pub struct Output {
    /// The device stream; `None` for the null mixer (`NF_NULL_MIXER`), whose thread stops on drop.
    _stream: Option<cpal::Stream>,
    _null: Option<NullMixer>,
    shared: Arc<Mutex<Shared>>,
    pub rate: u32,
}

/// The SPU's output rate: pitch 0x1000 advances one sample per tick at this rate.
pub const SPU_RATE: f64 = 48_000.0;

/// The SPU's end flags with no output device: the mixer's voice timing (`Mixer::mix`) without the mix.
///
/// With a device, a voice ends when the mixer runs it past its last sample (a looping sample wraps
/// instead) or when its key-off release reaches silence, and the next batch reads those end flags
/// (`Output::take_ended`). With no device the flags never came, so no one-shot ever ended: the
/// driver's items, the EE's sound nodes and their handles lived for the whole run. This clock runs
/// each voice through the same steps as the mixer, at the SPU's own 48 kHz, one game frame
/// (`SPU_RATE / 60` samples) per batch: the key-on delay, `pitch / 0x1000` samples a tick, the
/// loop wrap and the `RELEASE_SAMPLES` release.
#[derive(Default)]
pub struct VoiceClock {
    voices: Vec<ClockVoice>,
    /// music-section-parity: the music playhead with NO output device (headless runs), the mixer's
    /// `MusicVoice` bookkeeping stepped 32 000 / 60 samples per game frame — the rate the device
    /// plays it at when the game holds 60 Hz — so a headless run's music sections (the sim's
    /// `iop_section`) advance as the windowed game's do. A device keeps its own playhead.
    music_front: u64, music_end: u64, music_frac: f64,
}

struct ClockVoice { id: u32, len: usize, looped: bool, pos: f64, pitch: u32, wait: usize, releasing: bool, rel: f64 }

/// SPU samples per game frame (the port's fixed 60 Hz logic step, docs/PLAN.md "Timing").
pub const CLOCK_FRAME: usize = 800;

impl VoiceClock {
    /// The batch's voice commands, as the mixer takes them at the start of its next mix.
    pub fn apply(&mut self, cmds: &[Cmd]) {
        for c in cmds {
            match c {
                Cmd::Play { voice, pcm, pitch, delay, .. } => {
                    self.voices.retain(|v| v.id != *voice);
                    let looped = pcm.loop_start.is_some_and(|l| l < pcm.data.len());
                    self.voices.push(ClockVoice { id: *voice, len: pcm.data.len(), looped, pos: 0.0, pitch: *pitch,
                        wait: (delay * SPU_RATE as f32).round() as usize, releasing: false, rel: 0.0 });
                }
                Cmd::Set { voice, pitch, .. } => if let Some(v) = self.voices.iter_mut().find(|v| v.id == *voice) { v.pitch = *pitch; },
                Cmd::Stop { voice } => if let Some(v) = self.voices.iter_mut().find(|v| v.id == *voice) { v.releasing = true; },
                Cmd::StopAll => for v in &mut self.voices { v.releasing = true; },
                Cmd::MusicAppend(pcm) => self.music_end += pcm.len() as u64,
                Cmd::MusicTruncate(at) => self.music_end = self.music_end.min((*at).max(self.music_front)),
                Cmd::MusicStop => { self.music_front = 0; self.music_end = 0; self.music_frac = 0.0; }
                _ => {}
            }
        }
    }

    /// One game frame of playback: the voices that reached their end in it (the mixer's `ended`).
    pub fn advance(&mut self) -> Vec<u32> {
        let mut ended = Vec::new();
        for v in &mut self.voices {
            let mut left = CLOCK_FRAME;
            let w = v.wait.min(left);
            v.wait -= w;
            left -= w;
            if left == 0 { continue; }
            let step = v.pitch as f64 / 4096.0;
            if v.releasing {
                // The mixer ends a releasing voice at the first frame its envelope reads 0: after
                // `RELEASE_SAMPLES` frames of release (a past-the-end voice keeps releasing).
                let need = (RELEASE_SAMPLES - v.rel).max(0.0).ceil() as usize;
                if need < left { ended.push(v.id); } else { v.rel += left as f64; v.pos += step * left as f64; }
                continue;
            }
            if v.looped { v.pos += step * left as f64; continue; }
            // The frame that reads at or past the end ends the voice; pitch 0 (a paused voice) never gets there.
            let rest = v.len as f64 - v.pos;
            if rest <= 0.0 { ended.push(v.id); continue; }
            if step <= 0.0 { continue; }
            let need = (rest / step).ceil() as usize;
            if need < left { ended.push(v.id); } else { v.pos += step * left as f64; }
        }
        self.voices.retain(|v| !ended.contains(&v.id));
        self.music_frac += 32_000.0 / 60.0;
        let whole = self.music_frac.floor();
        self.music_frac -= whole;
        self.music_front = (self.music_front + whole as u64).min(self.music_end);
        ended
    }

    /// Music samples played since the last `MusicStop` on the frame clock (headless runs).
    pub fn music_played(&self) -> u64 { self.music_front }

    /// Voices the clock still runs (tests).
    pub fn live(&self) -> usize { self.voices.len() }
}

/// The SPU's 4-point Gaussian interpolation coefficients (G-032d): 512 16-bit entries from the nocash PSX-SPX
/// documentation, "SPU ADPCM Sample Decoding" → "4-Point Gaussian Interpolation" (problemkaputt.de/psx-spx.htm;
/// the PS2 SPU2 uses the same table and formula — nocash documents the SPU2 pitch counter's bit 4–11 as the
/// 8-bit interpolation index). Cross-check: the 512 entries are identical to duckstation's
/// `gauss` table (src/core/spu.cpp, `GenerateInterpolationCoefficients`) — independent reference;
/// PCSX2's SPU2 gaussian is the same table. The
/// table is slightly bugged on hardware: each four taps
/// (gauss[i], gauss[0xFF−i], gauss[0x100+i], gauss[0x1FF−i]) should sum to 0x8000 but sum to 0x7F7F..0x7F81 —
/// the `gauss_quads_sum_near_0x8000` test pins that property [M nocash psx-spx].
pub const GAUSS: [i16; 512] = [
    (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001),
    (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001), (-0x0001),
    0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0001,
    0x0001, 0x0001, 0x0001, 0x0002, 0x0002, 0x0002, 0x0003, 0x0003,
    0x0003, 0x0004, 0x0004, 0x0005, 0x0005, 0x0006, 0x0007, 0x0007,
    0x0008, 0x0009, 0x0009, 0x000A, 0x000B, 0x000C, 0x000D, 0x000E,
    0x000F, 0x0010, 0x0011, 0x0012, 0x0013, 0x0015, 0x0016, 0x0018,
    0x0019, 0x001B, 0x001C, 0x001E, 0x0020, 0x0021, 0x0023, 0x0025,
    0x0027, 0x0029, 0x002C, 0x002E, 0x0030, 0x0033, 0x0035, 0x0038,
    0x003A, 0x003D, 0x0040, 0x0043, 0x0046, 0x0049, 0x004D, 0x0050,
    0x0054, 0x0057, 0x005B, 0x005F, 0x0063, 0x0067, 0x006B, 0x006F,
    0x0074, 0x0078, 0x007D, 0x0082, 0x0087, 0x008C, 0x0091, 0x0096,
    0x009C, 0x00A1, 0x00A7, 0x00AD, 0x00B3, 0x00BA, 0x00C0, 0x00C7,
    0x00CD, 0x00D4, 0x00DB, 0x00E3, 0x00EA, 0x00F2, 0x00FA, 0x0101,
    0x010A, 0x0112, 0x011B, 0x0123, 0x012C, 0x0135, 0x013F, 0x0148,
    0x0152, 0x015C, 0x0166, 0x0171, 0x017B, 0x0186, 0x0191, 0x019C,
    0x01A8, 0x01B4, 0x01C0, 0x01CC, 0x01D9, 0x01E5, 0x01F2, 0x0200,
    0x020D, 0x021B, 0x0229, 0x0237, 0x0246, 0x0255, 0x0264, 0x0273,
    0x0283, 0x0293, 0x02A3, 0x02B4, 0x02C4, 0x02D6, 0x02E7, 0x02F9,
    0x030B, 0x031D, 0x0330, 0x0343, 0x0356, 0x036A, 0x037E, 0x0392,
    0x03A7, 0x03BC, 0x03D1, 0x03E7, 0x03FC, 0x0413, 0x042A, 0x0441,
    0x0458, 0x0470, 0x0488, 0x04A0, 0x04B9, 0x04D2, 0x04EC, 0x0506,
    0x0520, 0x053B, 0x0556, 0x0572, 0x058E, 0x05AA, 0x05C7, 0x05E4,
    0x0601, 0x061F, 0x063E, 0x065C, 0x067C, 0x069B, 0x06BB, 0x06DC,
    0x06FD, 0x071E, 0x0740, 0x0762, 0x0784, 0x07A7, 0x07CB, 0x07EF,
    0x0813, 0x0838, 0x085D, 0x0883, 0x08A9, 0x08D0, 0x08F7, 0x091E,
    0x0946, 0x096F, 0x0998, 0x09C1, 0x09EB, 0x0A16, 0x0A40, 0x0A6C,
    0x0A98, 0x0AC4, 0x0AF1, 0x0B1E, 0x0B4C, 0x0B7A, 0x0BA9, 0x0BD8,
    0x0C07, 0x0C38, 0x0C68, 0x0C99, 0x0CCB, 0x0CFD, 0x0D30, 0x0D63,
    0x0D97, 0x0DCB, 0x0E00, 0x0E35, 0x0E6B, 0x0EA1, 0x0ED7, 0x0F0F,
    0x0F46, 0x0F7F, 0x0FB7, 0x0FF1, 0x102A, 0x1065, 0x109F, 0x10DB,
    0x1116, 0x1153, 0x118F, 0x11CD, 0x120B, 0x1249, 0x1288, 0x12C7,
    0x1307, 0x1347, 0x1388, 0x13C9, 0x140B, 0x144D, 0x1490, 0x14D4,
    0x1517, 0x155C, 0x15A0, 0x15E6, 0x162C, 0x1672, 0x16B9, 0x1700,
    0x1747, 0x1790, 0x17D8, 0x1821, 0x186B, 0x18B5, 0x1900, 0x194B,
    0x1996, 0x19E2, 0x1A2E, 0x1A7B, 0x1AC8, 0x1B16, 0x1B64, 0x1BB3,
    0x1C02, 0x1C51, 0x1CA1, 0x1CF1, 0x1D42, 0x1D93, 0x1DE5, 0x1E37,
    0x1E89, 0x1EDC, 0x1F2F, 0x1F82, 0x1FD6, 0x202A, 0x207F, 0x20D4,
    0x2129, 0x217F, 0x21D5, 0x222C, 0x2282, 0x22DA, 0x2331, 0x2389,
    0x23E1, 0x2439, 0x2492, 0x24EB, 0x2545, 0x259E, 0x25F8, 0x2653,
    0x26AD, 0x2708, 0x2763, 0x27BE, 0x281A, 0x2876, 0x28D2, 0x292E,
    0x298B, 0x29E7, 0x2A44, 0x2AA1, 0x2AFF, 0x2B5C, 0x2BBA, 0x2C18,
    0x2C76, 0x2CD4, 0x2D33, 0x2D91, 0x2DF0, 0x2E4F, 0x2EAE, 0x2F0D,
    0x2F6C, 0x2FCC, 0x302B, 0x308B, 0x30EA, 0x314A, 0x31AA, 0x3209,
    0x3269, 0x32C9, 0x3329, 0x3389, 0x33E9, 0x3449, 0x34A9, 0x3509,
    0x3569, 0x35C9, 0x3629, 0x3689, 0x36E8, 0x3748, 0x37A8, 0x3807,
    0x3867, 0x38C6, 0x3926, 0x3985, 0x39E4, 0x3A43, 0x3AA2, 0x3B00,
    0x3B5F, 0x3BBD, 0x3C1B, 0x3C79, 0x3CD7, 0x3D35, 0x3D92, 0x3DEF,
    0x3E4C, 0x3EA9, 0x3F05, 0x3F62, 0x3FBD, 0x4019, 0x4074, 0x40D0,
    0x412A, 0x4185, 0x41DF, 0x4239, 0x4292, 0x42EB, 0x4344, 0x439C,
    0x43F4, 0x444C, 0x44A3, 0x44FA, 0x4550, 0x45A6, 0x45FC, 0x4651,
    0x46A6, 0x46FA, 0x474E, 0x47A1, 0x47F4, 0x4846, 0x4898, 0x48E9,
    0x493A, 0x498A, 0x49D9, 0x4A29, 0x4A77, 0x4AC5, 0x4B13, 0x4B5F,
    0x4BAC, 0x4BF7, 0x4C42, 0x4C8D, 0x4CD7, 0x4D20, 0x4D68, 0x4DB0,
    0x4DF7, 0x4E3E, 0x4E84, 0x4EC9, 0x4F0E, 0x4F52, 0x4F95, 0x4FD7,
    0x5019, 0x505A, 0x509A, 0x50DA, 0x5118, 0x5156, 0x5194, 0x51D0,
    0x520C, 0x5247, 0x5281, 0x52BA, 0x52F3, 0x532A, 0x5361, 0x5397,
    0x53CC, 0x5401, 0x5434, 0x5467, 0x5499, 0x54CA, 0x54FA, 0x5529,
    0x5558, 0x5585, 0x55B2, 0x55DE, 0x5609, 0x5632, 0x565B, 0x5684,
    0x56AB, 0x56D1, 0x56F6, 0x571B, 0x573E, 0x5761, 0x5782, 0x57A3,
    0x57C3, 0x57E2, 0x57FF, 0x581C, 0x5838, 0x5853, 0x586D, 0x5886,
    0x589E, 0x58B5, 0x58CB, 0x58E0, 0x58F4, 0x5907, 0x5919, 0x592A,
    0x593A, 0x5949, 0x5958, 0x5965, 0x5971, 0x597C, 0x5986, 0x598F,
    0x5997, 0x599E, 0x59A4, 0x59A9, 0x59AD, 0x59B0, 0x59B2, 0x59B3,
];

/// One SPU interpolation step at the fractional position `pos` (the pitch counter / 4096): the 4 most recent
/// samples through the Gaussian table [M nocash psx-spx "4-Point Gaussian Interpolation"]:
/// `out = (gauss[0xFF−i]·oldest + gauss[0x1FF−i]·older + gauss[0x100+i]·old + gauss[i]·new) SAR 15` with
/// `i` = the pitch counter's bit 4–11 (= floor(frac·256)), each product shifted separately. `new`..`oldest`
/// are x[n]..x[n−3] (n = floor(pos)); taps before the sample start (and past the end, which the voice loop
/// treats as end/loop) read 0 — the SPU's ring buffer starts zeroed, so a voice's first samples ramp in [S].
pub fn resample_gauss(data: &[i16], pos: f64) -> i16 {
    let n = pos as i64;
    let i = (((pos - n as f64) * 256.0) as i64).clamp(0, 255) as usize;
    let tap = |k: i64| if k < 0 { 0i16 } else { data.get(k as usize).copied().unwrap_or(0) };
    let (new, old, older, oldest) = (tap(n), tap(n - 1), tap(n - 2), tap(n - 3));
    let g = |k: usize| GAUSS[k] as i32;
    let out = (g(0xFF - i) * oldest as i32 >> 15)
        + (g(0x1FF - i) * older as i32 >> 15)
        + (g(0x100 + i) * old as i32 >> 15)
        + (g(i) * new as i32 >> 15);
    out.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// The port's overall output level, applied to everything that reaches the speakers (the game mixer here and the
/// movie player's stream, nf-view movie.rs) after the game's own volume math (−75%). A port choice, not the game's: the PS2's levels stay as they are inside the mix.
pub const OUTPUT_GAIN: f32 = 0.25;

/// `NF_SILENT` is set (any value): open no audio device. The test runner (tools/test/suite.py) sets it.
pub fn silent() -> bool { std::env::var_os("NF_SILENT").is_some() }

/// `NF_SOUND_LOG` is set: the driver and the mixer print each key-on, key-off, end flag and item
/// kill with its reason, the sim frame (`f`) and the mixer's output frame (`t`) — a port aid.
pub fn sound_log() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var_os("NF_SOUND_LOG").is_some())
}

/// `NF_LINE_LOG` is set: the driver prints one `[line]` row per keyed item at its kill (the
/// voice-cut sweep's ledger: played vs expected frames and the kill's reason) — a port aid.
pub fn line_log() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var_os("NF_LINE_LOG").is_some())
}

/// The null mixer's thread (`NF_NULL_MIXER` with `NF_SILENT`): stops when the output drops.
struct NullMixer { stop: Arc<std::sync::atomic::AtomicBool>, thread: Option<std::thread::JoinHandle<()>> }

impl Drop for NullMixer {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

impl Output {
    /// Opens the default output device. `None` when there is none (the game runs silent), or when
    /// `NF_SILENT` is set: the test runner sets it so no test ever plays through the speakers
    /// (the weapon-sound tests once fired bursts of shots at full volume through them).
    pub fn open() -> Option<Output> {
        if silent() { return if std::env::var_os("NF_NULL_MIXER").is_some() { Some(Output::open_null(48_000, 480)) } else { None }; }
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let config = device.default_output_config().ok()?;
        let format = config.sample_format();
        let cfg: cpal::StreamConfig = config.into();
        let (rate, channels) = (cfg.sample_rate, cfg.channels as usize);
        let shared = Arc::new(Mutex::new(Shared::default()));
        let sh = shared.clone();
        let mut mixer = Mixer::new(rate, channels);
        let mut mix = move |out: &mut [f32]| {
            let mut s = sh.lock().unwrap();
            mixer.mix(&mut s, out);
        };
        let err = |e: cpal::Error| eprintln!("audio: {e}");
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(cfg, move |d: &mut [f32], _: &cpal::OutputCallbackInfo| mix(d), err, None),
            cpal::SampleFormat::I16 => {
                let mut buf = Vec::new();
                device.build_output_stream(cfg, move |d: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    buf.resize(d.len(), 0.0);
                    mix(&mut buf);
                    for (o, x) in d.iter_mut().zip(&buf) { *o = (x * 32767.0) as i16; }
                }, err, None)
            }
            f => { eprintln!("audio: unsupported device sample format {f}"); return None; }
        }.map_err(|e| eprintln!("audio: {e}")).ok()?;
        stream.play().map_err(|e| eprintln!("audio: {e}")).ok()?;
        Some(Output { _stream: Some(stream), _null: None, shared, rate })
    }

    /// The null mixer: the device path's mixer, voice timing and end flags, run on a thread at
    /// the wall-clock rate of a `rate` Hz stereo device with `block`-frame callbacks, its output
    /// thrown away — no device opens and nothing is heard. `NF_SILENT=1 NF_NULL_MIXER=1` runs the
    /// app's real sound timing silently (the plain silent path ends voices by the batch clock).
    pub fn open_null(rate: u32, block: usize) -> Output {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (sh, stop) = (shared.clone(), Arc::new(std::sync::atomic::AtomicBool::new(false)));
        let st = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut mixer = Mixer::new(rate, 2);
            let mut buf = vec![0.0f32; block * 2];
            let period = std::time::Duration::from_secs_f64(block as f64 / rate as f64);
            let mut next = std::time::Instant::now();
            while !st.load(std::sync::atomic::Ordering::Relaxed) {
                { let mut s = sh.lock().unwrap(); mixer.mix(&mut s, &mut buf); }
                next += period;
                let now = std::time::Instant::now();
                if next > now { std::thread::sleep(next - now); } else { next = now; }
            }
        });
        Output { _stream: None, _null: Some(NullMixer { stop, thread: Some(thread) }), shared, rate }
    }

    /// Queues the batch for the next mix (`Shared::queue`: a key-on clears the voice's pending end).
    pub fn send(&self, cmds: impl IntoIterator<Item = Cmd>) { self.shared.lock().unwrap().queue(cmds); }

    /// Voices that reached their end since the last call (the SPU's end flags).
    pub fn take_ended(&self) -> Vec<u32> { std::mem::take(&mut self.shared.lock().unwrap().ended) }

    /// Music samples played so far (32 kHz, since the last `MusicStop`).
    pub fn music_played(&self) -> u64 { self.shared.lock().unwrap().music_played }

    /// Voices playing at the last mix.
    pub fn playing(&self) -> Vec<u32> { self.shared.lock().unwrap().playing.clone() }

    /// The stream hold (`SFXPauseAllStreams` op 0x16 / unpause op 0x17): while set, the music
    /// playhead freezes — the queue's front stops draining, so the resume continues the stream
    /// exactly where it held [M music.md §3.7 `GamePausedMe`]. Voices are NOT held here — a voice
    /// keyed on while the pause is up (the menu's own sounds) still sounds [M §3.2].
    pub fn set_paused(&self, on: bool) { self.shared.lock().unwrap().paused = on; }

    /// The hold state (live checks).
    pub fn paused(&self) -> bool { self.shared.lock().unwrap().paused }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nocash table's own cross-check: each four taps (gauss[i], gauss[0xFF−i], gauss[0x100+i],
    /// gauss[0x1FF−i]) should sum to 0x8000 but hardware sums to 0x7F7F..0x7F81 [M nocash psx-spx].
    /// A corrupted or mirrored table violates it.
    #[test]
    fn gauss_quads_sum_near_0x8000() {
        for i in 0..256 {
            let s = GAUSS[i] as i32 + GAUSS[0xFF - i] as i32 + GAUSS[0x100 + i] as i32 + GAUSS[0x1FF - i] as i32;
            assert!((0x7F7F..=0x7F81).contains(&s), "quad {i}: {s:#x}");
        }
    }

    /// G-032d sample-exact: one VAG (decoded PCM [1000, −2000, 3000, −4000, 5000, −6000, 7000]) through the
    /// Gaussian resampler. Expected values computed from the nocash formula
    /// `out = Σ gauss[tap_index]·x SAR 15` (an independent implementation of the same doc formula), with
    /// i = floor(frac·256) and the taps new..oldest = x[n]..x[n−3]. At pitch 0x1000 the voice emits one output
    /// per source sample: pos 1.0, 2.0, … (the first pos-0 output is the zeroed-buffer ramp-in, ≈ 0).
    #[test]
    fn one_vag_resampled_sample_exact() {
        let x = [1000i16, -2000, 3000, -4000, 5000, -6000, 7000];
        // Pitch 0x1000 (48 kHz → one source sample per output): pos 1.0..7.0.
        let got: Vec<i16> = (1..=7).map(|k| resample_gauss(&x, k as f64)).collect();
        assert_eq!(got, [148, 401, -811, 1212, -1621, 2023, -2432]);
        // Sister 1: pitch 0x2000 skips every other source sample (pos 2, 4, 6).
        let got2: Vec<i16> = [2.0, 4.0, 6.0].map(|p| resample_gauss(&x, p)).to_vec();
        assert_eq!(got2, [401, 1212, 2023]);
        // Sister 2: the fractional index i (the counter's bit 4–11) moves the output: pos 1.25 / 1.5 / 1.75
        // (i = 64 / 128 / 192) interpolate between the pos-1.0 and pos-2.0 answers.
        assert_eq!([1.25, 1.5, 1.75].map(|p| resample_gauss(&x, p)), [299, 460, 530]);
        // Sister 3: the ramp-in from the zeroed buffer — the first output (pos 0, i = 0) is ≈ 0, and linear
        // interpolation would start at x[0] exactly, so the kernel is not a disguised linear one.
        assert_eq!(resample_gauss(&x, 0.0), -1);
        assert_ne!(resample_gauss(&x, 1.5), (x[1] + x[2]) / 2, "not linear midpoint");
    }

    /// The no-device clock ends each voice on the same game frame as the mixer at 48 kHz: one-shots
    /// at several pitches and a key-on delay end by their length, a key-off ends inside its frame,
    /// a loop and a pitch-0 voice never end. Before the clock, a deviceless run never ended any.
    #[test]
    fn the_no_device_clock_ends_voices_on_the_mixers_frame() {
        let mut s = Shared::default();
        let mut m = Mixer::new(48_000, 2);
        let mut c = VoiceClock::default();
        let pcm = |n: usize, l: Option<usize>| Arc::new(Pcm { data: vec![100; n], loop_start: l });
        let play = |voice, n, l, pitch, delay| Cmd::Play { voice, pcm: pcm(n, l), pitch, left: 1.0, right: 1.0, delay, reverb: false, tail: Default::default() };
        let first = vec![play(1, 1600, None, 0x1000, 0.0), play(2, 5000, None, 0x759, 0.0), play(3, 3000, None, 0x2000, 0.0005),
            play(4, 700, Some(0), 0x1000, 0.0), play(5, 900, None, 0, 0.0), play(6, 40_000, None, 0x1000, 0.0)];
        let (mut mix_end, mut clk_end) = (Vec::new(), Vec::new());
        let mut buf = vec![0.0f32; CLOCK_FRAME * 2];
        for frame in 0..30 {
            // Frame 3: key-off voice 6 mid-sample (the driver's kill pass).
            let cmds = match frame { 0 => first.clone(), 3 => vec![Cmd::Stop { voice: 6 }], _ => Vec::new() };
            let e = std::mem::take(&mut s.ended);
            mix_end.extend(e.into_iter().map(|v| (v, frame)));
            clk_end.extend(c.advance().into_iter().map(|v| (v, frame)));
            s.cmds.extend(cmds.iter().cloned());
            c.apply(&cmds);
            m.mix(&mut s, &mut buf);
        }
        mix_end.sort();
        clk_end.sort();
        assert_eq!(clk_end, mix_end);
        let ids: Vec<u32> = clk_end.iter().map(|e| e.0).collect();
        assert_eq!(ids, [1, 2, 3, 6], "the one-shots and the key-off end; the loop and the pitch-0 voice hold");
        assert_eq!(c.live(), 2);
    }

    /// A voice the driver frees with a key-off releases in the mixer and raises its end flag at the
    /// callback that finishes the release, which can land after the driver's next batch has already
    /// re-used the voice: the flag then waits in `ended` for the batch after. The new key-on must
    /// clear it (KON clears ENDX [M sound.md §7]); before, the next `take_ended` handed the old
    /// sound's end to the new one, the driver freed the new voice without a key-off, and the next
    /// start on that voice replaced it mid-sample (07000002's opening line, logged with
    /// NF_SOUND_LOG). Sister: an end raised after the key-on reached the mixer is the new sound's
    /// own and is kept.
    #[test]
    fn a_key_on_clears_the_voices_pending_end_flag() {
        let mut s = Shared::default();
        let mut m = Mixer::new(48_000, 2);
        let pcm = |n: usize| Arc::new(Pcm { data: vec![100; n], loop_start: None });
        let play = |n| Cmd::Play { voice: 3, pcm: pcm(n), pitch: 0x1000, left: 1.0, right: 1.0, delay: 0.0, reverb: false, tail: Default::default() };
        let mut buf = vec![0.0f32; 480 * 2];
        // The old occupant plays, then the driver's kill pass keys it off and frees voice 3.
        s.queue([play(48_000)]);
        m.mix(&mut s, &mut buf);
        s.queue([Cmd::Stop { voice: 3 }]);
        // The driver's next batch re-uses voice 3 for a held start before the mixer runs; then the
        // callback finishes the release and raises the end.
        m.mix(&mut s, &mut buf);
        assert_eq!(s.ended, [3], "the release raised the old occupant's end");
        // The new sound's key-on (the takeover) reaches the output with the flag still pending.
        s.queue([play(4_800)]);
        assert!(s.ended.is_empty(), "the key-on cleared the old occupant's end: {:?}", s.ended);
        // Sister: the new sound's own end (4 800 samples = 10 callbacks) still lands.
        for _ in 0..11 { m.mix(&mut s, &mut buf); }
        assert_eq!(s.ended, [3], "the new sound's own end is kept");
    }

    /// The pause at the output (`SFXPauseAllStreams` op 0x16 / `SFXUnPauseAllStreams` op 0x17 —
    /// `MenuManager_Create`/`Delete` with `pause_sound` [M 0x21b908:121-124, 0x21c2b0:11-22]): the
    /// music queue's playhead (`front`) freezes and resumes exactly; a voice pitched to 0 by the
    /// driver's pause edge (`psiSamplePause` 0xf46c: saved pitch, pitch 0) holds its sample position
    /// and resumes when the recompute restores the pitch [M sound.md §8]. A voice NOT pitched to 0
    /// keeps advancing while the pause is up — the menu's own sounds key on under the pause [M §3.2].
    #[test]
    fn the_pause_holds_the_music_playhead_and_the_pitch0_voice_resumes() {
        let mut s = Shared::default();
        let mut m = Mixer::new(48_000, 2);
        // A looping voice at pitch 0x1000 (one source sample per output) — the ambient loop.
        s.cmds.push(Cmd::Play { voice: 1, pcm: std::sync::Arc::new(Pcm { data: (0..1000).map(|i| (i * 7) as i16).collect(), loop_start: Some(0) }), pitch: 0x1000, left: 1.0, right: 1.0, delay: 0.0, reverb: false, tail: Default::default() });
        // Music: half a second queued (the port's buffered stream).
        s.cmds.push(Cmd::MusicAppend(vec![[100i16, -100]; 16_000]));
        let mut buf = vec![0.0f32; 480]; // 240 stereo frames per mix
        m.mix(&mut s, &mut buf);
        let (p1, m1) = (m.voices[0].pos, s.music_played);
        m.mix(&mut s, &mut buf);
        let (p2, m2) = (m.voices[0].pos, s.music_played);
        assert!(p2 > p1, "unpaused the voice advances (sister): {p1} {p2}");
        assert!(m2 > m1, "unpaused the music playhead advances (sister): {m1} {m2}");
        // The pause: the driver's pitch-0 edge + the stream hold reach the output.
        s.cmds.push(Cmd::Set { voice: 1, pitch: 0, left: 0.0, right: 0.0 });
        s.paused = true;
        m.mix(&mut s, &mut buf);
        let (p3, m3) = (m.voices[0].pos, s.music_played);
        m.mix(&mut s, &mut buf);
        let (p4, m4) = (m.voices[0].pos, s.music_played);
        assert_eq!(p3, p4, "paused the pitch-0 voice's sample position holds");
        assert_eq!(m3, m4, "paused the music playhead holds");
        // The unpause: the driver's recompute restores the pitch; both resume.
        s.cmds.push(Cmd::Set { voice: 1, pitch: 0x1000, left: 1.0, right: 1.0 });
        s.paused = false;
        m.mix(&mut s, &mut buf);
        let (p5, m5) = (m.voices[0].pos, s.music_played);
        m.mix(&mut s, &mut buf);
        assert!(m.voices[0].pos > p5, "unpaused the voice resumes");
        assert!(s.music_played > m5, "unpaused the music resumes");
        // Sister: a voice started while the pause is up (the menu click) still advances.
        s.paused = true;
        s.cmds.push(Cmd::Play { voice: 2, pcm: std::sync::Arc::new(Pcm { data: (0..1000).map(|i| (i * 11) as i16).collect(), loop_start: Some(0) }), pitch: 0x1000, left: 1.0, right: 1.0, delay: 0.0, reverb: false, tail: Default::default() });
        m.mix(&mut s, &mut buf);
        let q1 = m.voices.iter().find(|v| v.id == 2).unwrap().pos;
        m.mix(&mut s, &mut buf);
        let q2 = m.voices.iter().find(|v| v.id == 2).unwrap().pos;
        assert!(q2 > q1, "a while-paused start still advances (the menu click): {q1} {q2}");
    }

    /// (b) A sine into the LEFT send returns wet on BOTH sides on (essentially) every output
    /// frame — no zero gaps. PCSX2's `DoReverb` returns `ReverbUpsample` (Reverb.cpp L120), a
    /// 39-tap FIR over both zero-stuffed side rings whose odd centre tap carries the other side's
    /// wet from 19 ticks ago, so each call produces both channels; the branch this replaces ticked
    /// the core every second frame and held `[wet,0]`/`[0,wet]`, leaving each channel silent half
    /// the time. The right side is fed purely through the shared-RAM diff cross-feed (a left-only
    /// send never writes the right rings directly), so it needs the cross-feed delay (~4.3k frames)
    /// to wake up (~7.7k frames: the reverb address advances once per left/right pair, PCSX2
    /// `RevbGetIndexer` `Cycles >> 1`): warm up 10 000 frames, then judge 10 000.
    /// The reverb's timing is the SPU's 48 kHz whatever the device rate: an impulse's first wet
    /// return lands at the same time in milliseconds on a 48 kHz and a 96 kHz device (the core's
    /// delay offsets are 48 kHz samples [reverb.rs]); ticking the core per device frame put it at
    /// half the time on 96 kHz. Sister: a 44.1 kHz device lands at the same time too.
    #[test]
    fn the_reverb_echo_time_does_not_depend_on_the_device_rate() {
        let first_echo_ms = |rate: u32| {
            let mut rev = Reverb::new(rate);
            rev.depth = 1.0;
            let n = rate as usize; // one second
            for i in 0..n {
                let s = if i < (rate as usize / 1000).max(1) { 0.5 } else { 0.0 };
                let w = rev.process([s, s]);
                if i > (rate as usize / 1000) * 2 && (w[0].abs() > 1e-3 || w[1].abs() > 1e-3) {
                    return i as f64 * 1000.0 / rate as f64;
                }
            }
            f64::NAN
        };
        let (a, b, c) = (first_echo_ms(48_000), first_echo_ms(96_000), first_echo_ms(44_100));
        assert!(a.is_finite() && a > 1.0, "a wet return arrives at 48 kHz ({a} ms)");
        assert!((a - b).abs() < 1.0, "96 kHz echo at {b:.2} ms vs 48 kHz {a:.2} ms");
        assert!((a - c).abs() < 1.0, "44.1 kHz echo at {c:.2} ms vs 48 kHz {a:.2} ms");
    }

    #[test]
    fn the_reverb_returns_wet_on_both_sides_every_frame() {
        let mut rev = Reverb::new(48_000);
        rev.depth = 1.0;
        // A 220 Hz sine, hard left: send[0] = s, send[1] = 0.
        let sine = |i: usize| ((i as f64 * 2.0 * std::f64::consts::PI * 220.0 / 48_000.0).sin() * 16_000.0) as i16;
        let mut frames = Vec::new();
        for i in 0..20_000 {
            let s = sine(i) as f32 / 32_768.0;
            frames.push(rev.process([s, 0.0]));
        }
        let steady = &frames[10_000..];
        // The defect signature: a frame with one side exactly 0 while the other is not (the old
        // code produced this on EVERY frame — 10 000 of 10 000). Allow a handful of legitimate
        // exact-zero crossings in 10 000 frames, measured against the old 50 %+ gap rate.
        let gaps = steady.iter().filter(|f| (f[0] == 0.0) != (f[1] == 0.0)).count();
        let both_silent = steady.iter().filter(|f| f[0] == 0.0 && f[1] == 0.0).count();
        let (max_l, max_r) = steady.iter().fold((0.0f32, 0.0f32), |(l, r), f| (l.max(f[0].abs()), r.max(f[1].abs())));
        assert!(max_l > 1e-3, "left wet present (max {max_l})");
        assert!(max_r > 1e-4, "right wet present through the cross-feed (max {max_r})");
        assert!(gaps + both_silent < 100, "no zero gaps: {gaps} one-sided + {both_silent} silent of {}", steady.len());
        // Left is louder than right here (the right arrives via the diff cross-feed only) — both
        // nonzero is the requirement, the ratio just documents the path.
        assert!(max_l > max_r, "left send dominates but both sides speak: {max_l} vs {max_r}");
    }
}

#[cfg(test)]
mod music_clock_tests {
    use super::*;
    /// music-section-parity: with no device the music playhead advances 32 000 / 60 samples a game
    /// frame (the device's rate at 60 Hz), stops at what is queued, and a stop resets it.
    #[test]
    fn the_headless_music_playhead_runs_on_the_frame_clock() {
        let mut c = VoiceClock::default();
        c.apply(&[Cmd::MusicAppend(vec![[0i16, 0]; 2000])]);
        c.advance();
        assert_eq!(c.music_played(), 533, "one frame = 533.33 samples");
        c.advance(); c.advance();
        assert_eq!(c.music_played(), 1600, "three frames = 1600 exactly");
        for _ in 0..10 { c.advance(); }
        assert_eq!(c.music_played(), 2000, "never past what is queued");
        c.apply(&[Cmd::MusicStop]);
        assert_eq!(c.music_played(), 0);
        c.advance();
        assert_eq!(c.music_played(), 0, "an empty queue does not advance");
    }
}
