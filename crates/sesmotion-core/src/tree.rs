//! Arena-backed scene item tree with parent/child links, z-order, and unique ID enforcement.

use crate::schema::{Anchor, Animation, Item, ItemType};
use indexmap::IndexMap;
use serde_json::Value;
use std::fmt;

/// Handle to an item stored in a [`SceneTree`] arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemIndex(usize);

impl ItemIndex {
    /// Returns the raw arena slot index.
    #[must_use]
    pub const fn raw(self) -> usize {
        self.0
    }
}

/// Errors returned by [`SceneTree`] operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeError {
    /// Item ID is empty or not valid `snake_case`.
    InvalidId(String),
    /// An item with this ID already exists in the tree.
    DuplicateId(String),
    /// No item with this ID exists in the tree.
    UnknownItem(String),
    /// Target parent is not a `group` item.
    NotAGroup(String),
    /// Moving an item into itself or one of its descendants would create a cycle.
    CycleDetected {
        /// Item being moved.
        item: String,
        /// Target parent ID.
        target_parent: String,
    },
    /// Requested z-order index is out of bounds.
    InvalidZOrder {
        /// Requested index.
        index: usize,
        /// Current sibling count.
        len: usize,
    },
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => {
                write!(f, "invalid item id '{id}': must be non-empty snake_case")
            }
            Self::DuplicateId(id) => write!(f, "duplicate item id '{id}'"),
            Self::UnknownItem(id) => write!(f, "unknown item '{id}'"),
            Self::NotAGroup(id) => write!(f, "item '{id}' is not a group"),
            Self::CycleDetected {
                item,
                target_parent,
            } => write!(
                f,
                "cannot move '{item}' into '{target_parent}': would create a cycle"
            ),
            Self::InvalidZOrder { index, len } => {
                write!(f, "z-order index {index} out of bounds for {len} siblings")
            }
        }
    }
}

impl std::error::Error for TreeError {}

/// Single node in a [`SceneTree`] arena.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemNode {
    /// Unique `snake_case` item identifier.
    pub id: String,
    /// Item type.
    pub item_type: ItemType,
    /// Item properties.
    pub props: IndexMap<String, Value>,
    /// Reserved depth coordinate.
    pub z: Option<f64>,
    /// Reserved pivot anchor.
    pub pivot: Option<Anchor>,
    /// Animations attached to this item.
    pub anims: Vec<Animation>,
    /// Parent node index, or `None` if top-level.
    pub parent: Option<ItemIndex>,
    /// Ordered child indices (back-to-front z-order).
    pub children: Vec<ItemIndex>,
}

/// Arena-backed item tree with deterministic z-order and O(1) ID lookup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneTree {
    nodes: Vec<Option<ItemNode>>,
    free_list: Vec<usize>,
    roots: Vec<ItemIndex>,
    by_id: IndexMap<String, ItemIndex>,
}

impl SceneTree {
    /// Creates an empty [`SceneTree`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a [`SceneTree`] from a slice of schema [`Item`]s.
    ///
    /// # Errors
    /// Returns [`TreeError`] if any ID is invalid/duplicate or a non-group has children.
    pub fn from_items(items: &[Item]) -> Result<Self, TreeError> {
        let mut tree = Self::new();
        for item in items {
            tree.insert(item.clone(), None, None)?;
        }
        Ok(tree)
    }

    /// Exports the tree back to schema [`Item`]s, preserving z-order and hierarchy.
    #[must_use]
    pub fn to_items(&self) -> Vec<Item> {
        self.roots
            .iter()
            .filter_map(|&idx| self.export_node(idx))
            .collect()
    }

    fn export_node(&self, idx: ItemIndex) -> Option<Item> {
        let node = self.node(idx)?;
        let children = node
            .children
            .iter()
            .filter_map(|&c| self.export_node(c))
            .collect();
        Some(Item {
            id: node.id.clone(),
            item_type: node.item_type,
            props: node.props.clone(),
            z: node.z,
            pivot: node.pivot,
            anims: node.anims.clone(),
            children,
        })
    }

    /// Returns the number of live items in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Returns `true` if the tree contains no items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Returns the ordered top-level root indices (back-to-front z-order).
    #[must_use]
    pub fn roots(&self) -> &[ItemIndex] {
        &self.roots
    }

    /// Looks up an [`ItemIndex`] by its string ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<ItemIndex> {
        self.by_id.get(id).copied()
    }

    /// Returns a reference to the [`ItemNode`] at `idx`, if live.
    #[must_use]
    pub fn node(&self, idx: ItemIndex) -> Option<&ItemNode> {
        self.nodes.get(idx.0).and_then(Option::as_ref)
    }

    /// Returns a mutable reference to the [`ItemNode`] at `idx`, if live.
    pub fn node_mut(&mut self, idx: ItemIndex) -> Option<&mut ItemNode> {
        self.nodes.get_mut(idx.0).and_then(Option::as_mut)
    }

    /// Inserts an [`Item`] (and any nested children) under `parent` at optional `z_index`.
    ///
    /// # Errors
    /// Returns [`TreeError`] on invalid/duplicate ID, non-group parent, or out-of-bounds `z_index`.
    pub fn insert(
        &mut self,
        item: Item,
        parent: Option<ItemIndex>,
        z_index: Option<usize>,
    ) -> Result<ItemIndex, TreeError> {
        self.validate_subtree_for_insert(&item, parent)?;
        self.insert_validated(item, parent, z_index)
    }

    fn validate_subtree_for_insert(
        &self,
        item: &Item,
        parent: Option<ItemIndex>,
    ) -> Result<(), TreeError> {
        if let Some(p_idx) = parent {
            let p_node = self
                .node(p_idx)
                .ok_or_else(|| TreeError::UnknownItem(format!("index:{}", p_idx.0)))?;
            if p_node.item_type != ItemType::Group {
                return Err(TreeError::NotAGroup(p_node.id.clone()));
            }
        }
        if !item.children.is_empty() && item.item_type != ItemType::Group {
            return Err(TreeError::NotAGroup(item.id.clone()));
        }

        let mut seen = IndexMap::new();
        self.validate_ids_recursive(item, &mut seen)
    }

    fn validate_ids_recursive(
        &self,
        item: &Item,
        seen: &mut IndexMap<String, ()>,
    ) -> Result<(), TreeError> {
        if !is_valid_snake_case(&item.id) {
            return Err(TreeError::InvalidId(item.id.clone()));
        }
        if self.by_id.contains_key(&item.id) || seen.contains_key(&item.id) {
            return Err(TreeError::DuplicateId(item.id.clone()));
        }
        seen.insert(item.id.clone(), ());

        if !item.children.is_empty() && item.item_type != ItemType::Group {
            return Err(TreeError::NotAGroup(item.id.clone()));
        }
        for child in &item.children {
            self.validate_ids_recursive(child, seen)?;
        }
        Ok(())
    }

    fn insert_validated(
        &mut self,
        item: Item,
        parent: Option<ItemIndex>,
        z_index: Option<usize>,
    ) -> Result<ItemIndex, TreeError> {
        let sibling_len = match parent {
            Some(p_idx) => self.node(p_idx).map_or(0, |n| n.children.len()),
            None => self.roots.len(),
        };
        let insert_pos = match z_index {
            Some(pos) if pos > sibling_len => {
                return Err(TreeError::InvalidZOrder {
                    index: pos,
                    len: sibling_len,
                });
            }
            Some(pos) => pos,
            None => sibling_len,
        };

        let idx = self.alloc_slot(ItemNode {
            id: item.id.clone(),
            item_type: item.item_type,
            props: item.props,
            z: item.z,
            pivot: item.pivot,
            anims: item.anims,
            parent,
            children: Vec::new(),
        });
        self.by_id.insert(item.id, idx);

        match parent {
            Some(p_idx) => {
                if let Some(p_node) = self.node_mut(p_idx) {
                    p_node.children.insert(insert_pos, idx);
                }
            }
            None => self.roots.insert(insert_pos, idx),
        }

        for child in item.children {
            self.insert_validated(child, Some(idx), None)?;
        }

        Ok(idx)
    }

    fn alloc_slot(&mut self, node: ItemNode) -> ItemIndex {
        if let Some(slot) = self.free_list.pop() {
            self.nodes[slot] = Some(node);
            ItemIndex(slot)
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(node));
            ItemIndex(slot)
        }
    }

    /// Removes an item and all its descendants, returning the removed [`Item`] subtree.
    ///
    /// # Errors
    /// Returns [`TreeError::UnknownItem`] if `id` does not exist.
    pub fn remove(&mut self, id: &str) -> Result<Item, TreeError> {
        let idx = self
            .get(id)
            .ok_or_else(|| TreeError::UnknownItem(id.to_owned()))?;
        let parent = self.node(idx).and_then(|n| n.parent);

        match parent {
            Some(p_idx) => {
                if let Some(p_node) = self.node_mut(p_idx) {
                    p_node.children.retain(|&c| c != idx);
                }
            }
            None => self.roots.retain(|&r| r != idx),
        }

        let exported = self
            .export_node(idx)
            .ok_or_else(|| TreeError::UnknownItem(id.to_owned()))?;
        self.free_subtree(idx);
        Ok(exported)
    }

    fn free_subtree(&mut self, idx: ItemIndex) {
        let children = self
            .node(idx)
            .map(|n| n.children.clone())
            .unwrap_or_default();
        for child in children {
            self.free_subtree(child);
        }
        if let Some(node) = self.nodes[idx.0].take() {
            self.by_id.shift_remove(&node.id);
            self.free_list.push(idx.0);
        }
    }

    /// Moves `id` to `new_parent` (or root if `None`) at optional `z_index`.
    ///
    /// # Errors
    /// Returns [`TreeError`] if `id` or `new_parent` is unknown, `new_parent` is not a group,
    /// moving would create a cycle, or `z_index` is out of bounds.
    pub fn move_item(
        &mut self,
        id: &str,
        new_parent: Option<&str>,
        z_index: Option<usize>,
    ) -> Result<(), TreeError> {
        let idx = self
            .get(id)
            .ok_or_else(|| TreeError::UnknownItem(id.to_owned()))?;

        let target_parent_idx = match new_parent {
            Some(p_id) => {
                let p_idx = self
                    .get(p_id)
                    .ok_or_else(|| TreeError::UnknownItem(p_id.to_owned()))?;
                let p_node = self
                    .node(p_idx)
                    .ok_or_else(|| TreeError::UnknownItem(p_id.to_owned()))?;
                if p_node.item_type != ItemType::Group {
                    return Err(TreeError::NotAGroup(p_id.to_owned()));
                }
                if self.is_ancestor_or_self(idx, p_idx) {
                    return Err(TreeError::CycleDetected {
                        item: id.to_owned(),
                        target_parent: p_id.to_owned(),
                    });
                }
                Some(p_idx)
            }
            None => None,
        };

        let old_parent = self.node(idx).and_then(|n| n.parent);

        // Validate z_index against target sibling list (excluding `idx` if same parent).
        let target_len = match target_parent_idx {
            Some(p_idx) => self.node(p_idx).map_or(0, |n| {
                if old_parent == Some(p_idx) {
                    n.children.len().saturating_sub(1)
                } else {
                    n.children.len()
                }
            }),
            None => {
                if old_parent.is_none() {
                    self.roots.len().saturating_sub(1)
                } else {
                    self.roots.len()
                }
            }
        };

        let insert_pos = match z_index {
            Some(pos) if pos > target_len => {
                return Err(TreeError::InvalidZOrder {
                    index: pos,
                    len: target_len,
                });
            }
            Some(pos) => pos,
            None => target_len,
        };

        // Detach from old parent.
        match old_parent {
            Some(p_idx) => {
                if let Some(p_node) = self.node_mut(p_idx) {
                    p_node.children.retain(|&c| c != idx);
                }
            }
            None => self.roots.retain(|&r| r != idx),
        }

        // Attach to new parent.
        if let Some(node) = self.node_mut(idx) {
            node.parent = target_parent_idx;
        }
        match target_parent_idx {
            Some(p_idx) => {
                if let Some(p_node) = self.node_mut(p_idx) {
                    p_node.children.insert(insert_pos, idx);
                }
            }
            None => self.roots.insert(insert_pos, idx),
        }

        Ok(())
    }

    fn is_ancestor_or_self(&self, candidate_ancestor: ItemIndex, node: ItemIndex) -> bool {
        let mut cur = Some(node);
        while let Some(c) = cur {
            if c == candidate_ancestor {
                return true;
            }
            cur = self.node(c).and_then(|n| n.parent);
        }
        false
    }

    /// Returns all live item indices in back-to-front depth-first z-order.
    #[must_use]
    pub fn z_order_dfs(&self) -> Vec<ItemIndex> {
        let mut out = Vec::with_capacity(self.len());
        for &root in &self.roots {
            self.collect_dfs(root, &mut out);
        }
        out
    }

    fn collect_dfs(&self, idx: ItemIndex, out: &mut Vec<ItemIndex>) {
        out.push(idx);
        if let Some(node) = self.node(idx) {
            for &child in &node.children {
                self.collect_dfs(child, out);
            }
        }
    }
}

/// Validates that an identifier is non-empty lowercase `snake_case`.
#[must_use]
pub fn is_valid_snake_case(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('_')
        && !id.ends_with('_')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
