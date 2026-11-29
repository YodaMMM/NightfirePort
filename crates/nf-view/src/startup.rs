//! Startup steps and the graphics backend choice after a start that died.
//!
//! A native fault while the GPU driver, an overlay or the audio stack starts ends the process with no panic, so
//! only the log's last line says how far it got. [`step`] names each startup step: the line goes to the log
//! (`eprintln!` writes unbuffered), the step is kept for the native-crash filter (native_crash.rs writes it beside
//! the faulting module), and during a windowed start it is written to `<config dir>/nf-start.txt` together with
//! the backend in use. The file is removed once the first frame is on screen ([`started`]) and on a clean error
//! exit outside the GPU steps ([`abandon`]).
//!
//! So a `nf-start.txt` found at the next start means the last start died inside a step (a native fault, a
//! panic, a GPU error, or the process was killed). When that step was a GPU step and it died on the backend this start would use, [`choose_backend`] moves
//! on to the next backend (Windows: the default set, then `dx12`, then `gl`) and remembers it in `launcher.toml`
//! `gpu`, the same key the launcher's own retry writes. That works whichever program started the game. An
//! explicit `WGPU_BACKEND` from the environment always wins (the launcher marks the one it passes as remembered
//! with `NF_GPU_REMEMBERED=1`, so that one can still move on).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

/// The startup steps, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Step {
    Start = 1,
    LoadDisc,
    EventLoop,
    Audio,
    Window,
    GpuInstance,
    GpuAdapter,
    GpuDevice,
    GpuSurface,
    GpuRenderer,
    FirstFrame,
    Running,
}

const NAMES: [&str; 13] = [
    "(none)", "start", "loading the disc", "event loop", "audio device", "window", "gpu: instance", "gpu: adapter",
    "gpu: device", "gpu: surface", "gpu: renderer", "gpu: first frame", "running",
];

impl Step {
    pub fn name(self) -> &'static str { NAMES[self as usize] }
    /// A step inside the graphics driver (the backend choice can change its outcome).
    pub fn is_gpu(self) -> bool { matches!(self, Step::GpuInstance | Step::GpuAdapter | Step::GpuDevice | Step::GpuSurface | Step::GpuRenderer | Step::FirstFrame) }
    fn from_name(s: &str) -> Option<Step> {
        use Step::*;
        [Start, LoadDisc, EventLoop, Audio, Window, GpuInstance, GpuAdapter, GpuDevice, GpuSurface, GpuRenderer, FirstFrame, Running]
            .into_iter().find(|t| t.name() == s)
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);
/// Set for a windowed start (the marker file is written); headless runs only keep the step in memory.
static ARMED: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);
/// The backend label this start uses (`default`, `dx12`, ...), for the marker file.
static BACKEND: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The last step's name (no allocation: the native-crash filter reads it).
pub fn current_name() -> &'static str { NAMES.get(CURRENT.load(SeqCst)).copied().unwrap_or("?") }

/// `<config dir>/nf-start.txt`.
pub fn marker_path() -> Option<PathBuf> { crate::settings::config_dir().map(|d| d.join("nf-start.txt")) }

/// Enters startup step `s`: a log line, the crash filter's step and (windowed start) the marker file.
pub fn step(s: Step) {
    CURRENT.store(s as usize, SeqCst);
    eprintln!("step: {}", s.name());
    if ARMED.load(SeqCst) && !DONE.load(SeqCst) {
        if let Some(p) = marker_path() { let _ = write_marker(&p, BACKEND.get().map_or("default", String::as_str), s); }
    }
}

/// The first frame is on screen: the start worked, the marker goes.
pub fn started() {
    if DONE.swap(true, SeqCst) { return; }
    CURRENT.store(Step::Running as usize, SeqCst);
    eprintln!("step: {} (startup finished)", Step::Running.name());
    if ARMED.load(SeqCst) { if let Some(p) = marker_path() { let _ = std::fs::remove_file(p); } }
}

/// The start ended with an error that is not the driver's: no backend change next time.
pub fn abandon() {
    if !ARMED.load(SeqCst) || DONE.swap(true, SeqCst) { return; }
    if let Some(p) = marker_path() { let _ = std::fs::remove_file(p); }
}

pub fn write_marker(p: &Path, backend: &str, s: Step) -> std::io::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    std::fs::write(p, format!("backend = {backend}\nstep = {}\n", s.name()))
}

/// The marker's (backend, step); None when it is missing or unreadable.
pub fn read_marker(text: &str) -> Option<(String, Step)> {
    let mut backend = None;
    let mut step = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            "backend" => backend = Some(v.trim().to_string()),
            "step" => step = Step::from_name(v.trim()),
            _ => {}
        }
    }
    Some((backend?, step?))
}

/// The backend tried after `prev` faulted while the driver started (`None` = back to the default set).
pub fn next_backend(prev: &str) -> Option<&'static str> {
    let prev = prev.trim().to_ascii_lowercase();
    if cfg!(windows) {
        match prev.as_str() {
            "dx12" | "d3d12" => Some("gl"),
            "gl" | "gles" | "opengl" => None,
            _ => Some("dx12"),
        }
    } else {
        match prev.as_str() {
            "gl" | "gles" | "opengl" => None,
            _ => Some("gl"),
        }
    }
}

/// What [`choose_backend`] decided.
#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    /// The backend list for `WGPU_BACKEND` parsing (None = the default set).
    pub backend: Option<String>,
    /// A changed remembered value to save (Some(None) = clear it).
    pub remember: Option<Option<String>>,
    pub note: Option<String>,
}

/// The pure decision: `explicit` = a `WGPU_BACKEND` the player set; `remembered` = the launcher's remembered
/// backend (from its environment or launcher.toml); `marker` = the last start's unfinished step file.
pub fn decide(explicit: Option<&str>, remembered: Option<&str>, marker: Option<(String, Step)>) -> Choice {
    if let Some(e) = explicit.filter(|e| !e.trim().is_empty()) {
        return Choice { backend: Some(e.trim().to_string()), remember: None, note: Some(format!("WGPU_BACKEND={} set", e.trim())) };
    }
    let now = remembered.map(str::trim).filter(|r| !r.is_empty()).map(str::to_ascii_lowercase);
    let label = now.clone().unwrap_or_else(|| "default".into());
    match marker {
        Some((b, s)) if s.is_gpu() && b.trim().eq_ignore_ascii_case(&label) => {
            let next = next_backend(&label).map(str::to_string);
            let note = format!("the last start stopped at \"{}\" on the {label} graphics backend; this start uses {}",
                s.name(), next.as_deref().unwrap_or("the default backends"));
            Choice { backend: next.clone(), remember: Some(next), note: Some(note) }
        }
        Some((b, s)) => Choice { backend: now, remember: None, note: Some(format!("the last start stopped at \"{}\" ({b} backend)", s.name())) },
        None => Choice { backend: now, remember: None, note: None },
    }
}

/// Reads the environment, launcher.toml and the marker, applies [`decide`] and arms the marker for this
/// windowed start. Returns the backend list to use (None = the default set). Call once, before the window.
#[cfg(not(target_os = "android"))]
pub fn choose_backend() -> Option<String> {
    let env = std::env::var("WGPU_BACKEND").ok();
    let from_launcher = std::env::var_os("NF_GPU_REMEMBERED").is_some();
    let cfg_path = crate::launcher::config::default_path();
    let cfg_gpu = cfg_path.as_deref().and_then(|p| crate::launcher::config::LauncherConfig::load(p).gpu);
    let (explicit, remembered) = if from_launcher { (None, env.clone().or(cfg_gpu)) } else if env.is_some() { (env.clone(), None) } else { (None, cfg_gpu) };
    let marker = marker_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| read_marker(&t));
    let c = decide(explicit.as_deref(), remembered.as_deref(), marker);
    if let Some(n) = &c.note { eprintln!("start: {n}"); }
    if let (Some(r), Some(p)) = (&c.remember, cfg_path.as_deref()) {
        let mut cfg = crate::launcher::config::LauncherConfig::load(p);
        cfg.gpu = r.clone();
        if let Err(e) = cfg.save(p) { eprintln!("start: the backend choice was not saved: {e}"); }
    }
    let _ = BACKEND.set(c.backend.clone().unwrap_or_else(|| "default".into()));
    ARMED.store(true, SeqCst);
    let _ = CHOSEN.set(c.backend.clone());
    c.backend
}

/// The backend list `choose_backend` picked for this process: None = not called (headless runs: `WGPU_BACKEND`
/// as given), Some(None) = the default set.
static CHOSEN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
pub fn decided() -> Option<Option<&'static str>> { CHOSEN.get().map(|c| c.as_deref()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_round_trip_and_names() {
        let d = std::env::temp_dir().join(format!("nf-startup-marker-{}", std::process::id()));
        let p = d.join("nf-start.txt");
        write_marker(&p, "dx12", Step::GpuDevice).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(read_marker(&t), Some(("dx12".into(), Step::GpuDevice)));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(read_marker("step = gpu: adapter\n"), None, "no backend line");
        assert_eq!(read_marker("backend = default\nstep = bogus\n"), None);
        for s in [Step::Start, Step::LoadDisc, Step::EventLoop, Step::Audio, Step::Window, Step::GpuInstance, Step::GpuAdapter,
            Step::GpuDevice, Step::GpuSurface, Step::GpuRenderer, Step::FirstFrame, Step::Running] {
            assert_eq!(Step::from_name(s.name()), Some(s));
        }
    }

    #[test]
    fn a_gpu_fault_moves_to_the_next_backend_once() {
        let m = |b: &str, s| Some((b.to_string(), s));
        // No marker: the remembered backend (or the default set) as before.
        assert_eq!(decide(None, None, None), Choice { backend: None, remember: None, note: None });
        assert_eq!(decide(None, Some("dx12"), None).backend.as_deref(), Some("dx12"));
        // Died in the driver on the default set: next start uses the next backend and remembers it.
        let c = decide(None, None, m("default", Step::GpuDevice));
        let want = if cfg!(windows) { "dx12" } else { "gl" };
        assert_eq!(c.backend.as_deref(), Some(want));
        assert_eq!(c.remember, Some(Some(want.to_string())));
        // A crash on an older backend than the one now remembered (the launcher already moved on): no change.
        let c = decide(None, Some(want), m("default", Step::GpuAdapter));
        assert_eq!((c.backend.as_deref(), c.remember), (Some(want), None));
        // Not a GPU step (the audio device, the window): no backend change.
        let c = decide(None, None, m("default", Step::Audio));
        assert_eq!((c.backend, c.remember), (None, None));
        // The player's own WGPU_BACKEND always wins.
        let c = decide(Some("vulkan"), None, m("vulkan", Step::GpuDevice));
        assert_eq!((c.backend.as_deref(), c.remember), (Some("vulkan"), None));
        // The chain ends back at the default set (no loop that sticks on a broken backend).
        if cfg!(windows) {
            assert_eq!(next_backend("default"), Some("dx12"));
            assert_eq!(next_backend("DX12"), Some("gl"));
        }
        assert_eq!(next_backend("gl"), None);
        let c = decide(None, Some("gl"), m("gl", Step::FirstFrame));
        assert_eq!((c.backend, c.remember), (None, Some(None)));
    }
}
