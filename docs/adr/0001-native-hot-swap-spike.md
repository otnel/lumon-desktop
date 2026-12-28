# ADR 0001: Persistent native shell with versioned runtime processes

- **Status:** Accepted; Phase 1/2 validated and integrated as the default personal-install runtime in 0.3.2 (one-time bridge restart from older `versions/` layouts; managed MSI keeps the desktop executable)
- **Date:** 2026-12-27
- **Scope:** Windows x64 desktop (`lumon-desktop`)

## Context

Today an update downloads and verifies the next `lumon-desktop.exe`, stages it
under `%LOCALAPPDATA%\Lumon\versions\<version>\`, and after the update lens
settles the old process quits and a helper relaunches the new executable. The
visible window closes and a new one opens; the next process also draws the
landing cover before restoring the saved session. The product requirement is
that an update never closes the window, never drops the login/session, and
leaves the existing 1.7 s WGSL update lens visually unchanged. The UI must stay
fully native Rust/Rune: no WebView2, no JavaScript UI stack.

Rust has no stable ABI for swapping compiled code inside one process. Rune's
`hot` feature is a development-time `cdylib` reload that never unloads
generations and is not suitable for signed production updates.

## Decision

Split the desktop into two native Rust roles inside the existing workspace:

1. **`lumon-shell`** (`crates/lumon-shell`) is the persistent process. It owns
   the top-level window, its event loop, input normalization, the GPU
   compositor and the update lens. The window is created with Rune's
   `rune-window` host and Rune's public embed API
   (`rune::embed::LayerHost::from_window_handle`) attaches a renderer to that
   existing window, so no second window is ever created for a runtime.
   In production the shell will also own the session vault, version store,
   signed updater and `fleet-node.exe` supervision.
2. **`lumon-runtime`** (`crates/lumon-runtime`) is the versioned application
   process. It owns no window: Rune's `HeadlessStepper` renders the app
   offscreen on the GPU and a frame sink emits RGBA8 frames to the shell.
   Input, resize, snapshot/restore, drain and quit arrive over stdin; frames
   and control events leave over stdout.
3. **`lumon-protocol`** (`crates/lumon-protocol`) is the versioned,
   OS/Rune-free IPC contract: bounded length-prefixed packets, typed JSON
   messages, framed RGBA8 frames, and a schema-versioned snapshot envelope.

During an update the active generation keeps running and stays on screen while
the shell starts the next runtime, asks the active runtime for a snapshot,
restores it into the new runtime, waits for its first post-restore frame, and
then runs the update lens. The lens WGSL and timing are copied verbatim from
`src/transition.rs` (enforced by unit tests); the shell switches the shader's
input from the frozen old frame to the new frame during the blackout portion
of the lens. At the end of the lens the old runtime is retired and the new
runtime becomes live. The window, its handle and its process never change.

## Alternatives considered

- **In-process `cdylib` generations:** avoids a second process but depends on
  unstable Rust ABI, cannot safely unload generations already touched by
  threads, and would pin Rune/compiler internals. Rejected.
- **WebView2/HTML UI:** explicitly rejected by the product requirement.
- **Shared D3D12 texture across processes first:** the desired steady-state
  transport, but it requires new platform/FFI code. Phase 1 deliberately uses
  inherited anonymous pipes carrying raw RGBA8 frames so the full handoff and
  lens can be validated with no new `unsafe` beyond Rune's documented embed
  call. The transport is isolated behind the runtime buffer/compositor boundary
  so a shared-texture backend can replace it later.
- **Window recreation by two runtimes:** rejected because the visible window
  would still be destroyed/recreated and z-order, activation and DPI state
  would be lost.

## Consequences

- **Validated in the Phase 1 spike:** on Windows, clicking "Solicitar
  actualización" in runtime v1 produced a v2 process in 293–451 ms, restored
  the v1 click count into v2, played the 1.7 s lens over the frozen v1/v2
  frames, and switched the same shell process/window to v2; input sent to v2
  continued to work. Shell and child processes were verified by logs and
  screenshots; unit tests enforce shader/timing parity with the app lens.
- **Phase 2 real-app hosting validated:** `crates/lumon-runtime` now compiles
  the real `src/` application modules via path includes, so the shell displays
  the actual Lumon UI (signed-in Cliente session, live catalog, photos) with
  pointer, wheel and keyboard/text input forwarded over IPC. A F5-triggered
  hot swap starts a second real runtime, restores a schema-versioned app
  snapshot (role, section/tab, product/storefront view, cart, orders, query
  text, theme, map prefs, favorites, recents, account email/role), waits for
  `ready` (catalog loaded, never revealing a loading screen), runs the same
  lens and switches the same window/process to v2. The verified swap kept the
  Explorar tab, the "cafe" query and its 6-result filter, and the signed-in
  session. The old legacy updater is disabled inside shell-hosted runtimes;
  the shell announces availability with `updateAvailable`, the real app's
  update prompt ("Reiniciar") answers `updateRequested`, and the shell runs
  the snapshot/lens/swap sequence (`LUMON_SPIKE_UPDATE_AVAILABLE=1` or F5
  exercises it in development). The shell-side signed updater/manifest v2
  that will replace the environment trigger is not implemented yet.
- **Unsafe boundary:** the spike has one documented `unsafe` call in
  `crates/lumon-shell/src/main.rs` to attach Rune to the window's raw handles.
  Production work moves that behind a safe `lumon-platform` wrapper.
- **Transport cost:** raw RGBA8 frames are about 4.1 MB at 1280×800; the pipe
  transport is acceptable for a spike but CPU readback/upload must be replaced
  or augmented by a shared GPU texture/shared memory ring before shipping.
- **Startup/freeze:** the spike prepares the next runtime synchronously in the
  event loop; the old frame stays on screen but its animation pauses for the
  preparation window. Production work makes preparation fully asynchronous.
- **Missing production pieces:** shell-owned session vault (session currently
  still loads from the app store/Credential Manager in each runtime), signed
  manifest v2 + version store/rollback + real update staging/trigger,
  custom titlebar drag/resize/minimize/close hit-testing (the shell currently
  keeps OS decorations), IME composition/clipboard/accessibility/drag-drop
  bridges, GPU-device-loss recovery, runtime crash auto-restart, and stable
  product/business IDs in snapshots instead of catalog indices. (Runtime
  preparation is now non-blocking: the shell advances `AwaitSnapshot → WaitHello
  → WaitReady` from its event loop while the active generation keeps rendering
  and accepting input; only during the 1.7 s lens is input paused.)
- **Migration release:** existing 0.2.2 clients understand only manifest
  schema 1 and relaunch on update. One bridge release must move them to the
  new layout; subsequent app updates no longer close the window.

## References

- Protocol and lifecycle: [`docs/HANDOFF_PROTOCOL.md`](../HANDOFF_PROTOCOL.md)
- Crates: `crates/lumon-protocol`, `crates/lumon-shell`, `crates/lumon-runtime`
- Lens source: `src/transition.rs` (`TRANSITION_WGSL`, `SWAP_SECS = 1.7`)
