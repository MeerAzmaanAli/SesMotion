//! Style Packs and Scene Recipes (`P22-T1`, `P22-T2`, D-020).

use crate::commands::Command;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sesmotion_anim::MotionLibrary;
use sesmotion_core::{is_valid_snake_case, Feel, ItemType, TimingOffset, TransitionKind};

/// Shot rhythm constraints for a [`StylePack`] (`P22-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotRhythmRule {
    /// Minimum standard shot duration in seconds.
    pub min_dur_s: f64,
    /// Maximum standard shot duration in seconds.
    pub max_dur_s: f64,
    /// Minimum hold duration at the end of a key beat in seconds.
    pub min_hold_s: f64,
    /// Typical punch-in shot duration in seconds.
    pub punch_in_dur_s: f64,
}

/// Default visual effects profile for a [`StylePack`] (`P22-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackEffectsRule {
    /// Whether subtle paper/film grain is enabled.
    pub grain: bool,
    /// Boil jitter frame rate in Hz (`0.0` = disabled).
    pub boil_fps: f64,
    /// Sticker outline width in pixels (`0.0` = disabled).
    pub sticker_outline_px: f64,
    /// Default drop shadow blur in pixels.
    pub shadow_blur: f64,
    /// Whether motion blur is enabled on fast moves.
    pub motion_blur: bool,
}

/// Typography rules for a [`StylePack`] (`P22-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackTypographyRule {
    /// Maximum distinct font families in a project.
    pub max_fonts: usize,
    /// Primary display font name.
    pub primary_font: String,
    /// Secondary/marker accent font name.
    pub accent_font: String,
    /// Recommended maximum words per shot.
    pub max_words_per_shot: usize,
}

/// Layout rules for a [`StylePack`] (`P22-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackLayoutRule {
    /// Minimum hero coverage ratio (`0.0..=1.0`).
    pub hero_scale_min: f64,
    /// Maximum hero coverage ratio (`0.0..=1.0`).
    pub hero_scale_max: f64,
    /// Number of depth layers (e.g. `3` = background, mid, foreground).
    pub layers: usize,
}

/// Palette rules for a [`StylePack`] (rules only, no fixed colors; D-020).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteRule {
    /// Minimum WCAG contrast ratio for foreground text.
    pub min_contrast: f64,
    /// Maximum distinct palette colors per scene.
    pub max_colors: usize,
    /// Banned hue families (e.g. `["blue", "navy", "teal"]`).
    #[serde(default)]
    pub banned_hues: Vec<String>,
}

/// Data-driven Style Pack definition (`P22-T1`, D-020).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StylePack {
    /// Canonical pack ID (e.g. `"pack:paper_collage"`).
    pub id: String,
    /// `snake_case` pack name (e.g. `"paper_collage"`).
    pub name: String,
    /// Short description.
    pub description: String,
    /// Project-wide motion feel.
    pub feel: Feel,
    /// Allowed motion-library entries.
    pub allowed_motions: Vec<String>,
    /// Allowed scene-pair transitions.
    pub allowed_transitions: Vec<TransitionKind>,
    /// Shot rhythm rules.
    pub shot_rhythm: ShotRhythmRule,
    /// Default effects profile.
    pub default_effects: PackEffectsRule,
    /// Typography rules.
    pub typography: PackTypographyRule,
    /// Layout rules.
    pub layout: PackLayoutRule,
    /// Palette rules (no fixed colors).
    pub palette_rules: PaletteRule,
    /// Supported recipe names.
    pub recipes: Vec<String>,
    /// One-line summary for `spec`.
    pub spec_line: String,
}

/// Registry of validated [`StylePack`]s (`P22-T1`).
#[derive(Debug, Clone, PartialEq)]
pub struct PackRegistry {
    packs: IndexMap<String, StylePack>,
}

impl PackRegistry {
    /// Creates an empty [`PackRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            packs: IndexMap::new(),
        }
    }

    /// Returns the built-in curated [`PackRegistry`] (`pack:paper_collage`, `pack:kinetic_type`) (`P22-T3`, `P22-T4`).
    #[must_use]
    pub fn builtin() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(builtin_paper_collage());
        let _ = reg.register(builtin_kinetic_type());
        let _ = reg.register(builtin_flat_explainer());
        reg
    }

    /// Parses and validates a JSON array of [`StylePack`]s.
    ///
    /// # Errors
    /// Returns an error string if JSON parsing or pack validation fails.
    pub fn from_json_str(json: &str) -> Result<Self, String> {
        let list: Vec<StylePack> =
            serde_json::from_str(json).map_err(|e| format!("invalid pack JSON: {e}"))?;
        let mut packs = IndexMap::with_capacity(list.len());
        for pack in list {
            if packs.contains_key(&pack.name) {
                return Err(format!("duplicate style pack '{}'", pack.name));
            }
            packs.insert(pack.name.clone(), pack);
        }
        let reg = Self { packs };
        if let Err(errs) = reg.validate() {
            return Err(errs.join("; "));
        }
        Ok(reg)
    }

    /// Registers a [`StylePack`] after validating it.
    ///
    /// # Errors
    /// Returns an error string if validation fails.
    pub fn register(&mut self, pack: StylePack) -> Result<(), String> {
        validate_pack(&pack, &MotionLibrary::builtin())?;
        self.packs.insert(pack.name.clone(), pack);
        Ok(())
    }

    /// Validates all registered packs against [`MotionLibrary::builtin`].
    ///
    /// # Errors
    /// Returns a list of validation errors if any pack is invalid.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let lib = MotionLibrary::builtin();
        let mut errs = Vec::new();
        for pack in self.packs.values() {
            if let Err(e) = validate_pack(pack, &lib) {
                errs.push(e);
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs)
        }
    }

    /// Looks up a pack by `"pack:<name>"` or `"<name>"`.
    #[must_use]
    pub fn get(&self, id_or_name: &str) -> Option<&StylePack> {
        let key = id_or_name.strip_prefix("pack:").unwrap_or(id_or_name);
        self.packs.get(key)
    }

    /// Returns all registered packs in deterministic order.
    #[must_use]
    pub fn list(&self) -> Vec<&StylePack> {
        self.packs.values().collect()
    }
}

impl Default for PackRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_pack(pack: &StylePack, lib: &MotionLibrary) -> Result<(), String> {
    if !is_valid_snake_case(&pack.name) {
        return Err(format!("pack '{}' name must be snake_case", pack.name));
    }
    if pack.allowed_motions.is_empty() {
        return Err(format!(
            "pack '{}' must allow at least one motion",
            pack.name
        ));
    }
    for m in &pack.allowed_motions {
        if lib.get(m).is_none() {
            return Err(format!(
                "pack '{}' references unknown motion '{m}'",
                pack.name
            ));
        }
    }
    if pack.allowed_transitions.is_empty() {
        return Err(format!(
            "pack '{}' must allow at least one transition",
            pack.name
        ));
    }
    if pack.shot_rhythm.min_dur_s <= 0.0 || pack.shot_rhythm.max_dur_s < pack.shot_rhythm.min_dur_s
    {
        return Err(format!("pack '{}' has invalid shot_rhythm", pack.name));
    }
    if pack.palette_rules.min_contrast < 1.0 || pack.palette_rules.max_colors == 0 {
        return Err(format!("pack '{}' has invalid palette_rules", pack.name));
    }
    Ok(())
}

/// Slot definition in a [`Recipe`] (`P22-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeSlot {
    /// `snake_case` slot name (e.g. `"headline"`, `"hero"`, `"stat"`).
    pub name: String,
    /// Target item type.
    pub item_type: ItemType,
    /// Whether this slot is required.
    pub required: bool,
    /// Default motion-library entry for this slot.
    pub default_motion: String,
    /// Short slot description.
    pub description: String,
}

/// Reusable scene recipe with typed slots (`P22-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Canonical recipe ID (e.g. `"recipe:hook"`).
    pub id: String,
    /// `snake_case` recipe name (`hook`, `stat_reveal`, `list_build`, `quote`, `comparison`, `timeline`, `outro`).
    pub name: String,
    /// Default scene duration in seconds.
    pub default_dur_s: f64,
    /// Ordered slots.
    pub slots: Vec<RecipeSlot>,
    /// Short description.
    pub description: String,
}

impl Recipe {
    /// Instantiates this recipe into a sequence of [`Command`]s for `scene_id` (`P22-T2`).
    ///
    /// # Errors
    /// Returns an error if any required slot is missing from `slot_values`.
    pub fn instantiate(
        &self,
        scene_id: &str,
        slot_values: &IndexMap<String, Value>,
    ) -> Result<Vec<Command>, String> {
        for slot in &self.slots {
            if slot.required && !slot_values.contains_key(&slot.name) {
                return Err(format!(
                    "recipe '{}' missing required slot '{}'",
                    self.name, slot.name
                ));
            }
        }

        let mut cmds = vec![Command::SceneAdd {
            id: scene_id.to_owned(),
            duration: self.default_dur_s,
            transition: None,
        }];

        for (idx, slot) in self.slots.iter().enumerate() {
            let Some(val) = slot_values.get(&slot.name) else {
                continue;
            };
            let item_id = format!("{scene_id}_{}", slot.name);
            let mut props = IndexMap::new();
            let y_pct = 25.0 + (idx as f64) * 20.0;
            props.insert("x".to_owned(), json!("50%"));
            props.insert("y".to_owned(), json!(format!("{y_pct:.0}%")));
            if slot.item_type == ItemType::Text {
                let text_str = val.as_str().unwrap_or("Text");
                props.insert("text".to_owned(), json!(text_str));
                props.insert("size".to_owned(), json!(if idx == 0 { 64.0 } else { 42.0 }));
                props.insert("fill".to_owned(), json!("$fg"));
            } else if slot.item_type == ItemType::Image {
                let src = val.as_str().unwrap_or("");
                props.insert("src".to_owned(), json!(src));
                props.insert("width".to_owned(), json!("50%"));
                props.insert("height".to_owned(), json!("40%"));
            } else {
                props.insert("width".to_owned(), json!("70%"));
                props.insert("height".to_owned(), json!("14%"));
                props.insert("fill".to_owned(), json!("$accent"));
            }

            cmds.push(Command::Add {
                id: item_id.clone(),
                item_type: slot.item_type,
                parent: None,
                z_index: None,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
            });
            cmds.push(Command::Motion {
                id: Some(item_id),
                items: Vec::new(),
                motion: slot.default_motion.clone(),
                at: Some(TimingOffset::Seconds((idx as f64) * 0.12)),
                dur: None,
                ease: None,
                params: IndexMap::new(),
                stagger: None,
            });
        }

        Ok(cmds)
    }
}

/// Built-in registry of the seven v3 scene recipes (`P22-T2`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeRegistry {
    recipes: IndexMap<String, Recipe>,
}

impl RecipeRegistry {
    /// Returns the built-in registry containing all 7 recipes:
    /// `hook`, `stat_reveal`, `list_build`, `quote`, `comparison`, `timeline`, `outro`.
    #[must_use]
    pub fn builtin() -> Self {
        let list = vec![
            Recipe {
                id: "recipe:hook".to_owned(),
                name: "hook".to_owned(),
                default_dur_s: 1.8,
                description: "Opening hook with bold headline and hero visual.".to_owned(),
                slots: vec![
                    slot("headline", ItemType::Text, true, "pop", "Primary hook text"),
                    slot(
                        "hero",
                        ItemType::Image,
                        false,
                        "stamp",
                        "Optional hero cutout",
                    ),
                ],
            },
            Recipe {
                id: "recipe:stat_reveal".to_owned(),
                name: "stat_reveal".to_owned(),
                default_dur_s: 2.0,
                description: "Big number/stat reveal with supporting label.".to_owned(),
                slots: vec![
                    slot("stat", ItemType::Text, true, "pop", "Key metric or number"),
                    slot("label", ItemType::Text, true, "slide", "Context label"),
                ],
            },
            Recipe {
                id: "recipe:list_build".to_owned(),
                name: "list_build".to_owned(),
                default_dur_s: 2.4,
                description: "Staggered list title and items.".to_owned(),
                slots: vec![
                    slot("title", ItemType::Text, true, "slide", "List heading"),
                    slot("item_one", ItemType::Text, true, "pop", "First list item"),
                    slot("item_two", ItemType::Text, false, "pop", "Second list item"),
                ],
            },
            Recipe {
                id: "recipe:quote".to_owned(),
                name: "quote".to_owned(),
                default_dur_s: 2.2,
                description: "Highlighted quote with attribution.".to_owned(),
                slots: vec![
                    slot("quote", ItemType::Text, true, "type", "Quote body"),
                    slot("author", ItemType::Text, false, "slide", "Attribution"),
                ],
            },
            Recipe {
                id: "recipe:comparison".to_owned(),
                name: "comparison".to_owned(),
                default_dur_s: 2.2,
                description: "Side-by-side or A-vs-B comparison.".to_owned(),
                slots: vec![
                    slot("left_label", ItemType::Text, true, "slide", "Left option"),
                    slot("right_label", ItemType::Text, true, "slide", "Right option"),
                ],
            },
            Recipe {
                id: "recipe:timeline".to_owned(),
                name: "timeline".to_owned(),
                default_dur_s: 2.4,
                description: "Sequential milestone or process step.".to_owned(),
                slots: vec![
                    slot("step", ItemType::Text, true, "stamp", "Step badge or year"),
                    slot("detail", ItemType::Text, true, "slide", "Step description"),
                ],
            },
            Recipe {
                id: "recipe:outro".to_owned(),
                name: "outro".to_owned(),
                default_dur_s: 1.8,
                description: "Closing takeaway and call-to-action.".to_owned(),
                slots: vec![
                    slot("takeaway", ItemType::Text, true, "pop", "Closing line"),
                    slot("cta", ItemType::Text, false, "hilite", "Call to action"),
                ],
            },
        ];
        let mut recipes = IndexMap::with_capacity(list.len());
        for r in list {
            recipes.insert(r.name.clone(), r);
        }
        Self { recipes }
    }

    /// Looks up a recipe by `"recipe:<name>"` or `"<name>"`.
    #[must_use]
    pub fn get(&self, id_or_name: &str) -> Option<&Recipe> {
        let key = id_or_name.strip_prefix("recipe:").unwrap_or(id_or_name);
        self.recipes.get(key)
    }

    /// Returns all recipes in deterministic order.
    #[must_use]
    pub fn list(&self) -> Vec<&Recipe> {
        self.recipes.values().collect()
    }
}

fn slot(
    name: &str,
    item_type: ItemType,
    required: bool,
    default_motion: &str,
    description: &str,
) -> RecipeSlot {
    RecipeSlot {
        name: name.to_owned(),
        item_type,
        required,
        default_motion: default_motion.to_owned(),
        description: description.to_owned(),
    }
}

fn builtin_paper_collage() -> StylePack {
    StylePack {
        id: "pack:paper_collage".to_owned(),
        name: "paper_collage".to_owned(),
        description: "Vox-style tactile paper cutout collage with 10fps boil, sticker outlines, and handmade transitions.".to_owned(),
        feel: Feel::Bouncy,
        allowed_motions: vec![
            "pop", "slide", "stamp", "draw_on", "hilite", "type", "bob", "drift", "sway",
            "shake", "boil", "camera_push", "pull_off", "shrink_out",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        allowed_transitions: vec![
            TransitionKind::Cut,
            TransitionKind::MatchCut,
            TransitionKind::PaperSwipe,
            TransitionKind::ZoomThrough,
            TransitionKind::WhipPan,
            TransitionKind::TearReveal,
        ],
        shot_rhythm: ShotRhythmRule {
            min_dur_s: 1.2,
            max_dur_s: 2.5,
            min_hold_s: 0.4,
            punch_in_dur_s: 0.6,
        },
        default_effects: PackEffectsRule {
            grain: true,
            boil_fps: 10.0,
            sticker_outline_px: 8.0,
            shadow_blur: 6.0,
            motion_blur: true,
        },
        typography: PackTypographyRule {
            max_fonts: 2,
            primary_font: "BricolageGrotesque".to_owned(),
            accent_font: "JetBrainsMono".to_owned(),
            max_words_per_shot: 8,
        },
        layout: PackLayoutRule {
            hero_scale_min: 0.4,
            hero_scale_max: 0.6,
            layers: 3,
        },
        palette_rules: PaletteRule {
            min_contrast: 4.5,
            max_colors: 5,
            banned_hues: vec!["blue".to_owned(), "navy".to_owned(), "teal".to_owned()],
        },
        recipes: vec![
            "hook",
            "stat_reveal",
            "list_build",
            "quote",
            "comparison",
            "timeline",
            "outro",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        spec_line: "pack:paper_collage (bouncy, 10fps boil, sticker outline, paper_swipe/match_cut/tear_reveal, no blue/navy/teal)".to_owned(),
    }
}

fn builtin_kinetic_type() -> StylePack {
    StylePack {
        id: "pack:kinetic_type".to_owned(),
        name: "kinetic_type".to_owned(),
        description: "High-contrast snappy editorial typography with rhythmic cuts, wipes, and flash transitions.".to_owned(),
        feel: Feel::Snappy,
        allowed_motions: vec![
            "pop", "slide", "drop", "hilite", "type", "wipe", "bounce_in", "spin_in", "drift",
            "shake", "camera_push", "pull_off", "shrink_out",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        allowed_transitions: vec![
            TransitionKind::Cut,
            TransitionKind::MatchCut,
            TransitionKind::WhipPan,
            TransitionKind::FlashCut,
            TransitionKind::Push,
            TransitionKind::ShapeWipe,
        ],
        shot_rhythm: ShotRhythmRule {
            min_dur_s: 0.8,
            max_dur_s: 2.2,
            min_hold_s: 0.25,
            punch_in_dur_s: 0.5,
        },
        default_effects: PackEffectsRule {
            grain: false,
            boil_fps: 0.0,
            sticker_outline_px: 0.0,
            shadow_blur: 0.0,
            motion_blur: true,
        },
        typography: PackTypographyRule {
            max_fonts: 2,
            primary_font: "BricolageGrotesque".to_owned(),
            accent_font: "InstrumentSerif".to_owned(),
            max_words_per_shot: 6,
        },
        layout: PackLayoutRule {
            hero_scale_min: 0.5,
            hero_scale_max: 0.85,
            layers: 2,
        },
        palette_rules: PaletteRule {
            min_contrast: 7.0,
            max_colors: 3,
            banned_hues: Vec::new(),
        },
        recipes: vec!["hook", "stat_reveal", "list_build", "quote", "outro"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        spec_line: "pack:kinetic_type (snappy, high-contrast 7.0+, bold type, whip_pan/flash_cut/push)".to_owned(),
    }
}

fn builtin_flat_explainer() -> StylePack {
    StylePack {
        id: "pack:flat_explainer".to_owned(),
        name: "flat_explainer".to_owned(),
        description: "Clean vector explainer with smooth motion, draw-on paths, and calm rhythm.".to_owned(),
        feel: Feel::Smooth,
        allowed_motions: vec![
            "wipe", "slide", "draw_on", "pop", "drift", "camera_push", "shrink_out",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        allowed_transitions: vec![
            TransitionKind::Cut,
            TransitionKind::Fade,
            TransitionKind::ZoomThrough,
            TransitionKind::Push,
            TransitionKind::ShapeWipe,
        ],
        shot_rhythm: ShotRhythmRule {
            min_dur_s: 1.5,
            max_dur_s: 3.5,
            min_hold_s: 0.5,
            punch_in_dur_s: 0.8,
        },
        default_effects: PackEffectsRule {
            grain: false,
            boil_fps: 0.0,
            sticker_outline_px: 0.0,
            shadow_blur: 12.0,
            motion_blur: false,
        },
        typography: PackTypographyRule {
            max_fonts: 2,
            primary_font: "InstrumentSans".to_owned(),
            accent_font: "BricolageGrotesque".to_owned(),
            max_words_per_shot: 10,
        },
        layout: PackLayoutRule {
            hero_scale_min: 0.35,
            hero_scale_max: 0.65,
            layers: 2,
        },
        palette_rules: PaletteRule {
            min_contrast: 4.5,
            max_colors: 5,
            banned_hues: Vec::new(),
        },
        recipes: vec![
            "hook",
            "stat_reveal",
            "list_build",
            "comparison",
            "timeline",
            "outro",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        spec_line: "pack:flat_explainer (smooth, clean vector, draw_on/slide/fade_in, zoom_through/push/shape_wipe)".to_owned(),
    }
}

/// Deterministic micro-variation derived from a seed and item id (`P22-T7`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeededVariation {
    /// Rotation jitter in degrees (`[-4.0, +4.0]`).
    pub rotation_deg: f64,
    /// Scale jitter (`[0.95, 1.05]`).
    pub scale: f64,
    /// Timing stagger offset in seconds (`[0.0, 0.08]`).
    pub timing_offset_s: f64,
}

/// Computes deterministic micro-variation for `(seed, item_id)` (`P22-T7`).
#[must_use]
pub fn seeded_variation(seed: u64, item_id: &str) -> SeededVariation {
    let mut h: u64 = 0xcbf29ce484222325 ^ seed;
    for b in item_id.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    let u0 = ((h & 0xFFFF) as f64) / 65535.0;
    let u1 = (((h >> 16) & 0xFFFF) as f64) / 65535.0;
    let u2 = (((h >> 32) & 0xFFFF) as f64) / 65535.0;
    SeededVariation {
        rotation_deg: (u0 * 8.0) - 4.0,
        scale: 0.95 + (u1 * 0.10),
        timing_offset_s: u2 * 0.08,
    }
}

impl Recipe {
    /// Instantiates this recipe with optional deterministic seed variation and per-slot prop overrides (`P22-T7`).
    ///
    /// # Errors
    /// Returns an error if any required slot is missing from `slot_values`.
    pub fn instantiate_with_options(
        &self,
        scene_id: &str,
        slot_values: &IndexMap<String, Value>,
        seed: Option<u64>,
        overrides: Option<&IndexMap<String, IndexMap<String, Value>>>,
    ) -> Result<Vec<Command>, String> {
        let mut cmds = self.instantiate(scene_id, slot_values)?;
        for cmd in &mut cmds {
            if let Command::Add { id, props, .. } = cmd {
                let slot_name = id
                    .strip_prefix(&format!("{scene_id}_"))
                    .unwrap_or(id.as_str())
                    .to_owned();
                if let Some(s) = seed {
                    let var = seeded_variation(s, id);
                    props
                        .entry("rotation".to_owned())
                        .or_insert_with(|| json!(var.rotation_deg));
                    props
                        .entry("scale".to_owned())
                        .or_insert_with(|| json!(var.scale));
                }
                if let Some(ov_map) = overrides.and_then(|m| m.get(&slot_name)) {
                    for (k, v) in ov_map {
                        props.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        Ok(cmds)
    }
}

/// Curated mood palette set (`P22-T8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodPalette {
    /// Palette identifier (e.g. `"warm_kraft"`).
    pub id: String,
    /// Human-readable mood name.
    pub mood: String,
    /// Background hex color.
    pub bg: String,
    /// Primary foreground/ink hex color.
    pub fg: String,
    /// Accent hex color.
    pub accent: String,
    /// Secondary accent hex color.
    pub accent_2: String,
    /// Hue tags present in this palette (used for `banned_hues` filtering).
    pub hue_tags: Vec<String>,
}

/// Returns the curated mood palette presets (`P22-T8`).
#[must_use]
pub fn curated_mood_palettes() -> Vec<MoodPalette> {
    vec![
        MoodPalette {
            id: "warm_kraft".to_owned(),
            mood: "Warm Kraft Editorial".to_owned(),
            bg: "#E8DCC4".to_owned(),
            fg: "#1A1917".to_owned(),
            accent: "#E05A47".to_owned(),
            accent_2: "#D4A037".to_owned(),
            hue_tags: vec!["kraft".to_owned(), "coral".to_owned(), "mustard".to_owned()],
        },
        MoodPalette {
            id: "editorial_ink".to_owned(),
            mood: "High-Contrast Editorial Ink".to_owned(),
            bg: "#0F0F12".to_owned(),
            fg: "#F5F2EB".to_owned(),
            accent: "#FF4D2E".to_owned(),
            accent_2: "#F2C94C".to_owned(),
            hue_tags: vec!["ink".to_owned(), "cream".to_owned(), "vermilion".to_owned()],
        },
        MoodPalette {
            id: "vibrant_pop".to_owned(),
            mood: "Vibrant Pop".to_owned(),
            bg: "#121826".to_owned(),
            fg: "#FFFFFF".to_owned(),
            accent: "#38BDF8".to_owned(),
            accent_2: "#F472B6".to_owned(),
            hue_tags: vec!["navy".to_owned(), "blue".to_owned(), "pink".to_owned()],
        },
        MoodPalette {
            id: "muted_pastel".to_owned(),
            mood: "Muted Sage & Sand".to_owned(),
            bg: "#F4F1EA".to_owned(),
            fg: "#232624".to_owned(),
            accent: "#5F7A61".to_owned(),
            accent_2: "#C97B63".to_owned(),
            hue_tags: vec![
                "sand".to_owned(),
                "olive".to_owned(),
                "terracotta".to_owned(),
            ],
        },
    ]
}

/// Filters [`curated_mood_palettes`] against a [`StylePack`]'s `banned_hues` (`P22-T8`).
#[must_use]
pub fn palettes_for_pack(pack: &StylePack) -> Vec<MoodPalette> {
    curated_mood_palettes()
        .into_iter()
        .filter(|p| {
            !p.hue_tags
                .iter()
                .any(|tag| pack.palette_rules.banned_hues.iter().any(|b| b == tag))
        })
        .collect()
}
