//! Atomic command batches, rollback, snapshots, undo/redo, and scene diffing.

use crate::commands::{apply_command, Command, CommandError};
use serde::{Deserialize, Serialize};
use sesmotion_core::{ItemIndex, ItemRegistry, ItemType, SceneTree};

/// A single difference between two [`SceneTree`] snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DiffEntry {
    /// An item was added.
    Added {
        /// Item ID.
        id: String,
        /// Item type.
        #[serde(rename = "type")]
        item_type: ItemType,
    },
    /// An item was removed.
    Removed {
        /// Item ID.
        id: String,
        /// Item type.
        #[serde(rename = "type")]
        item_type: ItemType,
    },
    /// An existing item was modified.
    Modified {
        /// Item ID.
        id: String,
        /// Property keys whose values changed, were added, or were removed.
        changed_props: Vec<String>,
        /// Whether the item's parent changed.
        parent_changed: bool,
        /// Whether the item's z-order position within its parent changed.
        z_order_changed: bool,
    },
}

/// Computes a deterministic list of differences between `before` and `after`.
#[must_use]
pub fn diff_trees(before: &SceneTree, after: &SceneTree) -> Vec<DiffEntry> {
    let mut diffs = Vec::new();

    for idx in before.z_order_dfs() {
        let Some(b_node) = before.node(idx) else {
            continue;
        };
        let Some(a_idx) = after.get(&b_node.id) else {
            diffs.push(DiffEntry::Removed {
                id: b_node.id.clone(),
                item_type: b_node.item_type,
            });
            continue;
        };
        let Some(a_node) = after.node(a_idx) else {
            continue;
        };

        let mut changed_props = Vec::new();
        for (k, v) in &b_node.props {
            if a_node.props.get(k) != Some(v) {
                changed_props.push(k.clone());
            }
        }
        for k in a_node.props.keys() {
            if !b_node.props.contains_key(k) {
                changed_props.push(k.clone());
            }
        }

        let b_parent = b_node
            .parent
            .and_then(|p| before.node(p).map(|n| n.id.as_str()));
        let a_parent = a_node
            .parent
            .and_then(|p| after.node(p).map(|n| n.id.as_str()));
        let parent_changed = b_parent != a_parent;

        let b_z = sibling_index(before, idx);
        let a_z = sibling_index(after, a_idx);
        let z_order_changed = !parent_changed && b_z != a_z;

        if !changed_props.is_empty() || parent_changed || z_order_changed {
            diffs.push(DiffEntry::Modified {
                id: b_node.id.clone(),
                changed_props,
                parent_changed,
                z_order_changed,
            });
        }
    }

    for idx in after.z_order_dfs() {
        let Some(a_node) = after.node(idx) else {
            continue;
        };
        if before.get(&a_node.id).is_none() {
            diffs.push(DiffEntry::Added {
                id: a_node.id.clone(),
                item_type: a_node.item_type,
            });
        }
    }

    diffs
}

fn sibling_index(tree: &SceneTree, idx: ItemIndex) -> Option<usize> {
    let node = tree.node(idx)?;
    let siblings = match node.parent {
        Some(p_idx) => tree.node(p_idx)?.children.as_slice(),
        None => tree.roots(),
    };
    siblings.iter().position(|&c| c == idx)
}

/// Transactional scene store with snapshot-based undo, redo, and diffing.
#[derive(Debug, Clone)]
pub struct TransactionHistory {
    current: SceneTree,
    registry: ItemRegistry,
    snapshots: Vec<SceneTree>,
    cursor: usize,
}

impl TransactionHistory {
    /// Creates a new [`TransactionHistory`] starting from `initial` tree state.
    #[must_use]
    pub fn new(initial: SceneTree, registry: ItemRegistry) -> Self {
        let snapshots = vec![initial.clone()];
        Self {
            current: initial,
            registry,
            snapshots,
            cursor: 0,
        }
    }

    /// Returns a reference to the current [`SceneTree`].
    #[must_use]
    pub fn tree(&self) -> &SceneTree {
        &self.current
    }

    /// Returns a reference to the [`ItemRegistry`].
    #[must_use]
    pub fn registry(&self) -> &ItemRegistry {
        &self.registry
    }

    /// Returns the total number of stored snapshots.
    #[must_use]
    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    /// Returns the index of the active snapshot.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Applies a batch of commands atomically.
    ///
    /// If any command fails, the scene state is rolled back completely and no snapshot is recorded.
    ///
    /// # Errors
    /// Returns [`CommandError`] on the first failing command.
    pub fn apply_batch(&mut self, commands: &[Command]) -> Result<Vec<DiffEntry>, CommandError> {
        let mut working = self.current.clone();
        for cmd in commands {
            apply_command(&mut working, &self.registry, cmd)?;
        }

        let diff = diff_trees(&self.current, &working);
        self.current = working.clone();
        self.snapshots.truncate(self.cursor + 1);
        self.snapshots.push(working);
        self.cursor = self.snapshots.len() - 1;
        Ok(diff)
    }

    /// Undoes the most recent committed batch, returning `false` if already at the initial snapshot.
    pub fn undo(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.current = self.snapshots[self.cursor].clone();
        true
    }

    /// Redoes a previously undone batch, returning `false` if at the latest snapshot.
    pub fn redo(&mut self) -> bool {
        if self.cursor + 1 >= self.snapshots.len() {
            return false;
        }
        self.cursor += 1;
        self.current = self.snapshots[self.cursor].clone();
        true
    }

    /// Computes the diff between two snapshot indices `a` and `b`, if both exist.
    #[must_use]
    pub fn diff_snapshots(&self, a: usize, b: usize) -> Option<Vec<DiffEntry>> {
        let snap_a = self.snapshots.get(a)?;
        let snap_b = self.snapshots.get(b)?;
        Some(diff_trees(snap_a, snap_b))
    }
}
