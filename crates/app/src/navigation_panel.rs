use crate::app_model::AppModel;
use crate::styled_button;
use domain::{Chapter, Folder, ChapterId, FolderId};
use gpui::*;
use gpui_component::{h_flex, v_flex, tree::{tree, TreeState, TreeItem, TreeEntry}, list::ListItem, IconName};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Represents a navigation item (either folder or chapter)
#[derive(Clone, Debug)]
pub enum NavigationItem {
    Folder {
        id: FolderId,
        title: String,
        parent_id: Option<FolderId>,
        order_index: i32,
        children: Vec<NavigationItemId>,
    },
    Chapter {
        id: ChapterId,
        title: String,
        parent_id: Option<FolderId>,
        order_index: i32,
    },
}

/// Unified ID for navigation items
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavigationItemId {
    Folder(FolderId),
    Chapter(ChapterId),
}

impl NavigationItemId {
    pub fn to_string(&self) -> String {
        match self {
            NavigationItemId::Folder(id) => id.0.to_string(),
            NavigationItemId::Chapter(id) => id.0.to_string(),
        }
    }
}

/// Tree structure for navigation items
#[derive(Clone, Debug)]
pub struct NavigationTree {
    items: HashMap<NavigationItemId, NavigationItem>,
    root_items: Vec<NavigationItemId>,
    expanded: HashSet<FolderId>,
}

impl NavigationTree {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            root_items: Vec::new(),
            expanded: HashSet::new(),
        }
    }

    pub fn from_folders_and_chapters(
        folders: &[Folder],
        chapters: &[Chapter],
        expanded: &HashSet<FolderId>,
    ) -> Self {
        let mut tree = Self {
            items: HashMap::new(),
            root_items: Vec::new(),
            expanded: expanded.clone(),
        };

        // Add all folders
        for folder in folders {
            let id = NavigationItemId::Folder(folder.id);
            tree.items.insert(id, NavigationItem::Folder {
                id: folder.id,
                title: folder.title.clone(),
                parent_id: folder.parent_folder_id,
                order_index: folder.order_index,
                children: Vec::new(),
            });
        }

        // Add all chapters
        for chapter in chapters {
            let id = NavigationItemId::Chapter(chapter.id);
            tree.items.insert(id, NavigationItem::Chapter {
                id: chapter.id,
                title: chapter.title.clone(),
                parent_id: chapter.folder_id,
                order_index: chapter.order_index,
            });
        }

        // Build parent-child relationships
        for folder in folders {
            let folder_id = NavigationItemId::Folder(folder.id);
            
            // Find child folders
            let mut child_folders: Vec<(NavigationItemId, i32)> = folders
                .iter()
                .filter(|f| f.parent_folder_id == Some(folder.id))
                .map(|f| (NavigationItemId::Folder(f.id), f.order_index))
                .collect();
            child_folders.sort_by_key(|(_, idx)| *idx);

            // Find child chapters
            let mut child_chapters: Vec<(NavigationItemId, i32)> = chapters
                .iter()
                .filter(|c| c.folder_id == Some(folder.id))
                .map(|c| (NavigationItemId::Chapter(c.id), c.order_index))
                .collect();
            child_chapters.sort_by_key(|(_, idx)| *idx);

            // Combine and sort (folders first, then chapters)
            let children: Vec<NavigationItemId> = child_folders
                .into_iter()
                .map(|(id, _)| id)
                .chain(child_chapters.into_iter().map(|(id, _)| id))
                .collect();

            if let Some(NavigationItem::Folder { children: ref mut c, .. }) = tree.items.get_mut(&folder_id) {
                *c = children;
            }
        }

        // Build root items (folders first, then chapters)
        let mut root_folders: Vec<(NavigationItemId, i32)> = folders
            .iter()
            .filter(|f| f.parent_folder_id.is_none())
            .map(|f| (NavigationItemId::Folder(f.id), f.order_index))
            .collect();
        root_folders.sort_by_key(|(_, idx)| *idx);

        let mut root_chapters: Vec<(NavigationItemId, i32)> = chapters
            .iter()
            .filter(|c| c.folder_id.is_none())
            .map(|c| (NavigationItemId::Chapter(c.id), c.order_index))
            .collect();
        root_chapters.sort_by_key(|(_, idx)| *idx);

        tree.root_items = root_folders
            .into_iter()
            .map(|(id, _)| id)
            .chain(root_chapters.into_iter().map(|(id, _)| id))
            .collect();

        tree
    }

    pub fn get(&self, id: &NavigationItemId) -> Option<&NavigationItem> {
        self.items.get(id)
    }

    pub fn get_folder(&self, id: FolderId) -> Option<&NavigationItem> {
        self.items.get(&NavigationItemId::Folder(id))
    }

    pub fn get_chapter(&self, id: ChapterId) -> Option<&NavigationItem> {
        self.items.get(&NavigationItemId::Chapter(id))
    }

    pub fn is_expanded(&self, folder_id: FolderId) -> bool {
        self.expanded.contains(&folder_id)
    }

    pub fn children(&self, id: &NavigationItemId) -> &[NavigationItemId] {
        match self.items.get(id) {
            Some(NavigationItem::Folder { children, .. }) => children,
            _ => &[],
        }
    }

    pub fn root_items(&self) -> &[NavigationItemId] {
        &self.root_items
    }

    /// Check if a folder is an ancestor of another folder
    pub fn is_ancestor_of(&self, ancestor_id: FolderId, descendant_id: FolderId) -> bool {
        let mut current = Some(descendant_id);
        while let Some(folder_id) = current {
            if folder_id == ancestor_id {
                return true;
            }
            current = match self.get_folder(folder_id) {
                Some(NavigationItem::Folder { parent_id, .. }) => *parent_id,
                _ => break,
            };
        }
        false
    }

    /// Get the title for an item
    pub fn title(&self, id: &NavigationItemId) -> Option<String> {
        match self.get(id) {
            Some(NavigationItem::Folder { title, .. }) => Some(title.clone()),
            Some(NavigationItem::Chapter { title, .. }) => Some(title.clone()),
            None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    Before, // as sibling before target
    Into,   // as child of target
    After,  // as sibling after target
}

#[derive(Clone, Debug)]
pub struct DropTarget {
    pub target_id: NavigationItemId,
    pub kind: DropKind,
}

#[derive(Clone, Debug)]
pub struct DraggingState {
    pub node_id: NavigationItemId,
    pub drop_target: Option<DropTarget>,
}

#[derive(Clone, Debug)]
pub struct MouseDownState {
    pub node_id: NavigationItemId,
    pub position: gpui::Point<f32>,
}

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
    tree_state: Option<Entity<TreeState>>,
    dragging: Option<DraggingState>,
    mouse_down: Option<MouseDownState>,
    just_finished_drag: bool,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            tree_state: None,
            dragging: None,
            mouse_down: None,
            just_finished_drag: false,
        }
    }

    /// Record mouse down for potential drag
    fn record_mouse_down(&mut self, node_id: NavigationItemId, position: gpui::Point<f32>) {
        self.mouse_down = Some(MouseDownState {
            node_id,
            position,
        });
    }

    /// Check if mouse has moved enough to start dragging, and start drag if so
    fn check_and_start_drag(&mut self, current_position: gpui::Point<f32>) -> bool {
        const DRAG_THRESHOLD: f32 = 5.0; // pixels
        
        if let Some(mouse_down) = &self.mouse_down {
            let dx = current_position.x - mouse_down.position.x;
            let dy = current_position.y - mouse_down.position.y;
            let distance = (dx * dx + dy * dy).sqrt();
            
            if distance > DRAG_THRESHOLD {
                // Start dragging
                self.dragging = Some(DraggingState {
                    node_id: mouse_down.node_id,
                    drop_target: None,
                });
                self.mouse_down = None; // Clear mouse down state
                return true;
            }
        }
        false
    }

    /// Cancel mouse down state (e.g., on mouse up without drag)
    fn cancel_mouse_down(&mut self) {
        self.mouse_down = None;
    }

    /// Update drag hover state based on cursor position over a row
    fn update_drag_hover_on_row(
        &mut self,
        row_node_id: NavigationItemId,
        local_y: f32,
        row_height: f32,
        tree: &NavigationTree,
        cx: &mut Context<Self>,
    ) {
        let drag_node_id = if let Some(drag) = &self.dragging {
            drag.node_id
        } else {
            return;
        };

        // Can't drop on itself
        if drag_node_id == row_node_id {
            if let Some(drag) = &mut self.dragging {
                drag.drop_target = None;
            }
            return;
        }

        // Check if row_node_id is a folder
        let is_row_folder = matches!(row_node_id, NavigationItemId::Folder(_));

        // Can't drop into own descendants (only applies to folders)
        if is_row_folder {
            if let (NavigationItemId::Folder(drag_folder_id), NavigationItemId::Folder(row_folder_id)) = (drag_node_id, row_node_id) {
                if tree.is_ancestor_of(drag_folder_id, row_folder_id) {
                    if let Some(drag) = &mut self.dragging {
                        drag.drop_target = None;
                    }
                    return;
                }
            }
        }

        // Compute drop zone based on cursor position
        let top = row_height * 0.25;
        let bottom = row_height * 0.75;

        let kind = if local_y < top {
            DropKind::Before
        } else if local_y > bottom {
            DropKind::After
        } else {
            // Into - only valid for folders
            if is_row_folder {
                DropKind::Into
            } else {
                // If hovering over middle of a chapter, default to After
                DropKind::After
            }
        };

        // Auto-expand folder when hovering over it during drag
        if is_row_folder {
            if let NavigationItemId::Folder(folder_id) = row_node_id {
                let app_model = self.app_model.clone();
                app_model.update(cx, |app, _| {
                    if let Some(open_book) = app.active_book_mut() {
                        // Expand the folder if it's not already expanded
                        if !open_book.expanded_folders.contains(&folder_id) {
                            open_book.expanded_folders.insert(folder_id);
                        }
                    }
                });
            }
        }

        if let Some(drag) = &mut self.dragging {
            drag.drop_target = Some(DropTarget {
                target_id: row_node_id,
                kind,
            });
        }
    }

    /// Recalculate order_index for a list of folders, assigning sequential values starting from 0
    fn recalculate_folder_order_indices(folders: &mut [Folder]) {
        for (index, folder) in folders.iter_mut().enumerate() {
            folder.order_index = index as i32;
        }
    }

    /// Recalculate order_index for a list of chapters, assigning sequential values starting from 0
    fn recalculate_chapter_order_indices(chapters: &mut [Chapter]) {
        for (index, chapter) in chapters.iter_mut().enumerate() {
            chapter.order_index = index as i32;
        }
    }

    /// Finish the drag operation and update the domain model
    fn finish_drag(&mut self, cx: &mut Context<Self>) {
        // Clear mouse down state if it exists
        self.mouse_down = None;
        
        let Some(drag) = self.dragging.take() else {
            return;
        };
        
        // Mark that we just finished a drag to prevent click handler from firing
        self.just_finished_drag = true;

        let Some(drop) = drag.drop_target else {
            // No valid destination hovered
            return;
        };

        let dragged_id = drag.node_id;
        let app_model = self.app_model.clone();

        app_model.update(cx, |app, _| {
            if let Some(open_book) = app.active_book_mut() {
                // Build navigation tree for easier manipulation
                let tree = NavigationTree::from_folders_and_chapters(
                    &open_book.folders,
                    &open_book.chapters,
                    &open_book.expanded_folders,
                );

                // Determine new parent and position based on drop target
                let (new_parent_id, insert_index) = match drop.kind {
                    DropKind::Into => {
                        // Dropping into target folder
                        if let NavigationItemId::Folder(target_folder_id) = drop.target_id {
                            let children = tree.children(&drop.target_id);
                            (Some(target_folder_id), children.len())
                        } else {
                            return; // Can only drop into folders
                        }
                    }
                    DropKind::Before | DropKind::After => {
                        // Dropping before/after target
                        let target_parent = match tree.get(&drop.target_id) {
                            Some(NavigationItem::Folder { parent_id, .. }) => *parent_id,
                            Some(NavigationItem::Chapter { parent_id, .. }) => *parent_id,
                            None => return,
                        };

                        // Get siblings at the target's parent level
                        let siblings: Vec<NavigationItemId> = if let Some(parent_id) = target_parent {
                            tree.children(&NavigationItemId::Folder(parent_id)).to_vec()
                        } else {
                            tree.root_items().to_vec()
                        };

                        // Find target position
                        let target_pos = siblings.iter()
                            .position(|&id| id == drop.target_id)
                            .unwrap_or(siblings.len());

                        let insert_pos = match drop.kind {
                            DropKind::Before => target_pos,
                            DropKind::After => target_pos + 1,
                            DropKind::Into => unreachable!(),
                        };

                        (target_parent, insert_pos)
                    }
                };

                // Handle the drag operation based on item type
                match dragged_id {
                    NavigationItemId::Folder(dragged_folder_id) => {
                        let mut dragged_folder = match open_book.folders.iter().find(|f| f.id == dragged_folder_id) {
                            Some(f) => f.clone(),
                            None => return,
                        };

                        let old_parent_id = dragged_folder.parent_folder_id;
                        dragged_folder.parent_folder_id = new_parent_id;

                        // Get all folders with the same new parent (excluding dragged folder)
                        let mut siblings: Vec<Folder> = open_book.folders.iter()
                            .filter(|f| f.id != dragged_folder_id && f.parent_folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        siblings.sort_by_key(|f| f.order_index);

                        // Insert at the correct position
                        let insert_idx = insert_index.min(siblings.len());
                        siblings.insert(insert_idx, dragged_folder);

                        // Recalculate order indices
                        Self::recalculate_folder_order_indices(&mut siblings);

                        // Update all affected folders
                        for folder in &siblings {
                            if let Err(e) = open_book.doc.set_folder(folder) {
                                eprintln!("Failed to update folder: {}", e);
                            }
                        }

                        // Update folders in old parent location
                        if let Some(old_parent) = old_parent_id {
                            let mut old_siblings: Vec<Folder> = open_book.folders.iter()
                                .filter(|f| f.id != dragged_folder_id && f.parent_folder_id == Some(old_parent))
                                .cloned()
                                .collect();
                            old_siblings.sort_by_key(|f| f.order_index);
                            Self::recalculate_folder_order_indices(&mut old_siblings);
                            for folder in &old_siblings {
                                if let Err(e) = open_book.doc.set_folder(folder) {
                                    eprintln!("Failed to update folder: {}", e);
                                }
                            }
                        } else {
                            // Was root, update root folders
                            let mut root_folders: Vec<Folder> = open_book.folders.iter()
                                .filter(|f| f.id != dragged_folder_id && f.parent_folder_id.is_none())
                                .cloned()
                                .collect();
                            root_folders.sort_by_key(|f| f.order_index);
                            Self::recalculate_folder_order_indices(&mut root_folders);
                            for folder in &root_folders {
                                if let Err(e) = open_book.doc.set_folder(folder) {
                                    eprintln!("Failed to update folder: {}", e);
                                }
                            }
                        }
                    }
                    NavigationItemId::Chapter(dragged_chapter_id) => {
                        let mut dragged_chapter = match open_book.chapters.iter().find(|c| c.id == dragged_chapter_id) {
                            Some(c) => c.clone(),
                            None => return,
                        };

                        let old_folder_id = dragged_chapter.folder_id;
                        dragged_chapter.folder_id = new_parent_id;

                        // Get all chapters with the same new folder (excluding dragged chapter)
                        let mut siblings: Vec<Chapter> = open_book.chapters.iter()
                            .filter(|c| c.id != dragged_chapter_id && c.folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        siblings.sort_by_key(|c| c.order_index);

                        // Insert at the correct position
                        let insert_idx = insert_index.min(siblings.len());
                        siblings.insert(insert_idx, dragged_chapter);

                        // Recalculate order indices
                        Self::recalculate_chapter_order_indices(&mut siblings);

                        // Update all affected chapters
                        for chapter in &siblings {
                            if let Err(e) = open_book.doc.set_chapter(chapter) {
                                eprintln!("Failed to update chapter: {}", e);
                            }
                        }

                        // Update chapters in old folder location
                        if let Some(old_folder) = old_folder_id {
                            let mut old_siblings: Vec<Chapter> = open_book.chapters.iter()
                                .filter(|c| c.id != dragged_chapter_id && c.folder_id == Some(old_folder))
                                .cloned()
                                .collect();
                            old_siblings.sort_by_key(|c| c.order_index);
                            Self::recalculate_chapter_order_indices(&mut old_siblings);
                            for chapter in &old_siblings {
                                if let Err(e) = open_book.doc.set_chapter(chapter) {
                                    eprintln!("Failed to update chapter: {}", e);
                                }
                            }
                        } else {
                            // Was root, update root chapters
                            let mut root_chapters: Vec<Chapter> = open_book.chapters.iter()
                                .filter(|c| c.id != dragged_chapter_id && c.folder_id.is_none())
                                .cloned()
                                .collect();
                            root_chapters.sort_by_key(|c| c.order_index);
                            Self::recalculate_chapter_order_indices(&mut root_chapters);
                            for chapter in &root_chapters {
                                if let Err(e) = open_book.doc.set_chapter(chapter) {
                                    eprintln!("Failed to update chapter: {}", e);
                                }
                            }
                        }
                    }
                }

                // Refresh to update cache
                if let Err(e) = open_book.refresh() {
                    eprintln!("Failed to refresh after drag: {}", e);
                }

                // Auto-expand target folder if drop was Into
                if drop.kind == DropKind::Into {
                    if let NavigationItemId::Folder(target_folder_id) = drop.target_id {
                        open_book.expanded_folders.insert(target_folder_id);
                    }
                }

                // Save snapshot
                if let Err(e) = open_book.save_snapshot() {
                    eprintln!("Failed to save snapshot: {}", e);
                }
            }
        });
    }

    fn build_tree_items(
        &self,
        tree: &NavigationTree,
        drag_state: Option<&DraggingState>,
    ) -> Vec<TreeItem> {
        let dragged_id = drag_state.map(|d| d.node_id);
        let drop_target = drag_state.and_then(|d| d.drop_target.as_ref());

        fn build_tree_recursive(
            parent_id: Option<FolderId>,
            tree: &NavigationTree,
            dragged_id: Option<NavigationItemId>,
            drop_target: Option<&DropTarget>,
        ) -> Vec<TreeItem> {
            let mut items = Vec::new();

            // Get children for this parent
            let children: Vec<NavigationItemId> = if let Some(parent) = parent_id {
                tree.children(&NavigationItemId::Folder(parent)).to_vec()
            } else {
                tree.root_items().to_vec()
            };

            // Build list of items to display (excluding dragged item if it's being dragged)
            let mut display_items: Vec<NavigationItemId> = children
                .iter()
                .filter(|&&id| Some(id) != dragged_id)
                .copied()
                .collect();

            // Insert dragged item at the correct position if there's a drop target
            if let (Some(dragged), Some(drop)) = (dragged_id, drop_target) {
                // Check if we should insert the dragged item here
                let should_insert = match drop.kind {
                    DropKind::Into => {
                        // Insert into this folder if it's the target
                        if let NavigationItemId::Folder(target_folder_id) = drop.target_id {
                            Some(target_folder_id) == parent_id
                        } else {
                            false
                        }
                    }
                    DropKind::Before | DropKind::After => {
                        // Insert if target is a sibling in this parent
                        children.contains(&drop.target_id)
                    }
                };

                if should_insert {
                    let insert_pos = match drop.kind {
                        DropKind::Into => display_items.len(), // Append to end
                        DropKind::Before => {
                            display_items.iter()
                                .position(|&id| id == drop.target_id)
                                .unwrap_or(display_items.len())
                        }
                        DropKind::After => {
                            display_items.iter()
                                .position(|&id| id == drop.target_id)
                                .map(|pos| pos + 1)
                                .unwrap_or(display_items.len())
                        }
                    };
                    let insert_idx = insert_pos.min(display_items.len());
                    display_items.insert(insert_idx, dragged);
                }
            }

            // Build TreeItems from display_items
            for item_id in display_items {
                match item_id {
                    NavigationItemId::Folder(folder_id) => {
                        if let Some(NavigationItem::Folder { children: _child_ids, .. }) = tree.get(&item_id) {
                            let child_items = build_tree_recursive(
                                Some(folder_id),
                                tree,
                                dragged_id,
                                drop_target,
                            );
                            let is_expanded = tree.is_expanded(folder_id);
                            let title = tree.title(&item_id).unwrap_or_default();
                            items.push(
                                TreeItem::new(folder_id.0.to_string(), title)
                                    .expanded(is_expanded)
                                    .children(child_items)
                            );
                        }
                    }
                    NavigationItemId::Chapter(chapter_id) => {
                        let title = tree.title(&item_id).unwrap_or_default();
                        items.push(
                            TreeItem::new(chapter_id.0.to_string(), title)
                        );
                    }
                }
            }

            items
        }

        build_tree_recursive(None, tree, dragged_id, drop_target)
    }

}

impl Render for NavigationPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Store self as Entity for use in closures
        let panel_entity = cx.entity();
        let app = self.app_model.read(cx);
        let active_book = app.active_book();

        if let Some(book) = active_book {
            let expanded_folders = &book.expanded_folders;
            let active_chapter_id = book.active_chapter_id;
            let book_title = book.book.title.clone();
            let book_id = book.book.id; // Extract before dropping borrow
            
            // Build navigation tree
            let nav_tree = NavigationTree::from_folders_and_chapters(
                &book.folders,
                &book.chapters,
                expanded_folders,
            );
            
            // Build tree items (with drag state for live preview)
            let tree_items = self.build_tree_items(&nav_tree, self.dragging.as_ref());
            
            // Release the read borrow before doing mutable operations
            drop(app);
            
            // Initialize or update tree state
            let tree_state = if let Some(state) = &self.tree_state {
                // Update existing tree state
                state.update(cx, |state, cx| {
                    state.set_items(tree_items, cx);
                });
                state.clone()
            } else {
                // Create new tree state
                let state = cx.new(|cx| {
                    TreeState::new(cx).items(tree_items)
                });
                self.tree_state = Some(state.clone());
                state
            };

            // Store references for the render closure
            let app_model = self.app_model.clone();
            let nav_tree_clone = nav_tree.clone();

            v_flex()
                .w_full()
                .size_full()
                .gap_0()
                .child(
                    // Explorer header with actions
                    h_flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .child("EXPLORER")
                        .child(
                            // Action buttons
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    // New folder button
                                    styled_button::icon_button_simple("new_folder_header")
                                        .child(IconName::Folder)
                                        .on_click({
                                            let app_model = app_model.clone();
                                            move |_, _, cx| {
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        let folder_id = domain::FolderId::new();
                                                        
                                                        // Calculate order_index (max + 1, or 0 if no folders)
                                                        let folders = &open_book.folders;
                                                        let order_index = folders
                                                            .iter()
                                                            .filter(|f| f.parent_folder_id.is_none()) // Only root folders
                                                            .map(|f| f.order_index)
                                                            .max()
                                                            .map(|max| max + 1)
                                                            .unwrap_or(0);
                                                        
                                                        let folder = Folder {
                                                            id: folder_id,
                                                            book_id: open_book.book.id,
                                                            parent_folder_id: None,
                                                            title: "New Folder".to_string(),
                                                            order_index,
                                                        };
                                                        
                                                        if let Err(e) = open_book.doc.set_folder(&folder) {
                                                            eprintln!("Failed to create folder: {}", e);
                                                            return;
                                                        }
                                                        
                                                        // Refresh to update cache
                                                        if let Err(e) = open_book.refresh() {
                                                            eprintln!("Failed to refresh folders: {}", e);
                                                            return;
                                                        }
                                                        
                                                        // Auto-expand the new folder
                                                        open_book.expanded_folders.insert(folder_id);
                                                        
                                                        // Save snapshot
                                                        if let Err(e) = open_book.save_snapshot() {
                                                            eprintln!("Failed to save snapshot: {}", e);
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                )
                                .child(
                                    // New chapter button
                                    styled_button::icon_button_simple("new_chapter_header")
                                        .child(IconName::Plus)
                                        .on_click({
                                            let app_model = app_model.clone();
                                            move |_, _, cx| {
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        let chapter_id = domain::ChapterId::new();
                                                        let now = chrono::Utc::now();
                                                        
                                                        let chapters = &open_book.chapters;
                                                        let order_index = chapters
                                                            .iter()
                                                            .map(|c| c.order_index)
                                                            .max()
                                                            .map(|max| max + 1)
                                                            .unwrap_or(0);
                                                        
                                                        let chapter = Chapter {
                                                            id: chapter_id,
                                                            book_id: open_book.book.id,
                                                            folder_id: None,
                                                            title: "New Chapter".to_string(),
                                                            order_index,
                                                            ytext_key: domain::BookDoc::chapter_text_key(chapter_id),
                                                            created_at: now,
                                                            updated_at: now,
                                                        };
                                                        
                                                        if let Err(e) = open_book.doc.set_chapter(&chapter) {
                                                            eprintln!("Failed to create chapter: {}", e);
                                                            return;
                                                        }
                                                        
                                                        if let Err(e) = open_book.refresh() {
                                                            eprintln!("Failed to refresh chapters: {}", e);
                                                            return;
                                                        }
                                                        
                                                        open_book.active_chapter_id = Some(chapter_id);
                                                        
                                                        if let Err(e) = open_book.save_snapshot() {
                                                            eprintln!("Failed to save snapshot: {}", e);
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                )
                        )
                )
                .child({
                    // Book title / root - make it a drop target
                    // Note: Root doesn't have a NavigationItemId, so we handle it specially in finish_drag
                    h_flex()
                        .items_center()
                        .px_3()
                        .gap_2()
                        .size_full()
                        .child(IconName::Folder)
                        .child(
                            div()
                                .child(book_title.clone())
                        )
                })
                .child(
                    // Tree view container
                    div()
                        .size_full()
                        .on_mouse_up(MouseButton::Left, {
                            let panel_entity = panel_entity.clone();
                            move |_, _, cx| {
                                panel_entity.update(cx, |panel, cx| {
                                    // If we were dragging, finish it
                                    if panel.dragging.is_some() {
                                        panel.finish_drag(cx);
                                    } else {
                                        // Otherwise just cancel mouse down
                                        panel.cancel_mouse_down();
                                    }
                                });
                            }
                        })
                        .child({
                            // Read drag state directly from self (we're already in render method)
                            let current_drag_state = self.dragging.clone();
                            tree(&tree_state, {
                                let app_model = app_model.clone();
                                let nav_tree = nav_tree_clone.clone();
                                let active_chapter_id = active_chapter_id;
                                let drag_state = current_drag_state;
                                move |ix, entry: &TreeEntry, selected, _window, _cx| {
                                    let item = entry.item();
                                    let item_id_str = &item.id;
                                    let depth = entry.depth();
                                    let is_folder = entry.is_folder();
                                    let is_expanded = entry.is_expanded();
                                    
                                    // Parse item ID to NavigationItemId - use is_folder from TreeEntry to determine type
                                    let item_id = if let Ok(uuid) = Uuid::parse_str(item_id_str) {
                                        if is_folder {
                                            NavigationItemId::Folder(FolderId(uuid))
                                        } else {
                                            NavigationItemId::Chapter(ChapterId(uuid))
                                        }
                                    } else {
                                        // Fallback - shouldn't happen
                                        return ListItem::new(ix).child(div().child("Invalid ID"));
                                    };
                                    
                                    // Get label from nav_tree (for display), but use item.label as fallback
                                    let label = nav_tree.title(&item_id).unwrap_or_else(|| item.label.to_string());
                                    let (is_active, icon) = match item_id {
                                        NavigationItemId::Folder(_) => (false, IconName::Folder),
                                        NavigationItemId::Chapter(chapter_id) => {
                                            (active_chapter_id == Some(chapter_id), IconName::File)
                                        }
                                    };
                                    
                                    // Row height for drag calculations
                                    const ROW_HEIGHT: f32 = 24.0;
                                    
                                    let panel_entity_clone = panel_entity.clone();
                                    let item_id_str_clone = item_id_str.clone();
                                    
                                    // Check if this item is being dragged
                                    let is_being_dragged = drag_state.as_ref()
                                        .map(|drag| {
                                            // Compare by string ID since we don't have the dragged NavigationItemId here
                                            drag.node_id.to_string() == item_id_str.as_str()
                                        })
                                        .unwrap_or(false);
                                    
                                    // Build ListItem with visual indicator when being dragged
                                    let list_item = ListItem::new(ix)
                                        .selected(selected || is_active)
                                        .pl(px(16.) * depth as f32 + px(12.))
                                        .opacity(if is_being_dragged { 0.5 } else { 1.0 });
                                    
                                    list_item
                                        .on_click({
                                            let item_id_str = item_id_str_clone.clone();
                                            let app_model = app_model.clone();
                                            let panel_entity = panel_entity_clone.clone();
                                            move |_, _, cx| {
                                                // Check if we just finished a drag - if so, don't process click
                                                let just_finished = panel_entity.read(cx).just_finished_drag;
                                                if just_finished {
                                                    panel_entity.update(cx, |panel, _| {
                                                        panel.just_finished_drag = false; // Clear the flag
                                                    });
                                                    return;
                                                }
                                                
                                                // Parse fresh from string to avoid stale state
                                                if let Ok(uuid) = Uuid::parse_str(&item_id_str) {
                                                    // Read fresh state to determine if it's a folder
                                                    let app = app_model.read(cx);
                                                    if let Some(book) = app.active_book() {
                                                        let folder_id = FolderId(uuid);
                                                        if book.folders.iter().any(|f| f.id == folder_id) {
                                                            // It's a folder - toggle expansion
                                                            drop(app);
                                                            app_model.update(cx, |app, _| {
                                                                if let Some(open_book) = app.active_book_mut() {
                                                                    if open_book.expanded_folders.contains(&folder_id) {
                                                                        open_book.expanded_folders.remove(&folder_id);
                                                                    } else {
                                                                        open_book.expanded_folders.insert(folder_id);
                                                                    }
                                                                }
                                                            });
                                                            return;
                                                        }
                                                    }
                                                    
                                                    // Try chapter
                                                    let chapter_id = ChapterId(uuid);
                                                    let app = app_model.read(cx);
                                                    if let Some(book) = app.active_book() {
                                                        if book.chapters.iter().any(|c| c.id == chapter_id) {
                                                            // It's a chapter - set as active
                                                            drop(app);
                                                            app_model.update(cx, |app, _| {
                                                                let _ = app.set_active_chapter(chapter_id);
                                                            });
                                                        }
                                                    }
                                                }
                                            }
                                        })
                                        .child(
                                            div()
                                                .on_mouse_down(MouseButton::Left, {
                                                    let item_id = item_id;
                                                    let panel_entity = panel_entity_clone.clone();
                                                    move |ev, _, cx| {
                                                        panel_entity.update(cx, |panel, cx| {
                                                            // Record mouse down position for potential drag
                                                            let position = gpui::Point {
                                                                x: ev.position.x.into(),
                                                                y: ev.position.y.into(),
                                                            };
                                                            panel.record_mouse_down(item_id, position);
                                                            cx.notify();
                                                        });
                                                    }
                                                })
                                                .on_mouse_move({
                                                    let item_id = item_id;
                                                    let nav_tree_move = nav_tree.clone();
                                                    let panel_entity = panel_entity_clone.clone();
                                                    move |ev, _window, cx| {
                                                        panel_entity.update(cx, |panel, cx| {
                                                            // Convert position to f32
                                                            let position = gpui::Point {
                                                                x: ev.position.x.into(),
                                                                y: ev.position.y.into(),
                                                            };
                                                            // Check if we should start dragging
                                                            let started_drag = panel.check_and_start_drag(position);
                                                            
                                                            if started_drag || panel.dragging.is_some() {
                                                                // We're dragging - update drag hover state
                                                                // Use position.y directly and convert to f32
                                                                let local_y: f32 = ev.position.y.into();
                                                                let local_y = local_y % ROW_HEIGHT;
                                                                
                                                                panel.update_drag_hover_on_row(
                                                                    item_id,
                                                                    local_y,
                                                                    ROW_HEIGHT,
                                                                    &nav_tree_move,
                                                                    cx,
                                                                );
                                                            }
                                                            // Notify to trigger re-render for visual feedback
                                                            cx.notify();
                                                        });
                                                    }
                                                })
                                                .on_mouse_up(MouseButton::Left, {
                                                    let panel_entity = panel_entity_clone.clone();
                                                    move |_, _, cx| {
                                                        panel_entity.update(cx, |panel, cx| {
                                                            // If we were dragging, finish the drag
                                                            if panel.dragging.is_some() {
                                                                panel.finish_drag(cx);
                                                            } else {
                                                                // Just cancel mouse down - click handler will fire if it was a click
                                                                panel.cancel_mouse_down();
                                                            }
                                                        });
                                                    }
                                                })
                                                .child(
                                                    h_flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .w_full()
                                                        .child(
                                                            // Folder icon (open/closed) or spacer for chapters
                                                            if is_folder {
                                                                // Show folder icon - use open folder when expanded, closed when collapsed
                                                                if is_expanded {
                                                                    IconName::FolderOpen.into_any_element()
                                                                } else {
                                                                    IconName::Folder.into_any_element()
                                                                }
                                                            } else {
                                                                div().into_any_element()
                                                            }
                                                        )
                                                        .child(
                                                            // File icon for chapters (folders already have icon above)
                                                            if !is_folder {
                                                                icon.into_any_element()
                                                            } else {
                                                                div().into_any_element()
                                                            }
                                                        )
                                                        .child(
                                                            // Label
                                                            div()
                                                                .child(label)
                                                        )
                                                )
                                        )
                                }
                            })
                        })
                )
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child("No book open")
        }
    }
}


