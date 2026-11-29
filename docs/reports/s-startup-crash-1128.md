# s/startup-crash-1128: access violation a few seconds after start

Issues #4 (v0.1.38) and #6 (v0.1.41): the game, started from another program on Windows x64, ends with
0xC0000005 three to four seconds in. No log came with either report, so the faulting step is unknown.

## Unsafe and FFI paths in the first seconds

| Path | Verdict |
| --- | --- |
| Disc image | Plain `std::fs` reads (nf-formats/iso9660.rs), no memory mapping: a missing or short file is an error, not a fault. |
| Audio (cpal/WASAPI) | `nf_audio::Output::open` returns None on no device, an unsupported format or a stream error; no unsafe in nf-audio. A fault inside a driver or audio effect DLL cannot be caught from Rust. |
| Movies | oxideav-mpeg12video and our demuxer are safe Rust: a bad stream panics at worst. |
| Gamepad (gilrs) | Behind the off-by-default `gamepad` feature; not touched. |
| Window (winit) | `create_window(..).expect(..)` panicked on failure; now a message and exit 1. |
| GPU (wgpu) | The likeliest place for a driver fault: every start created the Vulkan, DX12 and OpenGL backends (OpenGL opens a hidden window and the driver's OpenGL ICD on Windows), and Vulkan loads every implicit layer (overlays, recorders). Surface/device/config failures were `expect` panics. |
| pose_pool.rs | Real soundness bug: a panic in a pose item on the calling thread unwound past `run` while the job stayed published, so the worker threads kept calling a closure whose frame was gone (use after free: an access violation instead of a panic report). Fixed with drop guards. |
| clipboard.rs | `get` read up to 4096 UTF-16 units looking for a NUL without checking the block size: capped by `GlobalSize`. Not on the startup path. |
| native_crash.rs, stdio_guard.rs, launcher FFI | Reviewed; struct layouts and handle lifetimes are correct. |

## Changes

- `startup.rs`: named startup steps (`step: ...` log lines, unbuffered). The current step is kept for the crash
  handlers. A windowed start writes `<config dir>/nf-start.txt` (backend + step) at each step and removes it
  after the first frame is presented.
- Backend fallback for any front end: a `nf-start.txt` left on a GPU step by the last start, on the backend this
  start would use, moves the game to the next backend (Windows: default set, then dx12, then gl, then back to
  the default set) and remembers it in launcher.toml `gpu`. A direct start now also honours the remembered
  `gpu` (before, only our launcher passed it). A player's own `WGPU_BACKEND` always wins; the launcher marks
  the one it passes with `NF_GPU_REMEMBERED=1`.
- Default backend set is Vulkan/DX12/Metal; OpenGL is created only when those offer no adapter.
- Window, surface, device and surface-config failures end with a message box and exit 1 instead of a panic.
- native_crash.rs: the crash text ends with `last startup step: <step>`; a vectored handler writes one
  `first-chance exception ...` line (module+offset, access, step) for each of the first four fatal-class
  faults, before any other handler can end the process; with a piped log the filter gives the relay thread
  50 ms to copy the last lines into the file before the crash text.

## Tests

- Unit: `startup::tests` (marker round trip, backend chain and its guards), `pose_pool::tests` (a panicking
  caller item closes the job before unwinding). On the old code this test process itself ended with
  0xC0000005: a panic in a pose item becomes an access violation, the exit code in both issues.
- `native_crash_log_live` (real exe, raised access violation): step in crash file and log, first-chance line
  before the crash text, piped log holds the last line before the fault.
- Headless boots: `NightfirePort <iso> 07000048 --frame 240 --shot` and `07000002 --frame 240 --shot`, same
  adapter as before (Vulkan), no first-chance lines.

## Unproven

- The cause of #4 and #6. Nothing here shows which step faulted on that PC; the backend fallback helps only if
  it is the GPU driver (or a Vulkan layer / OpenGL ICD) and it needs one more start after the crash.
- The windowed path (marker writes, fallback on a real fault, message boxes) was not run: no game windows on
  this machine. Its logic is covered by the `decide` unit tests only.
- The pose-pool fault needs a panic in a pose item first, and the front-end map (07000048) loads no character
  meshes, so it is an unlikely match for a fault 3-4 s after start; it is fixed because it turns any such panic
  into the same exit code.
