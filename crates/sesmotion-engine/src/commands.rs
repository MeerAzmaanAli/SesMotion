//! Scene editing commands (`add`, `set`, `remove`, `move`, `group`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sesmotion_core::{
    is_valid_snake_case, Anchor, Animation, Item, ItemRegistry, ItemType, PropError, SceneTree,
    StructuredError, Transition, TreeError,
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
    /// Switches the project theme.
    ThemeSet {
        /// Theme name (e.g. `"default_dark"`, `"default_light"`).
        theme: String,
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
        Command::SceneAdd { .. } | Command::ThemeSet { .. } | Command::Tool { .. } => Ok(()),
    }
}
