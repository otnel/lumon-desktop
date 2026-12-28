# Runtime handoff protocol (v1)

The shell and each versioned runtime exchange length-prefixed packets over the
runtime's inherited stdin/stdout pipes. No network socket or named pipe is
exposed to other processes; inheriting the pipe handles is the authentication
boundary for the spike. The production shell additionally gates runtime
startup behind signed artifacts and its version store.

Implementation: `crates/lumon-protocol` (`PROTOCOL_VERSION = 1`).

## Wire format

```text
[packet kind: u8][payload length: u32 big-endian][payload: length bytes]
```

| Kind | Payload |
|---|---|
| `1` JSON | UTF-8 JSON control message (`ShellMessage` or `RuntimeMessage`) |
| `2` frame | `[header length: u32 BE][header JSON][width * height * 4 RGBA8 bytes]` |

Limits:

- JSON message: 2 MiB.
- Frame header JSON: 16 KiB.
- Frame payload: 64 MiB; dimensions `1..=8192` per edge; `scale` finite and
  positive; `time_s` finite and non-negative.
- Frame pixel count must equal `width * height * 4` exactly (checked
  arithmetic). Readers reject truncated packets, trailing/garbled headers and
  unknown packet kinds. A clean EOF at a packet boundary is `Ok(None)`.

Frame header fields: `seq`, `width`, `height`, `scale`, `timeS`. Pixels are
tightly packed straight (non-premultiplied) sRGB RGBA8 from top-left, matching
Rune's `FrameSink` output.

## Messages

### Shell → runtime (`ShellMessage`)

| Type | Fields | Meaning |
|---|---|---|
| `hello` | `protocol` | First message after spawn. Runtime must answer `hello`. |
| `restore` | `snapshot: { version, payload }` | Replace UI state with a snapshot from the previous generation. |
| `start` | — | Begin emitting frames. Sent after `resize` (fresh runtime) or after `restore` (replacement), preventing stale pre-restore frames. |
| `snapshotRequest` | `requestId` | Ask for a state snapshot; answered by `snapshot` with the same id. |
| `updateAvailable` | `available, version?` | Shell's updater found (or cleared) a newer runtime; the runtime shows/hides its update prompt and answers `updateRequested` when accepted. |
| `updateStatus` | `status: { kind: checking \| upToDate \| ready(version) \| error(message) }` | Updater lifecycle shown in Ajustes while the shell owns update checks. |
| `openUrl` | `url` | Deep link forwarded from a launch/second-instance request to the active runtime. |
| `input` | `event` | Normalized input event (see below). |
| `resize` | `width, height, scale` | Logical viewport in points and device pixels per point. |
| `drain` | `requestId` | Stop accepting new work and flush; answered by `drained`. |
| `quit` | — | Graceful process exit after its generation is retired. |

### Runtime → shell (`RuntimeMessage`)

| Type | Fields | Meaning |
|---|---|---|
| `hello` | `protocol, runtimeVersion, capabilities` | Handshake answer. Protocol mismatch is fatal for that runtime. |
| `snapshot` | `requestId, snapshot` | Snapshot answer. |
| `drained` | `requestId` | Drain answer. |
| `ready` | — | Sent once after `start` when the runtime is ready to be revealed (images settled, catalog loaded or 6 s fallback, content-ready post-restore frame already emitted). |
| `updateRequested` | - | User accepted an available update in the runtime UI; the shell owns staging and the lens. |
| `checkUpdate` | - | User pressed "Buscar" in Ajustes; the shell starts a signed update check. |
| `windowAction` | `action: minimize \| maximize \| close` | Caption control drawn in the shell-hosted titlebar requests a window action. |
| `error` | `message` | Non-fatal diagnostic surfaced by the shell. |

### Input events

Coordinates are logical window points (physical pixels divided by display
scale), the units Rune's runtime API expects:

- `pointerMove { x, y }`
- `pointerDown { x, y, button }` / `pointerUp { x, y, button }` where `button`
  is `primary`, `secondary` or `middle`
- `wheel { x, y, deltaY }` (vertical wheel delta in points; one line = 32 pt in
  the shell spike)
- `key { key, text, mods, repeat, pressed }`: `key` is a layout character,
  a standardized named key (`enter`, `backspace`, arrows, `pageUp`, `f1..f24`,
  etc.) or `unknown`; `text` is the OS layout-resolved text produced by the
  press (if any); `mods` carries `shift/ctrl/alt/logo`. The runtime maps
  primary-modifier chords to Rune `Key::Command(c)` and text input to
  `Key::Text`.
- `cursorLeft`
- `focus { focused }`

## Snapshots

```json
{ "version": 1, "payload": { "...": "app-defined state" } }
```

- `version` is the envelope schema (`SNAPSHOT_SCHEMA = 1`). Readers refuse a
  newer schema instead of guessing; the caller can fall back to persisted
  preferences.
- The app owns `payload` and versions its own fields. In the integrated
  runtime v1 snapshot (`crates/lumon-runtime/src/snapshot.rs`) it carries the
  current role, section/tab, storefront/product view, cart, orders, search and
  draft text, theme/appearance, map prefs, favorites, recents and account
  email/role. Cloud tokens, fleet secrets, merchant drafts, in-flight checkout
  flow, image caches and updater state are rebuilt by the new runtime or
  intentionally omitted.
- **Never include secrets:** passwords, bearer tokens, invite codes/QR
  secrets, API keys or credential-manager material must stay out of snapshots.
  Session persistence currently still lives in the app store/Credential
  Manager read by the new runtime; moving it into a shell-owned vault is a
  remaining production phase. Only non-sensitive UI/domain state belongs in a
  snapshot.
- The replacement runtime receives `restore` then `start`, answers `ready`
  once content is presentable, and the shell waits for `ready` before starting
  the lens so the lens never reveals a loading screen. A pre-restore default
  frame cannot leak into the lens.

## Lifecycle

### Cold start

```text
shell                                   runtime v1
  │ spawn(stdin/stdout pipes)              │
  │── hello { protocol: 1 } ───────────────▶│
  │◀──────────────── hello { protocol: 1 } ─│
  │── resize { width, height, scale } ─────▶│
  │── start ───────────────────────────────▶│
  │◀──────────────── frame (kind 2) … ──────│  (continuous latest-frame stream)
  │── input … ─────────────────────────────▶│
```

### Update (v1 → v2, same window)

```text
shell                                   runtime v1            runtime v2
  │◀──────────── updateRequested ──────────│
  │── snapshotRequest { requestId } ───────▶│
  │◀──────────── snapshot { requestId } ────│
  │ freeze last v1 frame                    │
  │ spawn runtime v2 ───────────────────────────────────────────▶│
  │── hello ───────────────────────────────────────────────────▶│
  │◀──────────────────────────── hello ──────────────────────────│
  │── resize ──────────────────────────────────────────────────▶│
  │── restore { snapshot } ────────────────────────────────────▶│
  │── start ───────────────────────────────────────────────────▶│
  │◀──────────────────────────── frames … ──────────────────────│   v1 still on screen
  │◀──────────────────────────── ready ─────────────────────────│   content presentable
  │ start 1.7 s lens over frozen old/new frames                  │
  │ at progress ≥ 0.13 bind new frame as lens `new_tex`         │
  │ lens complete: switch live source to v2                      │
  │── quit ────────────────────────────────▶│                   │
  │◀──────────────────────────── frames … ──────────────────────│   live
```

Lens parity: the shell embeds `crates/lumon-shell/src/lens.wgsl`, extracted
verbatim from `src/transition.rs` (`TRANSITION_WGSL`), with the same
`SWAP_SECS = 1.7`, update mode `6.0`, seed `1.0`, origin `[0.13, 0.86]`,
direction `0.0` and aspect = target width/height. Before progress `0.13` the
shader's `new_tex` binding is the frozen old frame (the early frame/blackout
portion); from `0.13` on it is the new generation's frame. Unit tests assert the
embedded shader equals the app shader byte-for-byte (trimmed) and constants
match.

### Failure and rollback (target design)

- If v2 fails to spawn, handshake, restore or deliver a first frame before the
  timeout, the shell retires v2 and keeps v1 live; no lens starts.
- If v2 fails before the lens completes, v1 stays on screen; the shell aborts
  the swap.
- After commit, if v2 crashes, the shell keeps the window and can restart the
  runtime generation from the version store (or roll back to v1) in a later
  phase; the active runtime is marked healthy only after its first frame and
  handshake.
- Drain/quit are used for graceful retirement; descendants are force-killed
  after a bounded grace period so failed swaps cannot leave orphan runtimes.

## Shell-owned signed updates (manifest v2)

`crates/lumon-shell/src/updater.rs` checks `manifest-v2.json` +
`manifest-v2.sig` (Ed25519, same embedded public key as the legacy updater;
override URLs with `LUMON_SHELL_MANIFEST_URL` and disable with
`LUMON_SHELL_UPDATE_DISABLE=1`). Schema 2 adds
`files.windows-x64.runtime` next to the legacy `desktop`/`fleetNode`/`shell`
entries. The shell downloads the runtime and Fleet Node bounded by size, checks
SHA-256 against the signed manifest, verifies the byte size, stages them under
`%LOCALAPPDATA%\Lumon\runtimes\versions\<version>\lumon-runtime.exe` +
`fleet-node.exe` (override root `LUMON_RUNTIME_INSTALL_ROOT`), writes atomic
`runtimes\runtime-state.json` (`current`/`previous`/`pending`), announces
`updateAvailable`/`updateStatus`, and spawns the staged executable for the next
generation. `current` is committed only after the lens completes and older
runtime version directories are pruned. Schema 1
`manifest.json`/`manifest.sig` remain published for legacy desktop clients.
The Windows CI job builds `lumon-runtime.exe` and `lumon-shell.exe`, the tag
workflow attaches them to the release, and both manifests are signed and
hash-verified before publishing. The personal installer ships the stable
`lumon-shell.exe` + initial runtime; the 0.3.2 bridge migrates older installs
and the root launcher then forwards to the shell. Managed MSI installs keep
the desktop executable. A shell-owned session vault remains follow-up work.

## Security notes

- The spike transport relies on inherited pipe handles (no listening socket).
  A production version should also validate a per-launch token and restrict
  child process creation to signed artifacts under the install root.
- Frame and message sizes are bounded before allocation.
- Snapshots exclude secrets; logs avoid PII and credentials.
- Manifest verification remains Ed25519 + SHA-256 + byte-size over immutable
  release assets; the new runtime artifact will become an additional signed
  entry in a future manifest schema (v2).
