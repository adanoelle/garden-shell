//! CLI entry point for the Garden theme generator.
//!
//! Reads `palettes.toml`, validates the palette data, and generates
//! theme configuration files for each registered [`ThemeGenerator`].
//!
//! # Usage
//!
//! ```text
//! garden-themes validate <path>
//! garden-themes list <path>
//! garden-themes generate --palettes <path> [--name <palette>] --output <dir>
//! garden-themes apply [--palettes <path>] [--name <palette>]
//! garden-themes sync-builtins <shipped palettes.toml>
//! ```

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use garden_core::palette::MAX_TONE;
use garden_core::{Palette, PaletteCollection};
use garden_themes::generators;
use serde::Serialize;

/// Garden theme generator — produces application configs from palettes.toml.
#[derive(Parser)]
#[command(name = "garden-themes", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Parse and validate a palettes.toml file, reporting any errors.
    Validate {
        /// Path to the palettes.toml file.
        path: PathBuf,
    },

    /// List all palette names, marking the active one.
    List {
        /// Path to the palettes.toml file.
        path: PathBuf,
    },

    /// Generate theme files for one or all palettes.
    Generate {
        /// Path to the palettes.toml file.
        #[arg(long)]
        palettes: PathBuf,

        /// Generate for a specific palette instead of the active one.
        #[arg(long)]
        name: Option<String>,

        /// Output directory for generated files.
        #[arg(long)]
        output: PathBuf,
    },

    /// Generate themes into ~/.config/garden/themes/ for live use.
    Apply {
        /// Path to the palettes.toml file.
        /// Defaults to $XDG_CONFIG_HOME/garden/palettes.toml.
        #[arg(long)]
        palettes: Option<PathBuf>,

        /// Use a specific palette instead of the active one.
        /// Also updates the `active` field in palettes.toml.
        #[arg(long)]
        name: Option<String>,

        /// Dim the palette by this many steps (0 = as written).
        /// Also updates the `tone` field in palettes.toml, where it
        /// stays when the palette is switched. Dark palettes are not
        /// affected.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=i64::from(MAX_TONE)))]
        tone: Option<u8>,
    },

    /// Add built-in palettes from a shipped palettes.toml that the
    /// user's ~/.config/garden/palettes.toml does not have yet.
    SyncBuiltins {
        /// Path to the shipped palettes.toml.
        shipped: PathBuf,
    },
}

/// Manifest written to `.manifest.json` after a successful `apply`.
#[derive(Debug, Serialize)]
struct Manifest {
    palette: String,
    generated_at: String,
    generator_version: String,
    files: Vec<String>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Cmd::Validate { path } => cmd_validate(&path),
        Cmd::List { path } => cmd_list(&path),
        Cmd::Generate {
            palettes,
            name,
            output,
        } => cmd_generate(&palettes, name.as_deref(), &output),
        Cmd::Apply {
            palettes,
            name,
            tone,
        } => cmd_apply(palettes.as_deref(), name.as_deref(), tone),
        Cmd::SyncBuiltins { shipped } => cmd_sync_builtins(&shipped),
    }
}

// ── Helpers ──────────────────────────────────────────────────────────

/// Writes `content` to `dest` atomically: writes to a `.tmp` sibling
/// first, then renames over the destination. A crash mid-write can
/// never leave a partially-written file at `dest`, which matters both
/// for `palettes.toml` (source of truth) and for `palettes.json`
/// (watched by QML via `FileView { watchChanges: true }`).
fn write_atomic(dest: &Path, content: &str) -> Result<()> {
    let tmp = dest.with_extension(match dest.extension() {
        Some(ext) => format!("{}.tmp", ext.to_string_lossy()),
        None => "tmp".to_string(),
    });
    fs::write(&tmp, content).with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, dest)
        .with_context(|| format!("failed to rename {} → {}", tmp.display(), dest.display()))?;
    Ok(())
}

/// Loads and validates a palette collection from a TOML file.
fn load_palettes(path: &Path) -> Result<PaletteCollection> {
    let col = PaletteCollection::from_file(path)
        .map_err(|e| anyhow::anyhow!(e))
        .context("failed to load palettes")?;

    col.validate()
        .map_err(|errors| anyhow::anyhow!("validation failed:\n  {}", errors.join("\n  ")))?;

    Ok(col)
}

// ── Commands ─────────────────────────────────────────────────────────

/// Parses and validates a `palettes.toml` file, printing diagnostics.
fn cmd_validate(path: &Path) -> Result<()> {
    let col = PaletteCollection::from_file(path)
        .map_err(|e| anyhow::anyhow!(e))
        .context("failed to load palettes")?;

    match col.validate() {
        Ok(()) => {
            println!(
                "ok: {} palette(s), active = \"{}\"",
                col.palettes.len(),
                col.active
            );
            Ok(())
        }
        Err(errors) => {
            for err in &errors {
                eprintln!("error: {err}");
            }
            bail!("{} validation error(s)", errors.len());
        }
    }
}

/// Lists all palettes with their icon, name, and subtitle.
fn cmd_list(path: &Path) -> Result<()> {
    let col = PaletteCollection::from_file(path)
        .map_err(|e| anyhow::anyhow!(e))
        .context("failed to load palettes")?;

    for (key, palette) in &col.palettes {
        let marker = if *key == col.active { " (active)" } else { "" };
        println!(
            "  {} {} — {}{}",
            palette.icon, palette.name, palette.subtitle, marker
        );
    }
    Ok(())
}

/// Generates theme files for the selected (or active) palette.
fn cmd_generate(palettes_path: &Path, name: Option<&str>, output: &Path) -> Result<()> {
    let col = load_palettes(palettes_path)?;

    let palette_name = name.unwrap_or(&col.active);
    let palette = col
        .palettes
        .get(palette_name)
        .with_context(|| format!("palette '{palette_name}' not found"))?;

    let written = write_themes(&palette.toned(col.tone), output)?;
    write_palette_cache(&col, output)?;

    println!(
        "generated {} file(s) for palette \"{}\"",
        written.len(),
        palette_name
    );
    Ok(())
}

/// Generates themes into `$XDG_CONFIG_HOME/garden/themes/` for live use.
fn cmd_apply(palettes_path: Option<&Path>, name: Option<&str>, tone: Option<u8>) -> Result<()> {
    let config_home = xdg_config_home()?;
    let garden_dir = config_home.join("garden");

    let palettes_file = match palettes_path {
        Some(p) => p.to_path_buf(),
        None => garden_dir.join("palettes.toml"),
    };

    let mut col = load_palettes(&palettes_file)?;

    // --name and --tone are remembered: write them back if they change
    // anything.
    let mut changed = false;
    if let Some(n) = name {
        if !col.palettes.contains_key(n) {
            bail!("palette '{n}' not found");
        }
        if col.active != n {
            col.active = n.to_string();
            changed = true;
            println!("  active palette → \"{n}\"");
        }
    }
    if let Some(t) = tone {
        if col.tone != t {
            col.tone = t;
            changed = true;
            println!("  tone → {t}");
        }
    }
    if changed {
        let toml_out = col
            .to_toml_pretty()
            .map_err(|e| anyhow::anyhow!(e))
            .context("failed to serialize palettes")?;
        write_atomic(&palettes_file, &format!("{toml_out}\n"))?;
    }
    let palette_name = col.active.clone();

    let palette = col
        .palettes
        .get(&palette_name)
        .with_context(|| format!("palette '{palette_name}' not found"))?
        .toned(col.tone);
    let palette = &palette;

    let themes_dir = garden_dir.join("themes");

    // Detect and warn about stale Nix store symlinks before writing.
    clean_stale_symlinks(&themes_dir)?;

    let written = write_themes(palette, &themes_dir)?;
    write_palette_cache(&col, &themes_dir)?;

    // Write manifest.
    let mut manifest_files: Vec<String> = written
        .iter()
        .filter_map(|p| p.strip_prefix(&themes_dir).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    manifest_files.push("palettes.json".to_string());

    let manifest = Manifest {
        palette: palette_name.clone(),
        generated_at: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        generator_version: env!("CARGO_PKG_VERSION").to_string(),
        files: manifest_files,
    };

    let manifest_path = themes_dir.join(".manifest.json");
    let manifest_json =
        serde_json::to_string_pretty(&manifest).context("failed to serialize manifest")?;
    write_atomic(&manifest_path, &format!("{manifest_json}\n"))?;
    println!("  wrote {}", manifest_path.display());

    println!(
        "applied {} file(s) for palette \"{}\"",
        written.len(),
        palette_name
    );

    // Reload running applications.
    reload_kitty(&themes_dir);
    reload_fish(&themes_dir);
    reload_kakoune(&themes_dir);
    reload_helix(&themes_dir);
    reload_ghostty(&themes_dir);
    set_color_scheme(palette.is_dark());
    reload_niri();

    Ok(())
}

/// Adds built-in palettes the user's `palettes.toml` is missing.
///
/// The user's file is seeded once and then mutable, so palettes added
/// in a later release would otherwise never reach an existing
/// installation. Existing palettes and the active selection are left
/// alone. The JSON cache the shell reads is refreshed when themes have
/// been applied before, so new palettes show up in the switcher.
fn cmd_sync_builtins(shipped_path: &Path) -> Result<()> {
    let garden_dir = xdg_config_home()?.join("garden");
    let palettes_file = garden_dir.join("palettes.toml");

    let shipped = load_palettes(shipped_path)?;
    let mut col = load_palettes(&palettes_file)?;

    let added = col.add_missing_builtins(&shipped);
    if added.is_empty() {
        return Ok(());
    }

    let toml_out = col
        .to_toml_pretty()
        .map_err(|e| anyhow::anyhow!(e))
        .context("failed to serialize palettes")?;
    write_atomic(&palettes_file, &format!("{toml_out}\n"))?;

    let themes_dir = garden_dir.join("themes");
    if themes_dir.join("palettes.json").exists() {
        write_palette_cache(&col, &themes_dir)?;
    }

    println!("added built-in palette(s): {}", added.join(", "));
    Ok(())
}

// ── Theme writing ───────────────────────────────────────────────────

/// Writes the full palette collection as JSON to `{output_root}/palettes.json`.
///
/// This cache allows QML (which has `JSON.parse()` but no TOML parser)
/// to read palette data via `FileView { watchChanges: true }`. The file
/// is regenerated on every `generate` and `apply` invocation.
///
/// Besides the collection it carries `applied`: the active palette's
/// colours at the current tone, which is what the shell draws with.
/// `palettes` stays as written, for the palette editor.
fn write_palette_cache(col: &PaletteCollection, output_root: &Path) -> Result<()> {
    fs::create_dir_all(output_root)
        .with_context(|| format!("failed to create directory {}", output_root.display()))?;

    let mut cache = serde_json::to_value(col).context("failed to serialize palette cache")?;
    cache["tone"] = col.tone.into();
    if let Some(applied) = col.active_toned() {
        cache["applied"] =
            serde_json::to_value(applied.colors).context("failed to serialize applied colours")?;
    }
    let json = serde_json::to_string_pretty(&cache).context("failed to serialize palette cache")?;
    let dest = output_root.join("palettes.json");
    write_atomic(&dest, &format!("{json}\n"))?;

    println!("  wrote {}", dest.display());
    Ok(())
}

/// Generates theme files for all registered generators, writing them
/// under `output_root`. Returns the list of files written.
fn write_themes(palette: &Palette, output_root: &Path) -> Result<Vec<PathBuf>> {
    let generators = generators::all();
    let mut written = Vec::with_capacity(generators.len());

    for gen in &generators {
        let content = gen.generate(palette);
        let dest = output_root.join(gen.relative_path());

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }

        write_atomic(&dest, &content)?;

        println!("  wrote {}", dest.display());
        written.push(dest);
    }

    Ok(written)
}

/// Resolves `$XDG_CONFIG_HOME`, falling back to `$HOME/.config`.
fn xdg_config_home() -> Result<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Ok(PathBuf::from(xdg));
        }
    }
    let home = std::env::var("HOME").context("neither $XDG_CONFIG_HOME nor $HOME is set")?;
    Ok(PathBuf::from(home).join(".config"))
}

// ── Stale symlink cleanup ───────────────────────────────────────────

/// Removes stale symlinks in `themes_dir` that point into `/nix/store/`,
/// warning the user about each one. Non-symlink files and valid symlinks
/// are left untouched.
fn clean_stale_symlinks(themes_dir: &Path) -> Result<()> {
    if !themes_dir.exists() {
        return Ok(());
    }

    // Walk one level of subdirectories (e.g. themes/kitty/, themes/kak/).
    for entry in fs::read_dir(themes_dir).context("failed to read themes directory")? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            clean_stale_symlinks_in(&path)?;
        } else {
            check_and_remove_stale_symlink(&path)?;
        }
    }
    Ok(())
}

fn clean_stale_symlinks_in(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        check_and_remove_stale_symlink(&entry.path())?;
    }
    Ok(())
}

fn check_and_remove_stale_symlink(path: &Path) -> Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return Ok(()),
    };

    if !meta.is_symlink() {
        return Ok(());
    }

    if let Ok(target) = fs::read_link(path) {
        if target.to_string_lossy().starts_with("/nix/store/") {
            eprintln!(
                "  warning: removing stale Nix store symlink {}",
                path.display()
            );
            fs::remove_file(path)
                .with_context(|| format!("failed to remove symlink {}", path.display()))?;
        }
    }
    Ok(())
}

// ── Application reloads ─────────────────────────────────────────────

/// Tells running kitty instances to pick up the new theme.
///
/// Two-pronged approach:
/// 1. `kitty @ set-colors --all` for the current instance (immediate,
///    updates in-memory colors without config reload).
/// 2. `pkill -USR1 kitty` to signal ALL kitty processes to reload
///    their config. This picks up the new theme via the `include`
///    directive in kitty.conf — which must point to the mutable
///    themes directory, not the Nix store.
fn reload_kitty(themes_dir: &Path) {
    let theme_file = themes_dir.join("kitty/garden-theme.conf");
    if !theme_file.exists() {
        return;
    }

    // Immediate update for the current kitty instance (if run from inside kitty).
    let mut args = vec!["@".to_string()];
    if let Ok(socket) = std::env::var("KITTY_LISTEN_ON") {
        if !socket.is_empty() {
            args.push("--to".to_string());
            args.push(socket);
        }
    }
    args.extend([
        "set-colors".to_string(),
        "--all".to_string(),
        "--configured".to_string(),
        theme_file.to_string_lossy().into_owned(),
    ]);

    // Best-effort: only works when run from inside a kitty instance with
    // remote control enabled, so a failure here alone is not warned about —
    // the SIGUSR1 below is the reload path that must succeed.
    let _ = Command::new("kitty")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    // Signal all kitty processes to reload config (picks up new include).
    match Command::new("pkill")
        .args(["-USR1", "kitty"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => println!("  reloaded kitty"),
        // pkill exits 1 when no process matched — kitty simply isn't running.
        Ok(s) if s.code() == Some(1) => {}
        Ok(s) => eprintln!("  warning: kitty reload failed: pkill exited with {s}"),
        Err(e) => eprintln!("  warning: kitty reload failed: could not run pkill: {e}"),
    }
}

/// Sources the fish theme file to update universal variables.
///
/// Uses `fish -c 'source $argv[1]' <file>` which sets universal
/// variables that propagate to all running fish sessions immediately.
/// The path is passed as an argument, never interpolated into the
/// command string, so it needs no escaping.
fn reload_fish(themes_dir: &Path) {
    let theme_file = themes_dir.join("fish/garden-theme.fish");
    if !theme_file.exists() {
        return;
    }

    match Command::new("fish")
        .args(["-c", "source $argv[1]"])
        .arg(&theme_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => println!("  reloaded fish"),
        Ok(s) => eprintln!("  warning: fish reload failed: fish exited with {s}"),
        Err(e) => eprintln!("  warning: fish reload failed: could not run fish: {e}"),
    }
}

/// Sends the theme to all running kakoune sessions.
///
/// Iterates kakoune sessions via `kak -l` and pipes the theme file
/// to each one via `kak -p <session>`.
fn reload_kakoune(themes_dir: &Path) {
    let theme_file = themes_dir.join("kak/garden.kak");
    if !theme_file.exists() {
        return;
    }

    // The path is sent inside a kakoune single-quoted string (where only
    // `'` needs doubling), wrapped in a `%{ }` block. A brace in the path
    // would unbalance the outer block, so bail out on that (pathological)
    // case rather than send a corrupt command.
    let path_str = theme_file.display().to_string();
    if path_str.contains('{') || path_str.contains('}') || path_str.contains('\n') {
        eprintln!("  warning: kakoune reload skipped: theme path contains braces or newline");
        return;
    }
    let quoted = path_str.replace('\'', "''");

    let sessions = match Command::new("kak").arg("-l").output() {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            eprintln!(
                "  warning: kakoune reload failed: `kak -l` exited with {}",
                output.status
            );
            return;
        }
        Err(e) => {
            eprintln!("  warning: kakoune reload failed: could not run kak: {e}");
            return;
        }
    };

    let session_list = String::from_utf8_lossy(&sessions.stdout);
    let mut reloaded = 0;

    for session in session_list.lines() {
        let session = session.trim();
        if session.is_empty() {
            continue;
        }

        let status = Command::new("kak")
            .args(["-p", session])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut child| {
                if let Some(ref mut stdin) = child.stdin {
                    let _ = writeln!(stdin, "try %{{ source '{quoted}' }}");
                }
                child.wait()
            });

        match status {
            Ok(s) if s.success() => reloaded += 1,
            Ok(s) => eprintln!(
                "  warning: kakoune session '{session}' reload failed: kak exited with {s}"
            ),
            Err(e) => {
                eprintln!("  warning: kakoune session '{session}' reload failed: {e}")
            }
        }
    }

    if reloaded > 0 {
        println!("  reloaded {reloaded} kakoune session(s)");
    }
}

/// Sends `signal` to every process whose name is exactly one of `names`.
///
/// Exact matching (`pkill -x`) matters: the default action of SIGUSR1
/// and SIGUSR2 is to terminate, so a loose pattern could kill an
/// unrelated process that merely contains the name.
fn signal_processes(app: &str, signal: &str, names: &[&str]) {
    let mut reloaded = false;
    for name in names {
        match Command::new("pkill")
            .args([signal, "-x", name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(s) if s.success() => reloaded = true,
            // pkill exits 1 when no process matched — the app isn't running.
            Ok(s) if s.code() == Some(1) => {}
            Ok(s) => eprintln!("  warning: {app} reload failed: pkill exited with {s}"),
            Err(e) => eprintln!("  warning: {app} reload failed: could not run pkill: {e}"),
        }
    }
    if reloaded {
        println!("  reloaded {app}");
    }
}

/// Tells running Helix editors to reload their config, which re-reads
/// the theme file (Helix handles SIGUSR1 like `:config-reload`).
///
/// `.hx-wrapped` is the process name under nixpkgs' wrapper.
fn reload_helix(themes_dir: &Path) {
    if themes_dir.join("helix/garden.toml").exists() {
        signal_processes("helix", "-USR1", &["hx", ".hx-wrapped"]);
    }
}

/// Tells running Ghostty instances to reload their config (SIGUSR2),
/// picking up the theme through the `config-file` include.
///
/// `.ghostty-wrappe` is nixpkgs' `.ghostty-wrapped`, cut to the
/// kernel's 15-character process name.
fn reload_ghostty(themes_dir: &Path) {
    if themes_dir.join("ghostty/garden-theme").exists() {
        signal_processes("ghostty", "-USR2", &["ghostty", ".ghostty-wrappe"]);
    }
}

/// Sets the desktop's dark or light preference to match the palette.
///
/// GTK and libadwaita applications, and anything that asks the
/// settings portal, choose their dark or light variant from the
/// `org.gnome.desktop.interface color-scheme` key. The generated
/// `gtk/garden-colors.css` recolours them, but only this key tells
/// them which variant to start from.
///
/// A machine without `dconf` is left alone, without a warning.
fn set_color_scheme(dark: bool) {
    let value = if dark {
        "'prefer-dark'"
    } else {
        "'prefer-light'"
    };
    match Command::new("dconf")
        .args(["write", "/org/gnome/desktop/interface/color-scheme", value])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => println!("  set color scheme to {value}"),
        Ok(s) => eprintln!("  warning: could not set color scheme: dconf exited with {s}"),
        // dconf is not installed: nothing here follows the key.
        Err(_) => {}
    }
}

/// Triggers a smooth screen transition in niri.
///
/// Niri (as of 25.05) does **not** support include directives or
/// runtime color IPC — border/background colors are set at Nix eval
/// time via `programs.niri.settings` and only change on
/// `nixos-rebuild switch`. This transition is purely cosmetic: it
/// signals the palette-switch moment so the user sees a brief fade
/// even though niri's own colors remain unchanged until the next
/// rebuild.
fn reload_niri() {
    // Check if niri is running by attempting the IPC command.
    let status = Command::new("niri")
        .args(["msg", "action", "do-screen-transition"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if matches!(status, Ok(s) if s.success()) {
        println!("  triggered niri screen transition");
    }
}
