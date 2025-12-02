use crate::app_model::AppModel;
use crate::styled_button;
use domain::{Chapter, Folder};
use gpui::*;
use gpui_component::{h_flex, v_flex, tree::{tree, TreeState, TreeItem, TreeEntry}, list::ListItem, IconName};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    Before, // as sibling before target
    Into,   // as child of target
    After,  // as sibling after target
}

#[derive(Clone, Debug)]
pub struct DropTarget {
    pub target_id: String,
    pub kind: DropKind,
}

#[derive(Clone, Debug)]
pub struct DraggingState {
    pub node_id: String,
    pub drop_target: Option<DropTarget>,
}

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
    tree_state: Option<Entity<TreeState>>,
    dragging: Option<DraggingState>,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            tree_state: None,
            dragging: None,
        }
    }

}

impl NavigationPanel {
    /// Check if a folder is an ancestor of another folder
    /// Returns false if either ID is a chapter (chapters can't have children)
    fn is_ancestor_of(
        &self,
        ancestor_id: &str,
        descendant_id: &str,
        folders: &[Folder],
    ) -> bool {
        // Parse IDs
        let ancestor_uuid = match Uuid::parse_str(ancestor_id) {
            Ok(uuid) => domain::FolderId(uuid),
            Err(_) => return false,
        };
        let descendant_uuid = match Uuid::parse_str(descendant_id) {
            Ok(uuid) => domain::FolderId(uuid),
            Err(_) => return false,
        };

        // Build folder map for quick lookup
        let folder_map: HashMap<domain::FolderId, &Folder> = folders
            .iter()
            .map(|f| (f.id, f))
            .collect();

        // Walk up the parent chain from descendant
        let mut current_id = descendant_uuid;
        while let Some(folder) = folder_map.get(&current_id) {
            if let Some(parent_id) = folder.parent_folder_id {
                if parent_id == ancestor_uuid {
                    return true;
                }
                current_id = parent_id;
            } else {
                break;
            }
        }
        false
    }

    /// Start dragging a node
    fn start_drag(&mut self, node_id: String) {
        self.dragging = Some(DraggingState {
            node_id,
            drop_target: None,
        });
    }

    /// Update drag hover state based on cursor position over a row
    fn update_drag_hover_on_row(
        &mut self,
        row_node_id: &str,
        local_y: f32,
        row_height: f32,
        folders: &[Folder],
        _chapters: &[Chapter],
    ) {
        let drag_node_id = if let Some(drag) = &self.dragging {
            drag.node_id.clone()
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

        // Check if row_node_id is a folder or chapter
        let is_row_folder = if let Ok(uuid) = Uuid::parse_str(row_node_id) {
            let folder_id = domain::FolderId(uuid);
            folders.iter().any(|f| f.id == folder_id)
        } else {
            false
        };

        // Can't drop into own descendants (only applies to folders)
        if is_row_folder && self.is_ancestor_of(&drag_node_id, row_node_id, folders) {
            if let Some(drag) = &mut self.dragging {
                drag.drop_target = None;
            }
            return;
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

        if let Some(drag) = &mut self.dragging {
            drag.drop_target = Some(DropTarget {
                target_id: row_node_id.to_string(),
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
        let Some(drag) = self.dragging.take() else {
            return;
        };

        let Some(drop) = drag.drop_target else {
            // No valid destination hovered
            return;
        };

        let node_id = drag.node_id.clone();
        let app_model = self.app_model.clone();

        app_model.update(cx, |app, _| {
            if let Some(open_book) = app.active_book_mut() {
                // Parse the dragged node ID
                let dragged_uuid = match Uuid::parse_str(&node_id) {
                    Ok(uuid) => uuid,
                    Err(_) => return,
                };

                // Parse target ID
                let target_uuid = match Uuid::parse_str(&drop.target_id) {
                    Ok(uuid) => uuid,
                    Err(_) => return,
                };

                // Determine if dragged node is a folder or chapter
                let dragged_folder_id = domain::FolderId(dragged_uuid);
                let dragged_chapter_id = domain::ChapterId(dragged_uuid);
                let is_dragged_folder = open_book.folders.iter().any(|f| f.id == dragged_folder_id);
                let is_dragged_chapter = open_book.chapters.iter().any(|c| c.id == dragged_chapter_id);

                if !is_dragged_folder && !is_dragged_chapter {
                    return;
                }

                // Determine if target is a folder or chapter
                let target_folder_id = domain::FolderId(target_uuid);
                let target_chapter_id = domain::ChapterId(target_uuid);
                let is_target_folder = open_book.folders.iter().any(|f| f.id == target_folder_id);
                let is_target_chapter = open_book.chapters.iter().any(|c| c.id == target_chapter_id);

                // Handle folder drag
                if is_dragged_folder {
                    let mut dragged_folder = match open_book.folders.iter().find(|f| f.id == dragged_folder_id) {
                        Some(f) => f.clone(),
                        None => return,
                    };

                    let old_parent_id = dragged_folder.parent_folder_id;

                    // Determine new parent based on DropKind
                    let new_parent_id = match drop.kind {
                        DropKind::Into => {
                            if !is_target_folder {
                                return; // Can only drop into folders
                            }
                            Some(target_folder_id)
                        }
                        DropKind::Before | DropKind::After => {
                            if is_target_folder {
                                // Get target folder's parent
                                open_book.folders.iter()
                                    .find(|f| f.id == target_folder_id)
                                    .and_then(|f| f.parent_folder_id)
                            } else if is_target_chapter {
                                // Get target chapter's folder parent
                                open_book.chapters.iter()
                                    .find(|c| c.id == target_chapter_id)
                                    .and_then(|c| c.folder_id)
                            } else {
                                return;
                            }
                        }
                    };

                    // Get all folders with the same new parent (excluding dragged folder)
                    let mut siblings: Vec<Folder> = open_book.folders.iter()
                        .filter(|f| f.id != dragged_folder_id && f.parent_folder_id == new_parent_id)
                        .cloned()
                        .collect();
                    
                    // Sort by order_index to maintain order
                    siblings.sort_by_key(|f| f.order_index);

                    // Determine insert position
                    let insert_index = match drop.kind {
                        DropKind::Into => siblings.len(), // Append to end
                        DropKind::Before | DropKind::After => {
                            if is_target_folder {
                                // Find target folder's position in siblings
                                siblings.iter()
                                    .position(|f| f.id == target_folder_id)
                                    .map(|pos| {
                                        if drop.kind == DropKind::Before { pos } else { pos + 1 }
                                    })
                                    .unwrap_or(siblings.len())
                            } else if is_target_chapter {
                                // Target is a chapter - position folder relative to chapter's visual position
                                // Since folders appear before chapters in the tree, we need to calculate
                                // where the folder should go based on the chapter's order_index
                                
                                // Get the target chapter's order_index
                                let target_chapter_order = open_book.chapters.iter()
                                    .find(|c| c.id == target_chapter_id)
                                    .map(|c| c.order_index)
                                    .unwrap_or(0);
                                
                                // Find position: count folders that should come before this chapter
                                // We'll insert the folder so it appears right before/after the chapter visually
                                // Since folders come first, we want to position it at the end of folders
                                // but adjust based on whether we're dropping before or after
                                
                                // Count folders that have order_index less than the chapter's order_index
                                // This approximates the visual position
                                let mut insert_pos = 0;
                                for folder in &siblings {
                                    // If folder's order_index suggests it comes before the chapter, count it
                                    // We'll insert after folders that come before the chapter
                                    if folder.order_index < target_chapter_order {
                                        insert_pos += 1;
                                    } else {
                                        break;
                                    }
                                }
                                
                                // Adjust based on drop kind
                                match drop.kind {
                                    DropKind::Before => insert_pos, // Insert before chapters
                                    DropKind::After => insert_pos + 1, // Insert after, but still before chapters
                                    DropKind::Into => unreachable!(),
                                }
                            } else {
                                siblings.len()
                            }
                        }
                    };

                    // Update folder parent
                    dragged_folder.parent_folder_id = new_parent_id;
                    
                    // Insert at the correct position
                    let insert_idx = insert_index.min(siblings.len());
                    siblings.insert(insert_idx, dragged_folder);
                    
                    // Recalculate order indices for siblings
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
                // Handle chapter drag
                else if is_dragged_chapter {
                    let mut dragged_chapter = match open_book.chapters.iter().find(|c| c.id == dragged_chapter_id) {
                        Some(c) => c.clone(),
                        None => return,
                    };

                    let old_folder_id = dragged_chapter.folder_id;

                    // Determine new folder based on DropKind
                    let new_folder_id = match drop.kind {
                        DropKind::Into => {
                            if !is_target_folder {
                                return; // Can only drop into folders
                            }
                            Some(target_folder_id)
                        }
                        DropKind::Before | DropKind::After => {
                            if is_target_chapter {
                                // Get target chapter's folder parent
                                open_book.chapters.iter()
                                    .find(|c| c.id == target_chapter_id)
                                    .and_then(|c| c.folder_id)
                            } else if is_target_folder {
                                // Get target folder's parent (chapters go into the folder's parent)
                                open_book.folders.iter()
                                    .find(|f| f.id == target_folder_id)
                                    .and_then(|f| f.parent_folder_id)
                            } else {
                                return;
                            }
                        }
                    };

                    // Get all chapters with the same new folder (excluding dragged chapter)
                    let mut siblings: Vec<Chapter> = open_book.chapters.iter()
                        .filter(|c| c.id != dragged_chapter_id && c.folder_id == new_folder_id)
                        .cloned()
                        .collect();
                    
                    // Sort by order_index to maintain order
                    siblings.sort_by_key(|c| c.order_index);

                    // Determine insert position
                    let insert_index = match drop.kind {
                        DropKind::Into => siblings.len(), // Append to end
                        DropKind::Before | DropKind::After => {
                            if is_target_chapter {
                                // Find target chapter's position in siblings
                                siblings.iter()
                                    .position(|c| c.id == target_chapter_id)
                                    .map(|pos| {
                                        if drop.kind == DropKind::Before { pos } else { pos + 1 }
                                    })
                                    .unwrap_or(siblings.len())
                            } else {
                                // For folders, append to end (simplified)
                                siblings.len()
                            }
                        }
                    };

                    // Update chapter folder
                    dragged_chapter.folder_id = new_folder_id;
                    
                    // Insert at the correct position
                    let insert_idx = insert_index.min(siblings.len());
                    siblings.insert(insert_idx, dragged_chapter);
                    
                    // Recalculate order indices for siblings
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

                // Refresh to update cache
                if let Err(e) = open_book.refresh() {
                    eprintln!("Failed to refresh after drag: {}", e);
                }

                // Auto-expand target folder if drop was Into
                if drop.kind == DropKind::Into && is_target_folder {
                    open_book.expanded_folders.insert(target_folder_id);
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
        folders: &[Folder],
        chapters: &[Chapter],
        expanded_folders: &std::collections::HashSet<domain::FolderId>,
    ) -> Vec<TreeItem> {
        // Build folder map
        let folder_map: HashMap<domain::FolderId, &Folder> = folders
            .iter()
            .map(|f| (f.id, f))
            .collect();

        // Group chapters by folder
        let mut chapters_by_folder: HashMap<Option<domain::FolderId>, Vec<&Chapter>> = HashMap::new();
        for chapter in chapters {
            chapters_by_folder
                .entry(chapter.folder_id)
                .or_insert_with(Vec::new)
                .push(chapter);
        }

        // Build tree recursively
        fn build_tree_recursive(
            parent_id: Option<domain::FolderId>,
            folders: &[Folder],
            folder_map: &HashMap<domain::FolderId, &Folder>,
            chapters_by_folder: &HashMap<Option<domain::FolderId>, Vec<&Chapter>>,
            expanded_folders: &std::collections::HashSet<domain::FolderId>,
        ) -> Vec<TreeItem> {
            let mut items = Vec::new();

            // Add child folders
            let mut child_folders: Vec<&Folder> = folders
                .iter()
                .filter(|f| f.parent_folder_id == parent_id)
                .collect();
            child_folders.sort_by_key(|f| f.order_index);

            for folder in child_folders {
                let children = build_tree_recursive(
                    Some(folder.id),
                    folders,
                    folder_map,
                    chapters_by_folder,
                    expanded_folders,
                );
                let is_expanded = expanded_folders.contains(&folder.id);
                items.push(
                    TreeItem::new(
                        folder.id.0.to_string(),
                        folder.title.clone(),
                    )
                    .expanded(is_expanded)
                    .children(children)
                );
            }

            // Add chapters in this folder
            if let Some(chapters) = chapters_by_folder.get(&parent_id) {
                let mut sorted_chapters: Vec<&Chapter> = chapters.iter().copied().collect();
                sorted_chapters.sort_by_key(|c| c.order_index);
                for chapter in sorted_chapters {
                    items.push(
                        TreeItem::new(
                            chapter.id.0.to_string(),
                            chapter.title.clone(),
                        )
                    );
                }
            }

            items
        }

        build_tree_recursive(None, folders, &folder_map, &chapters_by_folder, expanded_folders)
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
            
            // Build tree items and maps first
            let tree_items = self.build_tree_items(&book.folders, &book.chapters, expanded_folders);
            let folders_map: HashMap<domain::FolderId, Folder> = book.folders.iter().cloned().map(|f| (f.id, f)).collect();
            let chapters_map: HashMap<domain::ChapterId, Chapter> = book.chapters.iter().cloned().map(|c| (c.id, c)).collect();
            let folders_vec = book.folders.clone();
            let chapters_vec = book.chapters.clone();
            
            // Release the read borrow before doing mutable operations
            let _ = app;
            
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
                .child(
                    // Book title / root
                    h_flex()
                        .items_center()
                        .px_3()
                        .gap_2()
                        .child(IconName::Folder)
                        .child(
                            div()
                                .child(book_title.clone())
                        )
                )
                .child(
                    // Tree view container with mouse up handler
                    div()
                        .size_full()
                        .on_mouse_up(MouseButton::Left, {
                            let panel_entity = panel_entity.clone();
                            move |_, _, cx| {
                                panel_entity.update(cx, |panel, cx| {
                                    panel.finish_drag(cx);
                                });
                            }
                        })
                        .child({
                            // Read drag state directly from self (we're already in render method)
                            let current_drag_state = self.dragging.clone();
                            
                            tree(&tree_state, {
                                let app_model = app_model.clone();
                                let folders_map = folders_map.clone();
                                let chapters_map = chapters_map.clone();
                                let active_chapter_id = active_chapter_id;
                                let drag_state = current_drag_state;
                                move |ix, entry: &TreeEntry, selected, _window, _cx| {
                                    let item = entry.item();
                                    let item_id = &item.id;
                                    let depth = entry.depth();
                                    let is_folder = entry.is_folder();
                                    let is_expanded = entry.is_expanded();
                                    
                                    // Determine if this is a folder or chapter and get the appropriate data
                                    // Try to parse as UUID and check if it's a folder or chapter
                                    let (is_active, icon, label) = if let Ok(uuid) = Uuid::parse_str(item_id) {
                                        // Try folder first
                                        let folder_id = domain::FolderId(uuid);
                                        if let Some(folder) = folders_map.get(&folder_id) {
                                            let is_active = false; // Folders are never "active" in the same way
                                            let icon = IconName::Folder;
                                            let label = folder.title.clone();
                                            (is_active, icon, label)
                                        } else {
                                            // Try chapter
                                            let chapter_id = domain::ChapterId(uuid);
                                            if let Some(chapter) = chapters_map.get(&chapter_id) {
                                                // Check if this is the active chapter
                                                let is_active = active_chapter_id == Some(chapter_id);
                                                let icon = IconName::File;
                                                let label = chapter.title.clone();
                                                (is_active, icon, label)
                                            } else {
                                                // Fallback to item label
                                                (false, IconName::File, item.label.to_string())
                                            }
                                        }
                                    } else {
                                        // Fallback to item label
                                        (false, IconName::File, item.label.to_string())
                                    };
                                    
                                    // Check drag state for visual feedback
                                    let item_id_str = item_id.as_str();
                                    let (is_being_dragged, is_drop_target, drop_kind_opt) = if let Some(drag) = &drag_state {
                                        let dragged = drag.node_id.as_str() == item_id_str;
                                        let (is_target, kind) = if let Some(dt) = &drag.drop_target {
                                            (dt.target_id.as_str() == item_id_str, Some(dt.kind))
                                        } else {
                                            (false, None)
                                        };
                                        (dragged, is_target, kind)
                                    } else {
                                        (false, false, None)
                                    };
                                    
                                    // Handle click for expand/collapse and selection
                                    let app_model_clone = app_model.clone();
                                    let item_id_clone = item_id.clone();
                                    
                                    // Row height for drag calculations
                                    const ROW_HEIGHT: f32 = 24.0;
                                    
                                    let panel_entity_clone = panel_entity.clone();
                                    
                                    // Build ListItem with conditional background
                                    // Only set background if there's a drag state to show
                                    let list_item = if is_being_dragged {
                                        // This item is being dragged - make it semi-transparent blue
                                        // Using RGBA format: 0xRRGGBBAA where AA is alpha
                                        ListItem::new(ix)
                                            .selected(selected || is_active)
                                            .pl(px(16.) * depth as f32 + px(12.))
                                            .bg(rgb(0x007acc80)) // Blue with ~50% opacity
                                    } else if is_drop_target {
                                        // This is a drop target - highlight based on drop kind
                                        let color = match drop_kind_opt {
                                            // Green = "Into" (dropping inside/into a folder)
                                            Some(DropKind::Into) => rgb(0x00ff0040), // Green for "into" 
                                            // Red/Orange = "Before/After" (dropping as sibling before/after)
                                            Some(DropKind::Before) | Some(DropKind::After) => rgb(0xff000040), // Red for "before/after"
                                            None => rgb(0x00000000), // Transparent fallback
                                        };
                                        ListItem::new(ix)
                                            .selected(selected || is_active)
                                            .pl(px(16.) * depth as f32 + px(12.))
                                            .bg(color)
                                    } else {
                                        // No drag state - use default (no background override)
                                        ListItem::new(ix)
                                            .selected(selected || is_active)
                                            .pl(px(16.) * depth as f32 + px(12.))
                                    };
                                    
                                    list_item
                                        .on_click({
                                            let item_id = item_id_clone.clone();
                                            let app_model = app_model_clone.clone();
                                            move |_, _, cx| {
                                                if let Ok(uuid) = Uuid::parse_str(&item_id) {
                                                    // Try folder first
                                                    let folder_id = domain::FolderId(uuid);
                                                    let app = app_model.read(cx);
                                                    if let Some(book) = app.active_book() {
                                                        if book.folders.iter().any(|f| f.id == folder_id) {
                                                            // It's a folder - toggle expansion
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
                                                    let chapter_id = domain::ChapterId(uuid);
                                                    let app = app_model.read(cx);
                                                    if let Some(book) = app.active_book() {
                                                        if book.chapters.iter().any(|c| c.id == chapter_id) {
                                                            // It's a chapter - set as active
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
                                                    let item_id = item_id_clone.clone();
                                                    let panel_entity = panel_entity_clone.clone();
                                                    move |_, _, cx| {
                                                        panel_entity.update(cx, |panel, cx| {
                                                            panel.start_drag(item_id.to_string());
                                                            cx.notify();
                                                        });
                                                    }
                                                })
                                                .on_mouse_move({
                                                    let item_id = item_id_clone.clone();
                                                    let folders_vec = folders_vec.clone();
                                                    let chapters_vec = chapters_vec.clone();
                                                    let panel_entity = panel_entity_clone.clone();
                                                    move |ev, _window, cx| {
                                                        // Use position.y directly and convert to f32
                                                        let local_y: f32 = ev.position.y.into();
                                                        let local_y = local_y % ROW_HEIGHT;
                                                        
                                                        panel_entity.update(cx, |panel, cx| {
                                                            panel.update_drag_hover_on_row(
                                                                &item_id,
                                                                local_y,
                                                                ROW_HEIGHT,
                                                                &folders_vec,
                                                                &chapters_vec,
                                                            );
                                                            // Notify to trigger re-render for visual feedback
                                                            cx.notify();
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


