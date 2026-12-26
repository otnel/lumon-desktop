# Historical design draft — not current architecture

> Archived research draft. The current design contract is [DESIGN.md](../../DESIGN.md) and [AGENTS.md](../../AGENTS.md).


> Architecture reference for the agent-desktop direction in this repository.
> Stack: Rust 2024 + Rune 0.3 (`github.com/anomalyco/rune`, pinned rev `705c95710c6ed650dcb5888081542f3efbd27a1e`), no webview.

## 1. Goals

- Native, high-performance UI: `<100 ms` cold start, sustained `120 Hz`.
- Full UI hot-swap **without killing agent sessions**: the UI is disposable, the session is not.
- Shader-controlled, smooth visual transition (Metal / wgpu) between old and new UI.
- Decoupled architecture: agent runtime, UI, and supervision are separate concerns.
- Cross-platform: macOS Metal first, then Linux (`wgpu` + Wayland) and Windows (`wgpu` + DX12).
- Clean, testable code that agentic tools can inspect, edit, and verify (headless snapshots, deterministic state, no `unsafe`).

## 2. Principios de Diseño

- **The UI is disposable.** Any UI process can be killed and rebuilt from runtime state; nothing durable lives only in the view layer.
- **Single source of truth outside the UI.** Agent sessions, tool calls, approvals, and history belong to the runtime/state store, never to Rune `State`.
- **Controlled render pipeline with direct shader access.** Rune owns windowing and GPU submission; custom effects go through `App::compositor` + `El::effect` slots and WGSL, never through ad-hoc view hacks.
- **Zero-copy / low-latency IPC.** Local sockets/named pipes, compact binary frames, snapshots on attach and deltas afterwards.
- **Hot-swap is visually intentional.** It is a designed shader transition with a rollback path, not a flicker or an unexplained restart.

## 3. Arquitectura de Alto Nivel

```
+---------------------------- Host / Supervisor Process ---------------------------+
|  lifecycle: spawn, supervise, restart                                            |
|  owns swap state machine (prepare -> spawn -> ready -> commit | abort)           |
|  brokers IPC endpoints; never holds session logic                                |
+-------------+-----------------------------------------+--------------------------+
              | UiToRuntime / RuntimeToUi               | control + health
              v                                         v
+--------------------------- Agent Runtime (daemon) --------+   +--------------------+
|  agent sessions, tool execution, approvals, event log     |   | Update Service     |
|  persists snapshots/deltas (sled or file+mmap)            |<->|  signed manifest   |
|  survives every UI restart (independent process)          |   |  stage UI binary   |
+-------------+---------------------------------------------+   |  request swap      |
              ^                                                 +--------------------+
              | local socket / named pipe (tokio + interprocess)
+--------------------------- UI Process (Rune) -------------+
|  Rune window host + renderer (Metal/DX12/wgpu, WGSL)      |
|  view tree built with Rune El + State projected from runtime |
|  App::compositor + El::effect slots: transition shader, fx |
|  system glass via El::system_material / El::backdrop_blur |
+-----------------------------------------------------------+
```

- **Host/Supervisor** is the only parent that spawns and reaps UI processes.
- **Agent Runtime** owns sessions and runs tools; UI reconnects after every swap without losing a run.
- **UI Process** renders from a runtime `Snapshot` + `Delta` stream.
- **Update Service** verifies and stages UI artifacts, then asks the supervisor to swap.

## 4. Hot-Swap Flow (7 steps)

1. **Stage.** Update Service downloads/verifies the new UI binary (signature, hash, version) into an atomic staging directory and asks the supervisor to swap.
2. **Prepare.** Supervisor sends `SwapPrepare { generation, deadline }` to old UI; old UI freezes input, snapshots cheap UI state (route, scroll, selection, window geometry) and forwards it to the runtime.
3. **Spawn.** Supervisor starts the new UI process (`--attach <generation>`); it connects to the runtime and receives `Snapshot`.
4. **Restore.** New UI builds its Rune view tree from the snapshot, renders until the first stable frame, then sends `SwapReady { generation }`.
5. **Blend.** Old UI keeps the window and runs the transition compositor: old frame (texture) -> new frame (texture) over `t: 0..1` in WGSL.
6. **Commit.** At `t = 1` supervisor commits the generation: focus/input move to the new window, old UI exits cleanly, runtime drops the old connection.
7. **Abort / rollback.** If the new UI misses the deadline, crashes, or sends no `SwapReady`, old UI cancels the shader, unfreezes input, and keeps running; the runtime is untouched.

| Variant | How | Pros | Cons | Verdict |
|---|---|---|---|---|
| Full process restart | Spawn new UI binary, swap at window level | Crash-safe, clean state, any code change | Needs handoff + shader | **Production baseline** |
| Dynamic library reload | `cdylib` hot-reload inside one process | Instant, no state loss | ABI fragility, `unsafe` boundaries, state leaks | Dev only: Rune `hot` feature (function-body patches) |
| In-process scene swap | Replace Rune view tree / scene | No process or IPC overhead | Cannot recover from renderer panic; view code only | Optional for low-risk visual changes |
| **Hybrid (recommended)** | Rune `hot` for dev edits; full UI process restart in production; scene swap only as UX shortcut | Fast inner loop + safe production | Two paths to maintain | **Recommended** |

## 5. Tech Stack Recomendado

| Layer | Choice | Notes |
|---|---|---|
| Language | Rust 2024 (toolchain pinned, `#![forbid(unsafe_code)]`) | `rust-toolchain.toml` in repo |
| UI + windowing + renderer | Rune 0.3, pinned rev `705c9571…` | `rune = { git = "https://github.com/anomalyco/rune", rev = "…" }`; window host, Metal/DX12/wgpu, WGSL; no webview |
| UI layer | Rune view tree (`El`, `Cx<State>`, `AppSpec`) + `El::effect` compositor | Optional `rune-kit` components; `rune-fx` / `rune-light` for effects and lighting; glass via `El::system_material` / `El::backdrop_blur` |
| IPC | `tokio` + `interprocess` (Unix socket / Windows named pipe) | Compact binary frames |
| Wire codec | `rkyv` (zero-copy) or `postcard` / `bincode` | Start with `postcard`; use `rkyv` only if measured |
| State store | `sled` or single file + `mmap` | Start file + `mmap`; versioned snapshots |
| Hot reload | Rune `hot` feature (`hot = ["rune/hot"]`, `rune dev`, `rune.toml [dev] patch`) + `notify` | Live function-body reload in dev; full UI process restart in production |
| Observability / errors / CLI | `tracing`, `anyhow`, `thiserror`, `clap` | Structured logs, no secrets |

### Rune-specific mapping (replaces egui / GPUI / pure wgpu open questions)

| Generic assumption | Rune reality |
|---|---|
| `winit` | Rune window host (`AppSpec`, `Titlebar`, native window/chrome) |
| `wgpu` directly | Rune renderer: Metal on macOS, DX12 on Windows, `wgpu` on Linux/Wayland |
| Raw WGSL pipeline | Rune compositor shaders via `App::compositor` + `El::effect(mark)` slots (`effect_data`, `effect_backdrop`, `effect_bleed`) and `rune-fx` / `rune-light` |
| `hot-lib-reloader` | Rune `hot` feature for live function-body patches (dev) + full UI process restart (production) |
| `egui` / `GPUI` | Rune view tree (`El` + `Cx<State>`) + `El::effect` compositor; no webview, no JS |

## 6. Estructura de Carpetas Sugerida

```
agent-desktop/
  Cargo.toml        # [workspace] members
  rune.toml         # [dev] patch, [bundle] metadata
  rust-toolchain.toml
  crates/
    agent-runtime/  # daemon: sessions, tools, approvals, event log
    supervisor/     # spawn/supervise UI, swap state machine, IPC broker
    shared/         # UiToRuntime, RuntimeToUi, Snapshot, wire codec
    ui/             # Rune app: view tree, State projection, themes
      src/main.rs
      src/view.rs
      ...
    shaders/        # WGSL transition + effect shaders
  assets/           # icons, photos (existing)
```

Current repo note: it is a **single crate** today. Map `ui` -> `src/` (existing Rune app), and add `shared`, `agent-runtime`, `supervisor`, and `shaders` as new workspace crates/folders as the architecture lands. Keep `src/main.rs` as the Rune entry point until the workspace split is justified.

## 7. Protocolo IPC (mínimo)

```rust
#[derive(Serialize, Deserialize)]
pub enum UiToRuntime {
    Hello { protocol: u16, generation: u64 },
    SnapshotAck { seq: u64 },
    Intent(UiIntent), // SendMessage, ApproveTool, CancelRun, ...
    SwapReady { generation: u64 },
}

#[derive(Serialize, Deserialize)]
pub enum RuntimeToUi {
    Welcome { protocol: u16, session: SessionSummary },
    Snapshot(Box<Snapshot>),
    Delta { seq: u64, patch: StatePatch },
    Event(RuntimeEvent), // run progress, tool output, approvals
    SwapPrepare { generation: u64, deadline_ms: u64 },
    SwapCommit { generation: u64 },
}

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub seq: u64,
    pub session_id: String,
    pub route: String,
    pub messages: Vec<Message>,
    pub runs: Vec<RunSummary>,
    pub pending_approvals: Vec<Approval>,
    pub ui: UiContext, // scroll, selection, window size
}
```

Rules: one handshake per UI generation; `seq` is monotonic and `Delta` is idempotent/replayable; unknown intents are rejected, never guessed; payloads are size-capped and versioned (`protocol`).

## 8. Shader de Transición

Full-screen pass sampling two textures (`old_tex`, `new_tex`), a sampler, UV, time `t: f32` in `0.0..=1.0`, and `params: vec4<f32>` (mode, intensity, seed, direction). Run as a single full-screen triangle.

```wgsl
struct TransitionParams { mode: f32, intensity: f32, seed: f32, direction: f32 };

@fragment
fn fs(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let a = textureSample(old_tex, samp, uv);
    let b = textureSample(new_tex, samp, uv);
    return mix(a, b, smoothstep(0.0, 1.0, t));
}
```

Modes: `dissolve` (noise threshold), `particle_dissolve` (noise + cell offset), `directional_wipe`, `glitch` (row offset + chromatic aberration), `morph` (UV warp with bounded displacement). Always include a reduced-motion crossfade fallback and clamp duration (~250–400 ms).

In Rune: the old UI process keeps the window and runs the pass inside `App::compositor` through an `El::effect(mark)` slot (`effect_data` carries `[t, mode, intensity, seed]`; `effect_backdrop` when the new frame arrives as a backdrop). Old UI keeps rendering until the new UI reports `SwapReady`; if it never does, the shader snaps back and the swap aborts.

## 9. Roadmap de Implementación

**Fase 0 — Skeleton**
- [ ] Convert to workspace (`crates/ui`, `shared`, `agent-runtime`, `supervisor`).
- [ ] Supervisor spawns runtime + Rune UI; `Hello`/`Welcome` handshake over local socket.
- [ ] `postcard` framing + `clap` dev flags (`--ui-binary`, `--generation`).
- [ ] Keep existing Rune headless checks (`cargo test`, `--snap`) green.

**Fase 1 — Estado real**
- [ ] `Snapshot` + `Delta`; runtime owns sessions/tools/approvals.
- [ ] State store (file + `mmap` first) with schema version and replay.
- [ ] UI reconnects and restores state after UI crash/restart.
- [ ] Remove durable state from Rune `State` (it becomes a projection).

**Fase 2 — Hot-swap**
- [ ] Signed/staged UI binary + supervisor swap state machine.
- [ ] Implement the 7-step flow with deadline and rollback.
- [ ] Transition compositor slot + WGSL dissolve/wipe modes.
- [ ] Dev workflow: Rune `hot` feature (`rune dev`) for function-body patches.

**Fase 3 — Polish**
- [ ] Shader presets, reduced-motion fallback, GPU perf budget (`over budget 0`).
- [ ] Enforce budgets: cold start `<100 ms`, stable `120 Hz`.
- [ ] `rune bundle` packaging, macOS notarization, Windows signing.
- [ ] Update service with signed manifest, defer/rollback, and release notes.

## 10. Riesgos y Mitigaciones

| Risk | Impact | Mitigation |
|---|---|---|
| Focus loss during window handoff | Keystrokes dropped or stuck modifiers | Supervisor coordinates activation; new window takes focus before old hides; test macOS/Windows/Linux activation policies; explicit input freeze window |
| Inconsistent state between UI processes | Stale view or lost edits | Runtime is source of truth; generation + `seq` on every frame; `Delta` replay after `Snapshot`; reject intents from dead generations |
| Shader perf on full-screen pass | Frame drops at 120 Hz | Single full-screen triangle, no loops over texels, precomputed noise LUT, measure with Rune `--script` timings; budget enforced in CI |
| IPC complexity | Deadlocks, partial frames, version skew | Start with Unix socket + `postcard` (named pipe on Windows), length-prefixed frames, `protocol` version in handshake, timeouts and one in-flight request per channel |
| macOS sandbox / notarization | Blocked launch or update | Hardened Runtime + notarized bundle, no downloaded unsigned binaries, staging inside app container, test swap under sandbox profile |
| Renderer crash in new UI | Black window during swap | Old UI remains alive until commit; abort path restores old frame; supervisor restarts failed UI with last known good binary |

## 11. Decisiones Abiertas

Resolved for Rune:

- **UI toolkit:** Rune view tree + optional `rune-kit` components. No egui/GPUI, no webview. Custom rendering via `App::compositor` / `El::effect` + `rune-fx`.
- **Process model:** Agent Runtime is a separate daemon by default; an in-process dev mode (`--in-process-runtime`) exists for fast iteration only.
- **Hot reload:** dev uses Rune `hot` function-body patches; production uses full UI process restart with the transition shader.
- **WGSL shader edits:** hot-reloadable in dev (file watch + pipeline reload); compiled/frozen into release artifacts.
- **Snapshot fidelity:** include route, scroll, selection, and window geometry where cheap; skip transient animation, hover, and focus ring state.

Still open:

- Default transition style and whether users can disable it per profile.
- Handoff transport for the new frame: OS shared texture (IOSurface / DXGI shared handle) vs. CPU readback for the first version.
- Whether the update service lives inside the supervisor or as its own process.

---

This document is the starting point; large architecture changes must be reflected here first.
