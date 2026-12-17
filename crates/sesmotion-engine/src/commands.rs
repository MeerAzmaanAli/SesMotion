//! Scene editing commands (`add`, `set`, `remove`, `move`, `group`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sesmotion_core::{
    is_valid_snake_case, Anchor, Animation, Feel, FollowPathSpec, Item, ItemRegistry, ItemType,
    MotionSpec, PathAsset, PathLoop, PathOrient, PropError, SceneTree, StructuredError,
    TimingOffset, Transition, TransitionKind, TreeError,
};
use std::fmt;

/// A single scene editing command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Adds a new item to the scene tree.
    Add {
        /// Unique `snake_case` item identifier.
        id: String,
        /// Item type.
        #[serde(rename = "type")]
        item_type: ItemType,
        /// Optional parent group ID (defaults to root).
        #[serde(default)]
        parent: Option<String>,
        /// Optional z-order index within parent/root.
        #[serde(default)]
        z_index: Option<usize>,
        /// Initial properties.
        #[serde(default)]
        props: IndexMap<String, Value>,
        /// Reserved depth coordinate.
        #[serde(default)]
        z: Option<f64>,
        /// Reserved pivot anchor.
        #[serde(default)]
        pivot: Option<Anchor>,
        /// Initial animations.
        #[serde(default)]
        anims: Vec<Animation>,
    },
    /// Updates properties on an existing item.
    Set {
        /// Target item ID.
        id: String,
        /// Properties to set/overwrite.
        props: IndexMap<String, Value>,
    },
    /// Removes an item (and its descendants) from the scene tree.
    Remove {
        /// Target item ID.
        id: String,
    },
    /// Moves an item to a new parent and/or z-order index.
    Move {
        /// Target item ID.
        id: String,
        /// New parent group ID (`None` moves to root).
        #[serde(default)]
        parent: Option<String>,
        /// Optional target z-order index.
        #[serde(default)]
        z_index: Option<usize>,
    },
    /// Creates a new group item and moves the listed items into it.
    Group {
        /// New group item ID.
        id: String,
        /// Existing item IDs to move into the new group.
        items: Vec<String>,
        /// Optional parent group ID for the new group.
        #[serde(default)]
        parent: Option<String>,
        /// Optional z-order index for the new group.
        #[serde(default)]
        z_index: Option<usize>,
    },
    /// Appends an animation to an existing item.
    Animate {
        /// Target item ID.
        id: String,
        /// Animation preset or keyframe track.
        anim: Animation,
    },
    /// Applies a data-driven Motion Library entry to one or more items (`P21-T1`–`P21-T3`).
    Motion {
        /// Target item ID.
        #[serde(default)]
        id: Option<String>,
        /// Optional list of item IDs to stagger.
        #[serde(default)]
        items: Vec<String>,
        /// Motion library name (e.g. `"pop"`, `"slide"`, `"bob"`, `"pull_off"`).
        motion: String,
        /// Start time in seconds or relative keyword.
        #[serde(default)]
        at: Option<TimingOffset>,
        /// Optional duration override in seconds (defaults to library `default_dur`).
        #[serde(default)]
        dur: Option<f64>,
        /// Optional easing override (defaults to library `easing`).
        #[serde(default)]
        ease: Option<String>,
        /// Optional motion parameter overrides (e.g. `{"side": "left"}`).
        #[serde(default)]
        params: IndexMap<String, Value>,
        /// Optional stagger offset in seconds between `items`.
        #[serde(default)]
        stagger: Option<f64>,
    },
    /// Defines or updates a named path asset in `Project.paths` (`P20-T1`).
    PathSet {
        /// `snake_case` path identifier.
        name: String,
        /// Path asset definition.
        path: PathAsset,
    },
    /// Applies a geometric operation (`reverse`, `split`, `offset`, `simplify`, `smooth_corners`) to a named path (`P20-T5`).
    PathOp {
        /// Operation name: `"reverse"`, `"split"`, `"offset"`, `"simplify"`, `"smooth_corners"`.
        op: String,
        /// Source path name in `Project.paths`.
        path: String,
        /// Destination path name (defaults to overwriting `path` when omitted).
        #[serde(default)]
        out: Option<String>,
        /// Second destination path name for `"split"` (defaults to `"<out>_b"`).
        #[serde(default)]
        out_b: Option<String>,
        /// Split position `u` in `0.0..=1.0` (for `"split"`).
        #[serde(default)]
        u: Option<f64>,
        /// Lateral offset in pixels (for `"offset"`).
        #[serde(default)]
        distance: Option<f64>,
        /// Simplification tolerance in pixels (for `"simplify"`).
        #[serde(default)]
        tolerance: Option<f64>,
        /// Subdivision passes `1..=5` (for `"smooth_corners"`).
        #[serde(default)]
        iterations: Option<usize>,
    },
    /// Attaches one or more items to follow a named path (`P20-T3`).
    FollowPath {
        /// Target item ID (or group ID).
        #[serde(default)]
        id: Option<String>,
        /// Optional list of item IDs to stagger along the same path.
        #[serde(default)]
        items: Vec<String>,
        /// Path name in `Project.paths`.
        path: String,
        /// Start time in seconds or relative keyword.
        #[serde(default)]
        at: Option<TimingOffset>,
        /// Duration in seconds (default `1.0`).
        #[serde(default)]
        dur: Option<f64>,
        /// Progress easing curve (default `"linear"`).
        #[serde(default)]
        ease: Option<String>,
        /// Orientation mode (`"none"` or `"tangent"`).
        #[serde(default)]
        orient: PathOrient,
        /// Optional tangent angle offset in degrees.
        #[serde(default)]
        orient_offset_deg: f64,
        /// Initial normalized arc-length offset (`0.0..=1.0`).
        #[serde(default)]
        offset: f64,
        /// Loop behavior (`"once"`, `"loop"`, `"ping_pong"`).
        #[serde(default, rename = "loop")]
        loop_mode: PathLoop,
        /// Number of cycles over `dur` (default `1.0`).
        #[serde(default)]
        cycles: Option<f64>,
        /// Stagger offset in seconds between `items` (or group children).
        #[serde(default)]
        stagger: Option<f64>,
    },
    /// Adds a new scene to the project.
    SceneAdd {
        /// Unique `snake_case` scene ID.
        id: String,
        /// Scene duration in seconds.
        duration: f64,
        /// Optional transition into the next scene.
        #[serde(default)]
        transition: Option<Transition>,
    },
    /// Sets or updates a scene's transition into the next scene (`P21-T4`).
    Transition {
        /// Optional scene ID (defaults to active scene).
        #[serde(default)]
        scene: Option<String>,
        /// Transition kind (`cut`, `match_cut`, `paper_swipe`, `zoom_through`, `whip_pan`, `tear_reveal`, `shape_wipe`, `page_turn`, `push`, `flash_cut`).
        kind: TransitionKind,
        /// Optional transition duration in seconds (default `0.4`).
        #[serde(default)]
        dur: Option<f64>,
    },
    /// Sets the project-wide motion feel (`snappy`, `bouncy`, `smooth`) (`P21-T6`).
    FeelSet {
        /// Feel setting.
        feel: Feel,
    },
    /// Sets or clears the active style pack (`P22-T6`).
    PackSet {
        /// Pack id (e.g. `"pack:paper_collage"`), or `None` to clear.
        #[serde(default)]
        pack: Option<String>,
    },
    /// Switches the project theme.
    ThemeSet {
        /// Theme name (e.g. `"default_dark"`, `"default_light"`).
        theme: String,
    },
    /// Instantiates a built-in parameterized component (`title_card`, `lower_third`, `stat_card`, `callout`).
    Component {
        /// Component kind.
        kind: String,
        /// `snake_case` ID prefix for generated items.
        id: String,
        /// JSON object of component parameters.
        #[serde(default)]
        params: Value,
    },
    /// Imports word-timed captions from an SRT or JSON file into the active scene (`P60`).
    Captions {
        /// Path to `.srt` or `.json` caption file, or inline SRT text.
        src: String,
        /// Optional ID prefix (default `"cap"`).
        #[serde(default)]
        id_prefix: Option<String>,
        /// Optional preset (`"pop_in"`, `"slide_up"`, `"karaoke"`, `"highlight_word"`).
        #[serde(default)]
        preset: Option<String>,
    },
    /// Invokes a registered custom scripted tool.
    Tool {
        /// Registered `snake_case` tool name.
        name: String,
        /// JSON object of tool arguments.
        #[serde(default)]
        args: Value,
    },
}

/// Errors returned when executing a [`Command`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// Tree structure or ID error.
    Tree(TreeError),
    /// Property validation or parsing error.
    Prop(PropError),
    /// `group` command was given an empty `items` list.
    EmptyGroup(String),
    /// `group` command listed the same item more than once.
    DuplicateGroupMember {
        /// New group ID.
        group: String,
        /// Duplicated item ID.
        item: String,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tree(e) => write!(f, "{e}"),
            Self::Prop(e) => write!(f, "{e}"),
            Self::EmptyGroup(id) => write!(f, "group '{id}' requires at least one item"),
            Self::DuplicateGroupMember { group, item } => {
                write!(f, "item '{item}' listed multiple times in group '{group}'")
            }
        }
    }
}

impl std::error::Error for CommandError {}

impl From<TreeError> for CommandError {
    fn from(err: TreeError) -> Self {
        Self::Tree(err)
    }
}

impl From<PropError> for CommandError {
    fn from(err: PropError) -> Self {
        Self::Prop(err)
    }
}

impl CommandError {
    /// Converts this [`CommandError`] into a [`StructuredError`] with code, path, message, and hint.
    #[must_use]
    pub fn to_structured(&self, item_id: &str) -> StructuredError {
        match self {
            Self::Tree(e) => StructuredError::from(e),
            Self::Prop(e) => e.to_structured(item_id),
            Self::EmptyGroup(id) => StructuredError::new(
                "E_EMPTY_GROUP",
                format!("items.{id}"),
                self.to_string(),
                "Pass at least one existing item id in `items`.",
            ),
            Self::DuplicateGroupMember { group, item } => StructuredError::new(
                "E_DUPLICATE_GROUP_MEMBER",
                format!("items.{group}"),
                self.to_string(),
                format!("Remove the duplicate reference to '{item}' from `items`."),
            ),
        }
    }
}

/// Applies a single [`Command`] to `tree`, validating against `registry`.
///
/// # Errors
/// Returns [`CommandError`] if the command is invalid or violates tree/property invariants.
pub fn apply_command(
    tree: &mut SceneTree,
    registry: &ItemRegistry,
    cmd: &Command,
) -> Result<(), CommandError> {
    match cmd {
        Command::Add {
            id,
            item_type,
            parent,
            z_index,
            props,
            z,
            pivot,
            anims,
        } => {
            registry.resolve_props(*item_type, props)?;
            let parent_idx = match parent {
                Some(p_id) => Some(
                    tree.get(p_id)
                        .ok_or_else(|| TreeError::UnknownItem(p_id.clone()))?,
                ),
                None => None,
            };
            let item = Item {
                id: id.clone(),
                item_type: *item_type,
                props: props.clone(),
                z: *z,
                pivot: *pivot,
                anims: anims.clone(),
                children: Vec::new(),
            };
            tree.insert(item, parent_idx, *z_index)?;
            Ok(())
        }
        Command::Set { id, props } => {
            let idx = tree
                .get(id)
                .ok_or_else(|| TreeError::UnknownItem(id.clone()))?;
            let item_type = tree
                .node(idx)
                .map(|n| n.item_type)
                .ok_or_else(|| TreeError::UnknownItem(id.clone()))?;
            registry.resolve_props(item_type, props)?;
            if let Some(node) = tree.node_mut(idx) {
                for (k, v) in props {
                    node.props.insert(k.clone(), v.clone());
                }
            }
            Ok(())
        }
        Command::Remove { id } => {
            tree.remove(id)?;
            Ok(())
        }
        Command::Move {
            id,
            parent,
            z_index,
        } => {
            tree.move_item(id, parent.as_deref(), *z_index)?;
            Ok(())
        }
        Command::Group {
            id,
            items,
            parent,
            z_index,
        } => {
            if items.is_empty() {
                return Err(CommandError::EmptyGroup(id.clone()));
            }
            if !is_valid_snake_case(id) {
                return Err(CommandError::Tree(TreeError::InvalidId(id.clone())));
            }
            if tree.get(id).is_some() {
                return Err(CommandError::Tree(TreeError::DuplicateId(id.clone())));
            }

            let mut seen = IndexMap::new();
            for member_id in items {
                if seen.contains_key(member_id) {
                    return Err(CommandError::DuplicateGroupMember {
                        group: id.clone(),
                        item: member_id.clone(),
                    });
                }
                if tree.get(member_id).is_none() {
                    return Err(CommandError::Tree(TreeError::UnknownItem(
                        member_id.clone(),
                    )));
                }
                seen.insert(member_id.clone(), ());
            }

            let parent_idx = match parent {
                Some(p_id) => Some(
                    tree.get(p_id)
                        .ok_or_else(|| TreeError::UnknownItem(p_id.clone()))?,
                ),
                None => None,
            };

            let group_item = Item {
                id: id.clone(),
                item_type: ItemType::Group,
                props: IndexMap::new(),
                z: None,
                pivot: None,
                anims: Vec::new(),
                children: Vec::new(),
            };
            tree.insert(group_item, parent_idx, *z_index)?;

            for member_id in items {
                tree.move_item(member_id, Some(id.as_str()), None)?;
            }
            Ok(())
        }
        Command::Animate { id, anim } => {
            let idx = tree
                .get(id)
                .ok_or_else(|| TreeError::UnknownItem(id.clone()))?;
            if let Some(node) = tree.node_mut(idx) {
                node.anims.push(anim.clone());
            }
            Ok(())
        }
        Command::FollowPath {
            id,
            items,
            path,
            at,
            dur,
            ease,
            orient,
            orient_offset_deg,
            offset,
            loop_mode,
            cycles,
            stagger,
        } => {
            let mut targets: Vec<String> = Vec::new();
            if let Some(single) = id {
                targets.push(single.clone());
            }
            targets.extend(items.iter().cloned());
            if targets.is_empty() {
                return Err(CommandError::EmptyGroup("follow_path".to_owned()));
            }
            let base_at_s = match at {
                Some(TimingOffset::Seconds(s)) => Some(*s),
                None => Some(0.0),
                Some(TimingOffset::Relative(_)) => None,
            };
            let step_stagger = stagger.unwrap_or(0.0);
            for (i, target_id) in targets.iter().enumerate() {
                let idx = tree
                    .get(target_id)
                    .ok_or_else(|| TreeError::UnknownItem(target_id.clone()))?;
                let computed_at = match base_at_s {
                    Some(s) => Some(TimingOffset::Seconds(s + (i as f64) * step_stagger)),
                    None => at.clone(),
                };
                let anim = Animation {
                    preset: None,
                    track: None,
                    at: computed_at,
                    dur: Some(dur.unwrap_or(1.0)),
                    ease: ease.clone(),
                    stagger: *stagger,
                    follow_path: Some(FollowPathSpec {
                        path: path.clone(),
                        orient: *orient,
                        orient_offset_deg: *orient_offset_deg,
                        offset: *offset,
                        loop_mode: *loop_mode,
                        cycles: cycles.unwrap_or(1.0),
                    }),
                    motion: None,
                };
                if let Some(node) = tree.node_mut(idx) {
                    node.anims.push(anim);
                }
            }
            Ok(())
        }
        Command::Motion {
            id,
            items,
            motion,
            at,
            dur,
            ease,
            params,
            stagger,
        } => {
            let mut targets: Vec<String> = Vec::new();
            if let Some(single) = id {
                targets.push(single.clone());
            }
            targets.extend(items.iter().cloned());
            if targets.is_empty() {
                return Err(CommandError::EmptyGroup("motion".to_owned()));
            }
            let base_at_s = match at {
                Some(TimingOffset::Seconds(s)) => Some(*s),
                None => Some(0.0),
                Some(TimingOffset::Relative(_)) => None,
            };
            let step_stagger = stagger.unwrap_or(0.0);
            for (i, target_id) in targets.iter().enumerate() {
                let idx = tree
                    .get(target_id)
                    .ok_or_else(|| TreeError::UnknownItem(target_id.clone()))?;
                let computed_at = match base_at_s {
                    Some(s) => Some(TimingOffset::Seconds(s + (i as f64) * step_stagger)),
                    None => at.clone(),
                };
                let anim = Animation {
                    preset: None,
                    track: None,
                    at: computed_at,
                    dur: *dur,
                    ease: ease.clone(),
                    stagger: *stagger,
                    follow_path: None,
                    motion: Some(MotionSpec {
                        name: motion.clone(),
                        params: params.clone(),
                    }),
                };
                if let Some(node) = tree.node_mut(idx) {
                    node.anims.push(anim);
                }
            }
            Ok(())
        }
        Command::PathSet { .. }
        | Command::PathOp { .. }
        | Command::Transition { .. }
        | Command::FeelSet { .. }
        | Command::PackSet { .. }
        | Command::SceneAdd { .. }
        | Command::ThemeSet { .. }
        | Command::Component { .. }
        | Command::Captions { .. }
        | Command::Tool { .. } => Ok(()),
    }
}
