//! Palette type system for the Garden color theme pipeline.
//!
//! This module provides the core data model for Garden's 13-role semantic
//! color system. Every palette defines exactly 13 [`ColorRole`] entries,
//! and the [`PaletteCollection`] type represents the full `palettes.toml`
//! file including the active palette selection.
//!
//! # Design
//!
//! Garden uses a fixed set of semantic color roles rather than raw ANSI
//! slots. This gives theme generators a consistent vocabulary to map
//! from — each generator decides how the 13 roles translate to its
//! target format (ANSI-16, fish syntax colors, editor scopes, etc.).
//!
//! The 13 roles are grouped into four categories:
//!
//! | Category   | Roles                                         | Purpose                |
//! |-----------|-----------------------------------------------|------------------------|
//! | Surfaces  | `base-deep`, `base`, `base-raised`, `base-hl` | Background layers      |
//! | Borders   | `border-sub`, `border`                        | Dividers and frames    |
//! | Text      | `text-4` … `text-1`                           | Dim → bright hierarchy |
//! | Semantic  | `accent`, `urgent`, `ok`                      | Meaning-bearing color  |
//!
//! # Built-in palettes
//!
//! Garden ships with nine palettes inspired by Japanese craft traditions,
//! and two built from a painter's working palette:
//!
//! | Name      | Icon | Character                              |
//! |-----------|------|----------------------------------------|
//! | fuji      | ◕    | Dark — brinjal × peignoir cream        |
//! | ishi      | ◌    | Light — purbeck stone × warm charcoal  |
//! | kinu      | ○    | Light — raw silk × dark walnut         |
//! | mokume    | ◐    | Dark — hague blue × warm cream         |
//! | shitanuri | ◔    | Dark — raw umber × terre verte         |
//! | sugi      | ◒    | Dark — studio green × warm sand        |
//! | sumi      | ●    | Neutral — charcoal ink × amber         |
//! | tsuchi    | ◓    | Dark — london clay × parchment         |
//! | yoru      | ◑    | Night — no blue light × amber          |
//! | nocturne  | ◎    | Dark — Whistler: thames grey × moon gold |
//! | tenebroso | ◉    | Dark — Caravaggio: bone black × ochre × crimson |
//! | poesia    | ◆    | Dark — Titian: ultramarine × crimson lake × gold |
//! | impasto   | ◈    | Dark — Rembrandt: umber × lamp gold |
//! | brabant   | ◇    | Light — Bruegel: sea green × furrow ochre × madder |
//! | lampshade | ◍    | Dark — Sargent's dinner table: crimson dusk × lamp orange |
//! | lantern   | ◖    | Dark — Sargent's lanterns: garden dusk × lantern peach |
//! | chiaro    | ◗    | Dark — early Caravaggio: olive ground × straw × wine |
//! | tempel    | ◬    | Light — af Klint: lilac ground × yolk yellow × vermilion |
//! | giuditta  | ◘    | Dark — Gentileschi: bitumen × gown gold × lapis |
//! | berceau   | ◠    | Light — Morisot: muslin white × jacket blue × rose |
//! | barque    | ◡    | Dark — Cassatt: prussian water × boat chartreuse × rose |
//! | chambre   | ◩    | Dark — Valadon: bedspread blue × peach × stripe green |
//! | paille    | ◚    | Light — Vigée Le Brun: sky grey × dress rose × cornflower |
//!
//! # Pipeline
//!
//! ```text
//! palettes.toml
//!     → PaletteCollection::from_file()
//!     → .validate()
//!     → .active_palette()
//!     → ThemeGenerator::generate(&palette)
//!     → kitty.conf, garden-theme.fish, garden.kak, …
//! ```
//!
//! # Examples
//!
//! Loading and validating palettes:
//!
//! ```no_run
//! use garden_core::palette::{PaletteCollection, ColorRole};
//! use std::path::Path;
//!
//! let col = PaletteCollection::from_file(Path::new("palettes.toml")).unwrap();
//! col.validate().unwrap();
//!
//! let palette = col.active_palette().unwrap();
//! println!("{} {} — {}", palette.icon, palette.name, palette.subtitle);
//!
//! // Access individual colors by role.
//! let bg = palette.color(ColorRole::Base).unwrap();
//! let fg = palette.color(ColorRole::Text1).unwrap();
//! println!("bg={bg}  fg={fg}");
//! ```
//!
//! Iterating over all roles:
//!
//! ```no_run
//! use garden_core::palette::{PaletteCollection, ColorRole};
//!
//! # let toml_str = "active = \"x\"\n[palettes]";
//! # let col: PaletteCollection = toml::from_str(toml_str).unwrap();
//! let palette = col.active_palette().unwrap();
//! for role in ColorRole::ALL {
//!     if let Some(hex) = palette.color(*role) {
//!         println!("{role}: {hex}");
//!     }
//! }
//! ```

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

// ── HexColor ──────────────────────────────────────────────────────────

/// A validated CSS-style hex color in `#rrggbb` format.
///
/// Values are normalized to lowercase on construction. The inner string
/// is guaranteed to be exactly 7 ASCII characters: `#` followed by six
/// hex digits.
///
/// # Examples
///
/// ```
/// use garden_core::palette::HexColor;
///
/// let color = HexColor::new("#C4796B").unwrap();
/// assert_eq!(color.as_str(), "#c4796b");
/// assert_eq!(color.r(), 0xc4);
/// assert_eq!(color.bare(), "c4796b");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HexColor(String);

impl HexColor {
    /// Creates a new [`HexColor`] from a `#rrggbb` string.
    ///
    /// The input is trimmed and normalized to lowercase. It must be
    /// exactly 7 characters long, start with `#`, and contain only
    /// ASCII hex digits after the `#`.
    ///
    /// # Errors
    ///
    /// Returns a descriptive error string if the input is malformed:
    /// wrong length, missing `#` prefix, or non-hex characters.
    ///
    /// # Examples
    ///
    /// ```
    /// use garden_core::palette::HexColor;
    ///
    /// assert!(HexColor::new("#c4796b").is_ok());
    /// assert!(HexColor::new("c4796b").is_err());   // missing #
    /// assert!(HexColor::new("#zzzzzz").is_err());   // non-hex
    /// ```
    pub fn new(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if s.len() != 7 {
            return Err(format!("expected 7 chars (#rrggbb), got {}: {s}", s.len()));
        }
        if !s.starts_with('#') {
            return Err(format!("must start with '#': {s}"));
        }
        if !s[1..].chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("invalid hex digits: {s}"));
        }
        Ok(Self(s.to_ascii_lowercase()))
    }

    /// Returns the full `#rrggbb` string, including the leading `#`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the hex digits without the leading `#`.
    ///
    /// Useful for config formats that expect bare hex values (e.g. some
    /// terminal emulators).
    pub fn bare(&self) -> &str {
        &self.0[1..]
    }

    /// Returns the red channel as a `u8` (0–255).
    pub fn r(&self) -> u8 {
        u8::from_str_radix(&self.0[1..3], 16).unwrap()
    }

    /// Returns the green channel as a `u8` (0–255).
    pub fn g(&self) -> u8 {
        u8::from_str_radix(&self.0[3..5], 16).unwrap()
    }

    /// Returns the blue channel as a `u8` (0–255).
    pub fn b(&self) -> u8 {
        u8::from_str_radix(&self.0[5..7], 16).unwrap()
    }

    /// Returns the WCAG relative luminance, from 0.0 (black) to 1.0
    /// (white).
    ///
    /// # Examples
    ///
    /// ```
    /// use garden_core::palette::HexColor;
    ///
    /// assert_eq!(HexColor::new("#000000").unwrap().luminance(), 0.0);
    /// assert!(HexColor::new("#ffffff").unwrap().luminance() > 0.99);
    /// ```
    pub fn luminance(&self) -> f64 {
        0.2126 * srgb_to_linear(self.r())
            + 0.7152 * srgb_to_linear(self.g())
            + 0.0722 * srgb_to_linear(self.b())
    }

    /// Returns the WCAG contrast ratio against `other`, from 1.0 (the
    /// same luminance) to 21.0 (black on white).
    pub fn contrast(&self, other: &HexColor) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Returns the colour in OKLab: lightness `L` from 0.0 (black) to
    /// 1.0 (white), then the green–red axis `a` and blue–yellow axis `b`.
    ///
    /// Equal steps of `L` look like equal steps of lightness, which is
    /// what [`Palette::toned`] needs and sRGB values do not give.
    pub fn to_oklab(&self) -> [f64; 3] {
        let [r, g, b] = [self.r(), self.g(), self.b()].map(srgb_to_linear);
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        [
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        ]
    }

    /// Builds a colour from OKLab, clipping to what sRGB can show.
    pub fn from_oklab([lightness, a, b]: [f64; 3]) -> Self {
        let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (lightness - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (lightness - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        let [r, g, b] = [
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
        ]
        .map(linear_to_srgb);
        Self(format!("#{r:02x}{g:02x}{b:02x}"))
    }
}

/// One sRGB channel, 0–255, as linear light from 0.0 to 1.0.
fn srgb_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light as one sRGB channel, clipped to 0–255.
fn linear_to_srgb(linear: f64) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let encoded = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

impl TryFrom<String> for HexColor {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        HexColor::new(&s)
    }
}

impl From<HexColor> for String {
    fn from(c: HexColor) -> String {
        c.0
    }
}

impl fmt::Display for HexColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// ── ColorRole ─────────────────────────────────────────────────────────

/// One of 13 semantic color roles that every Garden palette must define.
///
/// The roles are organized into four groups:
///
/// | Group      | Roles                                         |
/// |------------|-----------------------------------------------|
/// | Surfaces   | `BaseDeep`, `Base`, `BaseRaised`, `BaseHl`    |
/// | Borders    | `BorderSub`, `Border`                         |
/// | Text       | `Text4`, `Text3`, `Text2`, `Text1`            |
/// | Semantic   | `Accent`, `Urgent`, `Ok`                      |
///
/// Variants serialize to kebab-case via `#[serde(rename)]` to match the
/// keys in `palettes.toml` (e.g. `BaseDeep` ↔ `"base-deep"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ColorRole {
    /// Deepest background surface — used for recessed areas and gutters.
    #[serde(rename = "base-deep")]
    BaseDeep,

    /// Primary background surface — the default canvas color.
    #[serde(rename = "base")]
    Base,

    /// Raised surface — cards, floating panels, and elevated elements.
    #[serde(rename = "base-raised")]
    BaseRaised,

    /// Highlighted surface — selection backgrounds and hover states.
    #[serde(rename = "base-hl")]
    BaseHl,

    /// Subtle border — separators and low-emphasis dividers.
    #[serde(rename = "border-sub")]
    BorderSub,

    /// Primary border — window frames and prominent dividers.
    #[serde(rename = "border")]
    Border,

    /// Faintest text — disabled labels, ghost suggestions, comments.
    #[serde(rename = "text-4")]
    Text4,

    /// Muted text — secondary labels, placeholders, keywords.
    #[serde(rename = "text-3")]
    Text3,

    /// Secondary text — body copy, parameters, default terminal text.
    #[serde(rename = "text-2")]
    Text2,

    /// Primary text — headings, commands, high-emphasis content.
    #[serde(rename = "text-1")]
    Text1,

    /// Accent — quoted strings, links, active indicators.
    #[serde(rename = "accent")]
    Accent,

    /// Urgent — errors, destructive actions, critical alerts.
    #[serde(rename = "urgent")]
    Urgent,

    /// Ok — success states, confirmations, healthy indicators.
    #[serde(rename = "ok")]
    Ok,
}

impl ColorRole {
    /// All 13 color roles in canonical order (surfaces → borders → text → semantic).
    pub const ALL: &[ColorRole] = &[
        Self::BaseDeep,
        Self::Base,
        Self::BaseRaised,
        Self::BaseHl,
        Self::BorderSub,
        Self::Border,
        Self::Text4,
        Self::Text3,
        Self::Text2,
        Self::Text1,
        Self::Accent,
        Self::Urgent,
        Self::Ok,
    ];

    /// Returns the kebab-case string representation (e.g. `"base-deep"`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BaseDeep => "base-deep",
            Self::Base => "base",
            Self::BaseRaised => "base-raised",
            Self::BaseHl => "base-hl",
            Self::BorderSub => "border-sub",
            Self::Border => "border",
            Self::Text4 => "text-4",
            Self::Text3 => "text-3",
            Self::Text2 => "text-2",
            Self::Text1 => "text-1",
            Self::Accent => "accent",
            Self::Urgent => "urgent",
            Self::Ok => "ok",
        }
    }
}

impl fmt::Display for ColorRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// ── Palette ───────────────────────────────────────────────────────────

/// A single named palette containing all 13 semantic color roles.
///
/// Built-in palettes (mokume, sumi, kinu, yoru) have `builtin: true`.
/// User-created palettes may set `forked_from` to reference the palette
/// they were derived from.
///
/// # Validation
///
/// Use [`Palette::validate`] to ensure all 13 [`ColorRole`] entries are
/// present. Deserialization alone does not enforce completeness — a
/// palette with missing roles will parse successfully but fail
/// validation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Palette {
    /// Display name of the palette (e.g. `"mokume"`).
    pub name: String,

    /// Short description (e.g. `"dark -- hague blue x warm cream"`).
    pub subtitle: String,

    /// Single-character icon for UI display (e.g. `"◐"`).
    pub icon: String,

    /// Whether this palette ships with Garden and cannot be deleted.
    pub builtin: bool,

    /// If this palette was created by forking another, the parent's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forked_from: Option<String>,

    /// The 13 semantic color definitions.
    pub colors: BTreeMap<ColorRole, HexColor>,
}

impl Palette {
    /// Validates that all 13 [`ColorRole`] entries are present.
    ///
    /// # Errors
    ///
    /// Returns a list of missing role names if any are absent.
    ///
    /// # Examples
    ///
    /// ```
    /// use garden_core::palette::{Palette, ColorRole, HexColor};
    /// use std::collections::BTreeMap;
    ///
    /// let palette = Palette {
    ///     name: "empty".into(),
    ///     subtitle: String::new(),
    ///     icon: String::new(),
    ///     builtin: false,
    ///     forked_from: None,
    ///     colors: BTreeMap::new(),
    /// };
    /// let err = palette.validate().unwrap_err();
    /// assert_eq!(err.len(), 13); // all roles missing
    /// ```
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let missing: Vec<String> = ColorRole::ALL
            .iter()
            .filter(|r| !self.colors.contains_key(r))
            .map(|r| r.to_string())
            .collect();

        if missing.is_empty() {
            std::result::Result::Ok(())
        } else {
            Err(missing)
        }
    }

    /// Looks up the [`HexColor`] for a given [`ColorRole`].
    ///
    /// Returns `None` if the role is not present (which would indicate
    /// an invalid palette — see [`Palette::validate`]).
    pub fn color(&self, role: ColorRole) -> Option<&HexColor> {
        self.colors.get(&role)
    }

    /// Whether this is a dark palette: its background is darker than
    /// its primary text.
    ///
    /// Generators for applications with separate dark and light modes
    /// (GTK, for one) use this to pick the mode. A palette missing
    /// either role counts as dark.
    pub fn is_dark(&self) -> bool {
        match (self.color(ColorRole::Base), self.color(ColorRole::Text1)) {
            (Some(base), Some(text)) => base.luminance() < text.luminance(),
            _ => true,
        }
    }

    /// Returns this palette at a dimmer tone: the same hues on a less
    /// bright ground, like toned paper in place of a white sheet.
    ///
    /// `tone` runs from 0 (the palette as written) to [`MAX_TONE`];
    /// larger values are treated as [`MAX_TONE`]. Each step lowers the
    /// surfaces and borders by [`TONE_STEP`] of OKLab lightness and adds
    /// a little chroma so the ground does not turn grey. Text and the
    /// three signal colours are then darkened until each keeps at least
    /// [`TONE_CONTRAST_KEPT`] of the contrast it had against `base`, or
    /// reaches [`TONE_INK_FLOOR`], below which ink would lose its hue.
    ///
    /// A dark palette is returned unchanged. Its ground is dim already,
    /// and lifting it would do the opposite of what tone is for.
    pub fn toned(&self, tone: u8) -> Palette {
        let tone = tone.min(MAX_TONE);
        let (Some(base), false) = (self.color(ColorRole::Base), self.is_dark()) else {
            return self.clone();
        };
        if tone == 0 {
            return self.clone();
        }

        let steps = f64::from(tone);
        let chroma = 1.0 + TONE_CHROMA_GAIN * steps;
        let lower = |color: &HexColor| {
            let [l, a, b] = color.to_oklab();
            HexColor::from_oklab([l - TONE_STEP * steps, a * chroma, b * chroma])
        };
        let toned_base = lower(base);

        let mut toned = self.clone();
        for (role, color) in &self.colors {
            let new = match role {
                ColorRole::BaseDeep
                | ColorRole::Base
                | ColorRole::BaseRaised
                | ColorRole::BaseHl
                | ColorRole::BorderSub
                | ColorRole::Border => lower(color),
                ColorRole::Text1
                | ColorRole::Text2
                | ColorRole::Text3
                | ColorRole::Text4
                | ColorRole::Accent
                | ColorRole::Urgent
                | ColorRole::Ok => {
                    let wanted = color.contrast(base) * TONE_CONTRAST_KEPT;
                    let [mut l, a, b] = color.to_oklab();
                    let mut darker = color.clone();
                    while darker.contrast(&toned_base) < wanted && l > TONE_INK_FLOOR {
                        l -= 0.004;
                        darker = HexColor::from_oklab([l, a, b]);
                    }
                    darker
                }
            };
            toned.colors.insert(*role, new);
        }
        toned
    }
}

/// The dimmest tone a palette can be shown at; see [`Palette::toned`].
pub const MAX_TONE: u8 = 3;

/// OKLab lightness taken off the surfaces by each tone step.
const TONE_STEP: f64 = 0.04;

/// Chroma added to the surfaces by each tone step, as a fraction.
const TONE_CHROMA_GAIN: f64 = 0.05;

/// Share of its original contrast against `base` that text and signal
/// colours keep at any tone.
const TONE_CONTRAST_KEPT: f64 = 0.93;

/// OKLab lightness below which tone never darkens text: near black,
/// but still the palette's own ink and not `#000000`.
const TONE_INK_FLOOR: f64 = 0.22;

fn is_zero(tone: &u8) -> bool {
    *tone == 0
}

// ── PaletteCollection ─────────────────────────────────────────────────

/// The top-level structure of `palettes.toml`: a set of named palettes
/// and an `active` key selecting which one is currently in use.
///
/// # Examples
///
/// ```no_run
/// use garden_core::palette::PaletteCollection;
///
/// let toml = std::fs::read_to_string("palettes.toml").unwrap();
/// let col = PaletteCollection::from_toml(&toml).unwrap();
/// col.validate().unwrap();
///
/// for (name, palette) in &col.palettes {
///     println!("{} {} — {}", palette.icon, name, palette.subtitle);
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteCollection {
    /// The key into [`palettes`](Self::palettes) identifying the
    /// currently active palette.
    pub active: String,

    /// How far the active palette is dimmed when it is applied, from 0
    /// (as written) to [`MAX_TONE`]. Belongs to the room, not to a
    /// palette: it stays put when `active` changes. See
    /// [`Palette::toned`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tone: u8,

    /// All available palettes, keyed by name.
    pub palettes: BTreeMap<String, Palette>,
}

impl PaletteCollection {
    /// Parses a [`PaletteCollection`] from a TOML string.
    ///
    /// # Errors
    ///
    /// Returns an error message if the TOML is malformed or if any
    /// [`HexColor`] value fails validation.
    pub fn from_toml(toml_str: &str) -> Result<Self, String> {
        toml::from_str(toml_str).map_err(|e| format!("failed to parse palettes TOML: {e}"))
    }

    /// Serializes the collection to a pretty-printed TOML string.
    ///
    /// # Errors
    ///
    /// Returns an error message if serialization fails.
    pub fn to_toml_pretty(&self) -> Result<String, String> {
        toml::to_string_pretty(self).map_err(|e| format!("failed to serialize palettes TOML: {e}"))
    }

    /// Reads and parses a [`PaletteCollection`] from a file path.
    ///
    /// # Errors
    ///
    /// Returns an error message if the file cannot be read or if the
    /// contents fail to parse.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let contents = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::from_toml(&contents)
    }

    /// Adds every built-in palette of `shipped` that this collection
    /// does not have yet, returning the names added (sorted).
    ///
    /// Existing palettes are never touched, even built-in ones the user
    /// has edited, and `active` is kept. This is how an installation
    /// whose mutable `palettes.toml` was seeded by an older release
    /// receives palettes added since.
    pub fn add_missing_builtins(&mut self, shipped: &PaletteCollection) -> Vec<String> {
        let mut added = Vec::new();
        for (key, palette) in &shipped.palettes {
            if palette.builtin && !self.palettes.contains_key(key) {
                self.palettes.insert(key.clone(), palette.clone());
                added.push(key.clone());
            }
        }
        added
    }

    /// Returns a reference to the currently active palette, or `None`
    /// if the `active` key does not match any palette name.
    pub fn active_palette(&self) -> Option<&Palette> {
        self.palettes.get(&self.active)
    }

    /// Returns the active palette at the collection's
    /// [`tone`](Self::tone): the colours applications are given.
    pub fn active_toned(&self) -> Option<Palette> {
        self.active_palette().map(|p| p.toned(self.tone))
    }

    /// Validates the entire collection.
    ///
    /// Checks that:
    /// - The [`active`](Self::active) palette exists in the collection.
    /// - The [`tone`](Self::tone) is no higher than [`MAX_TONE`].
    /// - Every palette has all 13 [`ColorRole`] entries.
    ///
    /// # Errors
    ///
    /// Returns a list of human-readable error strings describing all
    /// validation failures found.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        if !self.palettes.contains_key(&self.active) {
            errors.push(format!("active palette '{}' not found", self.active));
        }

        if self.tone > MAX_TONE {
            errors.push(format!(
                "tone {} is above the maximum {MAX_TONE}",
                self.tone
            ));
        }

        for (name, palette) in &self.palettes {
            if let Err(missing) = palette.validate() {
                errors.push(format!(
                    "palette '{}' missing roles: {}",
                    name,
                    missing.join(", ")
                ));
            }
        }

        if errors.is_empty() {
            std::result::Result::Ok(())
        } else {
            Err(errors)
        }
    }
}

// ── Tests ─────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const PALETTES_TOML: &str = include_str!("../../../_config/palettes.toml");

    #[test]
    fn parse_and_roundtrip() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let toml_out = col.to_toml_pretty().unwrap();
        let col2 = PaletteCollection::from_toml(&toml_out).unwrap();
        assert_eq!(col.active, col2.active);
        assert_eq!(col.palettes.len(), col2.palettes.len());
    }

    #[test]
    fn all_builtins_have_13_roles() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        assert!(
            col.validate().is_ok(),
            "validation errors: {:?}",
            col.validate()
        );
        for (name, palette) in &col.palettes {
            assert_eq!(
                palette.colors.len(),
                13,
                "palette '{name}' has {} roles, expected 13",
                palette.colors.len()
            );
        }
    }

    #[test]
    fn oklab_roundtrips() {
        for hex in ["#000000", "#ffffff", "#e4dfd4", "#465a8c", "#a8425a"] {
            let color = HexColor::new(hex).unwrap();
            assert_eq!(HexColor::from_oklab(color.to_oklab()), color);
        }
    }

    #[test]
    fn tone_zero_changes_nothing() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        for palette in col.palettes.values() {
            assert_eq!(palette.toned(0).colors, palette.colors);
        }
    }

    #[test]
    fn tone_leaves_dark_palettes_alone() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let dark: Vec<_> = col.palettes.values().filter(|p| p.is_dark()).collect();
        assert!(!dark.is_empty());
        for palette in dark {
            assert_eq!(palette.toned(MAX_TONE).colors, palette.colors);
        }
    }

    #[test]
    fn tone_dims_light_palettes_and_keeps_them_readable() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let light: Vec<_> = col.palettes.values().filter(|p| !p.is_dark()).collect();
        assert!(!light.is_empty());

        for palette in light {
            let base = &palette.colors[&ColorRole::Base];
            let mut last = base.luminance();
            for tone in 1..=MAX_TONE {
                let toned = palette.toned(tone);
                let toned_base = &toned.colors[&ColorRole::Base];
                let name = &palette.name;

                assert!(
                    toned_base.luminance() < last,
                    "{name} tone {tone} is no dimmer"
                );
                last = toned_base.luminance();
                assert!(!toned.is_dark(), "{name} tone {tone} turned dark");
                for role in [
                    ColorRole::Text1,
                    ColorRole::Text2,
                    ColorRole::Text3,
                    ColorRole::Text4,
                    ColorRole::Accent,
                    ColorRole::Urgent,
                    ColorRole::Ok,
                ] {
                    let before = palette.colors[&role].contrast(base);
                    let after = toned.colors[&role].contrast(toned_base);
                    assert!(
                        after >= before * TONE_CONTRAST_KEPT || after >= 7.0,
                        "{name} tone {tone}: {role} fell from {before:.2} to {after:.2}"
                    );
                }
            }
        }
    }

    #[test]
    fn tone_above_the_maximum_is_the_maximum() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let berceau = &col.palettes["berceau"];
        assert_eq!(berceau.toned(200).colors, berceau.toned(MAX_TONE).colors);
    }

    #[test]
    fn tone_is_kept_in_toml_and_defaults_to_zero() {
        let mut col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        assert_eq!(col.tone, 0);
        assert!(!col.to_toml_pretty().unwrap().contains("\ntone = "));

        col.tone = 2;
        let again = PaletteCollection::from_toml(&col.to_toml_pretty().unwrap()).unwrap();
        assert_eq!(again.tone, 2);
        assert_eq!(
            again.active_toned().unwrap().colors,
            col.active_palette().unwrap().toned(2).colors
        );
    }

    #[test]
    fn validate_rejects_a_tone_above_the_maximum() {
        let mut col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        col.tone = MAX_TONE + 1;
        assert!(col
            .validate()
            .unwrap_err()
            .iter()
            .any(|e| e.contains("tone")));
    }

    #[test]
    fn active_palette_found() {
        let col = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let active = col.active_palette().expect("active palette should exist");
        assert_eq!(active.name, col.active);
    }

    #[test]
    fn add_missing_builtins_keeps_existing_and_active() {
        let shipped = PaletteCollection::from_toml(PALETTES_TOML).unwrap();
        let mut user = shipped.clone();
        user.active = "kinu".to_string();
        user.palettes.remove("nocturne");
        // A built-in the user has edited must not be reset.
        user.palettes.get_mut("sumi").unwrap().subtitle = "mine".to_string();

        assert_eq!(user.add_missing_builtins(&shipped), ["nocturne"]);
        assert!(user.palettes.contains_key("nocturne"));
        assert_eq!(user.palettes["sumi"].subtitle, "mine");
        assert_eq!(user.active, "kinu");
        assert!(user.add_missing_builtins(&shipped).is_empty());
    }

    #[test]
    fn hex_color_valid() {
        let c = HexColor::new("#c4796b").unwrap();
        assert_eq!(c.r(), 0xc4);
        assert_eq!(c.g(), 0x79);
        assert_eq!(c.b(), 0x6b);
        assert_eq!(c.as_str(), "#c4796b");
        assert_eq!(c.bare(), "c4796b");
    }

    #[test]
    fn hex_color_normalizes_case() {
        let c = HexColor::new("#C4796B").unwrap();
        assert_eq!(c.as_str(), "#c4796b");
    }

    #[test]
    fn hex_color_rejects_invalid() {
        assert!(HexColor::new("c4796b").is_err()); // missing #
        assert!(HexColor::new("#c479").is_err()); // too short
        assert!(HexColor::new("#c4796b00").is_err()); // too long
        assert!(HexColor::new("#gggggg").is_err()); // non-hex digits
    }

    #[test]
    fn color_role_serde_roundtrip() {
        for role in ColorRole::ALL {
            let json = serde_json::to_string(role).unwrap();
            let parsed: ColorRole = serde_json::from_str(&json).unwrap();
            assert_eq!(*role, parsed);
        }
    }

    #[test]
    fn color_role_serializes_kebab_case() {
        assert_eq!(
            serde_json::to_string(&ColorRole::BaseDeep).unwrap(),
            "\"base-deep\""
        );
        assert_eq!(
            serde_json::to_string(&ColorRole::BaseHl).unwrap(),
            "\"base-hl\""
        );
        assert_eq!(
            serde_json::to_string(&ColorRole::Text1).unwrap(),
            "\"text-1\""
        );
        assert_eq!(
            serde_json::to_string(&ColorRole::BorderSub).unwrap(),
            "\"border-sub\""
        );
    }

    #[test]
    fn palette_validate_detects_missing() {
        let mut palette = Palette {
            name: "test".into(),
            subtitle: "test".into(),
            icon: "x".into(),
            builtin: false,
            forked_from: None,
            colors: BTreeMap::new(),
        };
        let err = palette.validate().unwrap_err();
        assert_eq!(err.len(), 13);

        // Add one role — should have 12 missing.
        palette
            .colors
            .insert(ColorRole::Base, HexColor::new("#000000").unwrap());
        let err = palette.validate().unwrap_err();
        assert_eq!(err.len(), 12);
    }
}
