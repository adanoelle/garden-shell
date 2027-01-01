# Garden Shell -- Claude Code Context

## Project Overview

Garden is a composable infrastructure and desktop environment for NixOS, built
as a den namespace provider. It exports aspects via `flake.denful.garden` that
consumers (like the fern NixOS config) can import.

## Architecture

- **Den namespace**: `garden` -- exported via
  `(inputs.den.namespace "garden" true)`
- **Aspects**: palette, terminal, toolkit, daemon, ctl, tui, observability,
  shell
- **Rust crates**: garden-core, garden-daemon, garden-ctl, garden-tui,
  garden-themes
- **QML**: Quickshell desktop shell

## Directory Structure

```
garden-shell/
├── flake.nix              # flake-parts + import-tree + den
├── Cargo.toml             # Rust workspace
├── justfile               # Build recipes
├── modules/               # Auto-imported by import-tree
│   ├── dendritic.nix      # Den bootstrap
│   ├── namespace.nix      # Garden namespace creation
│   ├── systems.nix        # Supported architectures
│   ├── packages.nix       # Nix package definitions
│   ├── devshell.nix       # Dev shell
│   └── aspects/           # Den aspects (garden.*)
│       ├── palette.nix    # Foundation: color palettes
│       ├── terminal.nix   # Kitty + fish + kakoune
│       ├── toolkit.nix    # CLI tool suite
│       ├── daemon.nix     # Infrastructure daemon
│       ├── ctl.nix        # CLI control tool
│       ├── tui.nix        # Terminal UI
│       ├── observability.nix  # SSH monitoring
│       └── shell.nix      # Full desktop bundle
├── crates/                # Rust workspace members
├── _qml/                  # QML shell (underscore = not auto-imported)
└── _config/               # Config files (palettes, settings)
```

## Quick Commands

```bash
cargo build          # Build all Rust crates
cargo test           # Run tests
just check           # nix flake check
just fmt             # Format Nix + Rust
just lint            # Format + check
nix develop          # Enter dev shell
just qs-log          # Follow Quickshell logs (QML errors show here)
just qs-restart      # Kill and relaunch Quickshell
just qs-ipc toggleSettings   # Call a garden IPC method
```

## Den Patterns

- Aspects use `garden.<name>` syntax (namespaced, not `den.aspects.<name>`)
- `includes` composes aspects:
  `garden.terminal = { includes = [ garden.palette ]; ... }`
- Underscore directories (`_qml/`, `_config/`) are skipped by import-tree
- Consumer imports: `(inputs.den.namespace "garden" [ inputs.garden-shell ])`

## Safety Rules

1. **ALWAYS** run `nix flake check` before committing
2. **ALWAYS** run `cargo build` after modifying Rust code
3. **NEVER** modify Cargo.lock manually -- use `cargo update`
4. Format with `nixpkgs-fmt` and `cargo fmt` before committing

## QML Development Workflow

### How the shell runs

The QML shell is served to Quickshell via a symlink:

```
~/.config/quickshell/garden → /home/ada/src/garden-shell/_qml/
```

Quickshell reads directly from the source tree. It is started by niri
(`spawn-at-startup "quickshell" "-c" "garden"`) and runs as a daemon.

On machines where Home Manager deploys `~/.config/quickshell/garden` as a
store copy (the `garden.shell` aspect), source edits do not hot-reload.
`just qs-dev` runs an instance from `_qml/` in the foreground and restores
the deployed shell on Ctrl-C. **While it runs, niri keybinds and the
before-sleep lock are dead**: they call `qs -c garden ipc …`, which
resolves to the deployed config path, and the dev instance is keyed by
its source path. Drive it with `qs ipc -p _qml call garden …`; keep
sessions short.

### Three tiers of change

| What changed | How it takes effect |
|---|---|
| Edit an existing QML file | **Automatic.** Quickshell watches files and hot-reloads on save. |
| Add a new QML file / component | **Automatic.** Hot-reload picks up new files. Check `just qs-log` for errors. |
| Add/change a niri keybind | **Requires `nixos-rebuild switch` in fern.** Niri config is generated from `~/src/fern/modules/desktop/niri.nix`. |

### Debugging QML

**Always check `just qs-log` after making QML changes.** Quickshell runs
daemonized with stderr to `/dev/null`, so QML errors are only visible via the
built-in log system.

```bash
just qs-log              # Follow logs (Ctrl-C to stop)
just qs-log-tail 50      # Last 50 lines (non-blocking)
```

Common issues:
- **Binding loops**: QML warns `Binding loop detected for property "X"`. These
  cause infinite updates and can prevent rendering. Break the loop by guarding
  programmatic property writes (see `ColorInput._updating` pattern).
- **Silent failures**: If an IPC call returns success but nothing renders, the
  component likely has a QML error. Check the log.
- **Import errors**: New singletons must be imported
  (`import "../services"`) -- `pragma Singleton` makes them available within
  their module but they still need the import path.

### Restarting Quickshell

When hot-reload isn't enough (after adding/moving/renaming files):

```bash
just qs-restart          # Kill by cmdline match AND relaunch (niri does NOT respawn)
```

Notes learned the hard way (2026-07):

- The nixpkgs quickshell binary's process name is `.quickshell-wrapped`,
  so `pkill -x quickshell` matches nothing. `qs-restart` kills by full
  cmdline and relaunches itself.
- **Stale hot-reload state can produce runtime-only QML errors** like
  `QQmlVMEMetaObject: ... invalid context` / `ReferenceError: root is
  not defined` / `TypeError: Property 'x' ... is not a function` in
  delegate signal handlers, even though the same code is fine on a fresh
  instance. If such errors appear only at interaction time after a
  session of many hot-reloads (especially after adding new
  files/directories), do a full `just qs-restart` before debugging the
  code.
- Editing only a service singleton sometimes doesn't trigger the file
  watcher; `touch _qml/shell.qml` forces a reload.

### Fern integration

Niri keybinds and Home Manager config live in `~/src/fern`. Garden overlays are
wired in `~/src/fern/modules/desktop/niri.nix`:

```nix
"${mod}+Slash".action.spawn = [ "sh" "-c" "qs -c garden ipc call garden toggleLauncher" ];
"${mod}+Tab".action.spawn   = [ "sh" "-c" "qs -c garden ipc call garden toggleSwitcher" ];
"${mod}+Comma".action.spawn = [ "sh" "-c" "qs -c garden ipc call garden toggleSettings" ];
```

To rebuild fern with local garden-shell changes:

```bash
just switch              # In garden-shell: rebuilds fern with path override
```

**When to run from where:**
- **`just switch` in garden-shell** — when you've changed garden-shell code
  (QML, Rust, Nix aspects). Uses `--override-input` so fern sees your local
  tree instead of the flake lock.
- **`just switch` in fern** — when you've only changed fern itself (niri
  settings, user config, packages) and garden-shell hasn't changed locally.
- During active garden-shell development, almost always run from garden-shell.

After pushing garden-shell changes, update fern's lock so both work:

```bash
cd ~/src/fern && nix flake update garden-shell
```

### QML coding patterns

When writing new QML components, follow these patterns from the existing codebase:

- **Overlays**: Extend `OverlayBase` (not `PanelWindow` directly). See checklist
  below. Non-modal windows (OSD, Notifications, DesktopClock) use different
  window types — follow the first such component built, not `OverlayBase`.
- **Singletons**: Use `pragma Singleton` + `pragma ComponentBehavior: Bound`.
  Reference singletons in `shell.qml` to force instantiation.
- **IPC**: Add signal to `HookService.qml`, add method to `IpcHandler`, connect
  in the overlay via `Connections { target: HookService }`.
- **Reactivity**: When replacing an object to trigger QML change detection
  (`JSON.parse(JSON.stringify(...))`), guard against binding loops by checking
  if the value actually changed before replacing.

### Color role contract

The 13 semantic color roles live in `Theme.qml` and nowhere else.

**Single source of truth:** `Theme._applyColorMap(c)` contains the one
canonical mapping from JSON dash-case keys to QML camelCase properties.
`Theme.applyColorPreview(colors)` is the public API for live preview (used by
PaletteEditor). Never duplicate this mapping.

**Adding a new color role** requires touching exactly these three places in
`Theme.qml`:
1. New `property color` declaration
2. New entry in `colorKeyOrder`
3. New assignment in `_applyColorMap`

**PaletteEditor data flow:**
- Reads palette data from `Theme.allPaletteData` via `Connections { target: Theme }`
- Pushes live preview via `Theme.applyColorPreview(_workingColors)`
- Has no `FileView` of its own — Theme's FileView is the single watcher

### Component vocabulary

Use these shared components instead of inline implementations:

| Pattern | Component | File |
|---|---|---|
| Modal overlay | `OverlayBase` | `_qml/overlays/OverlayBase.qml` |
| Result / list row | `ResultItem` | `_qml/components/ResultItem.qml` |
| Action button | `GButton` | `_qml/components/GButton.qml` |
| Keyboard hint footer | `HintLabel` | `_qml/components/HintLabel.qml` |
| Bar text slot (hover, hit target, tooltip) | `BarSlot` | `_qml/bar/BarSlot.qml` |

**Design tokens** live in `Theme.qml` — use them instead of literals:
`fontCaption/Meta/Body/Title/Large/Heading` (11–18 px, a laptop and a
wide set chosen by `Theme.wide`; the bar asks per screen: `barFont`,
`barHeight`), `space1–4`
(4 px grid), `motionQuick/Fast/Base` (120/150/200 ms). Containers have
square corners (no `radius`); only status dots are round. Hover is a
hairline box, a flat fill means state, pressed inverts; weights are Normal and
Medium. Overlays sit on a flat 70% veil; dither is for the lock screen. Sans
(`Theme.sansFont`) for human-facing text — names, actions, labels; mono
for data and metadata — numbers, times, keys, ids, statuses. In sans
strings use `\u2022` as the separator: M PLUS 1 (a font choice) gives `·` zero width.

**Compositor state is per output.** `CompositorService.outputs[name]`
holds each output's workspaces (in index order) and its `active`
workspace; columns are in strip order with stacked tiles grouped. Bars
look up their own output (`outputState(screen.name)`) and their own
channel's bar mode (`ModeService.barModeFor`).

**Channel modes** (`channels.<name>.modes` in `settings.json`):
`full-bar` / `standard-bar` / `minimal-bar` pick the bar;
`underpainting` covers the wallpaper with a grey rendition of the same
painting (`_qml/wall/Underpainting.qml`). The consumer supplies the images
and niri's `place-within-backdrop` rule; fern does both in
`modules/desktop/wallpaper.nix`.

Import components with `import "../components"` from overlay files.

**Animation durations:** Launcher uses 150 ms; ChannelSwitcher and Settings use
200 ms. These values are **intentional per the design spec's timing hierarchy**
— do not normalise them.

### Checklist: adding a new overlay

1. Create `_qml/overlays/NewOverlay.qml` extending `OverlayBase`
   - Set `_namespace`, `contentTarget`, `slideTarget`
   - Override `_onBeforeShow()` / `_onBeforeClose()` as needed
   - Keep own `FocusScope` + `Connections { target: HookService }` + content
   - Key handling: OverlayBase provides NO keys (not even Esc). Overlays
     with a text input hang `Keys.on*` off it (Launcher's TextInput);
     overlays without one use a zero-size focus Item `forceActiveFocus()`ed
     in `_onBeforeShow()` (NotificationCenter's `keyHandler`).
2. Add signal + IPC method in `_qml/services/HookService.qml`
3. Add `NewOverlay {}` in `_qml/shell.qml`
4. Check `just qs-log` for errors after hot-reload
5. Test via `just qs-ipc toggleNewOverlay`
6. Add keybind in `~/src/fern/modules/desktop/niri.nix`
7. Add keybind in `_config/niri.kdl` (reference config)
8. `just switch` to deploy the keybind

## Integration Rules

When adding theme/config integration with a new tool:

1. **Verify the target app supports the mechanism first.** Before writing any
   integration code (include directives, source commands, IPC calls), test that
   the app actually supports it. For example, run `<app> validate` on a minimal
   config with the proposed directive.

2. **Never replace a Home Manager symlink with a mutable file.** If HM manages
   `~/.config/foo/config`, treat it as read-only. Mutable content injection
   requires the app to support `include`/`source` directives, env vars, IPC, or
   XDG override dirs.

3. **Test one thing at a time.** Validate each approach independently before
   moving on. Don't stack untested workarounds.

4. **When something doesn't work, reassess the premise.** If the first approach
   fails, stop and ask whether the feature is actually supported rather than
   trying increasingly creative workarounds. Accepting a trade-off (e.g. "this
   app's colors only change on `nixos-rebuild switch`") is better than breaking
   the config.

### Niri-specific

Niri supports `include` (25.11), with `optional=true` and `~` from 26.04. It
merges an included `layout` block property by property and watches the file.
`garden-themes` writes `~/.config/garden/themes/niri/garden.kdl` (border
colors and host-tier rules); fern includes it at the end of the generated
config, so borders follow a palette switch without a rebuild. An include with
a syntax error fails the whole config: run `niri validate` on the output after
changing the generator. Gaps, binds and everything else are still set in fern
and need a rebuild.
