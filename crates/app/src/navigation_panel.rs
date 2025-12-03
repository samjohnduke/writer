use crate::app_model::AppModel;
use crate::styled_button;
use domain::{Chapter, Folder, ChapterId, FolderId};
use gpui::*;
use gpui_component::{
    h_flex, v_flex, 
    tree::{tree, TreeState, TreeItem, TreeEntry}, 
    list::ListItem, 
    IconName,
    menu::{ContextMenuExt, PopupMenuItem},
};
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

            // Combine folders and chapters into a single sorted list by order_index
            let mut all_children: Vec<(NavigationItemId, i32)> = child_folders
                .into_iter()
                .chain(child_chapters.into_iter())
                .collect();
            all_children.sort_by_key(|(_, idx)| *idx);
            
            let children: Vec<NavigationItemId> = all_children
                .into_iter()
                .map(|(id, _)| id)
                .collect();

            if let Some(NavigationItem::Folder { children: ref mut c, .. }) = tree.items.get_mut(&folder_id) {
                *c = children;
            }
        }

        // Build root items - combine folders and chapters, sort by order_index
        let mut root_items: Vec<(NavigationItemId, i32)> = folders
            .iter()
            .filter(|f| f.parent_folder_id.is_none())
            .map(|f| (NavigationItemId::Folder(f.id), f.order_index))
            .chain(
                chapters
                    .iter()
                    .filter(|c| c.folder_id.is_none())
                    .map(|c| (NavigationItemId::Chapter(c.id), c.order_index))
            )
            .collect();
        root_items.sort_by_key(|(_, idx)| *idx);

        tree.root_items = root_items
            .into_iter()
            .map(|(id, _)| id)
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
    pub mouse_position: gpui::Point<f32>,
    pub last_notify_position: gpui::Point<f32>,
    pub last_y_position: f32, // Track Y position for direction detection
    pub drag_direction: Option<bool>, // Some(true) = dragging up, Some(false) = dragging down, None = unknown
}

#[derive(Clone, Debug)]
pub struct MouseDownState {
    pub node_id: NavigationItemId,
    pub position: gpui::Point<f32>,
}

#[derive(Clone, Debug)]
pub struct FolderHoverState {
    pub folder_id: FolderId,
    pub hover_start_time: std::time::Instant,
}

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
    tree_state: Option<Entity<TreeState>>,
    dragging: Option<DraggingState>,
    mouse_down: Option<MouseDownState>,
    just_finished_drag: bool,
    folder_hover: Option<FolderHoverState>,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            tree_state: None,
            dragging: None,
            mouse_down: None,
            just_finished_drag: false,
            folder_hover: None,
        }
    }

    /// Find the next available number for a "New Folder" or "New Chapter" title
    /// Returns None if the base title (without number) is available, Some(n) if numbering is needed
    fn find_next_number_for_title(base_title: &str, existing_titles: &[String]) -> Option<usize> {
        use std::collections::HashSet;
        
        // Check if base title itself is used
        let base_title_used = existing_titles.iter().any(|t| t == base_title);
        
        // Collect all numbers used for this base title
        let mut used_numbers = HashSet::new();
        
        // Pattern: "New Folder 1", "New Folder 2", etc.
        let pattern = format!("{} ", base_title);
        for title in existing_titles {
            if title.starts_with(&pattern) {
                // Extract the number part
                let number_part = &title[pattern.len()..];
                if let Ok(num) = number_part.parse::<usize>() {
                    used_numbers.insert(num);
                }
            }
        }
        
        // If base title is not used, we can use it (return None)
        if !base_title_used {
            return None;
        }
        
        // Otherwise, find the first unused number starting from 1
        let mut num = 1;
        while used_numbers.contains(&num) {
            num += 1;
        }
        Some(num)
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
                // Determine initial direction based on movement
                let is_dragging_up = current_position.y < mouse_down.position.y;
                
                // Start dragging
                self.dragging = Some(DraggingState {
                    node_id: mouse_down.node_id,
                    drop_target: None,
                    mouse_position: current_position,
                    last_notify_position: current_position,
                    last_y_position: current_position.y,
                    drag_direction: Some(is_dragging_up),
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

    /// Update drag hover state based on position within row and hover time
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

        // Can't drop on itself - clear drop target if it's set to the dragged item
        if drag_node_id == row_node_id {
            // Clear drop target to prevent dropping on itself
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

        // For folders: use position within row to determine Before/After/Into
        // For chapters: use position within row to determine Before/After
        const ROW_HEIGHT: f32 = 24.0;
        let row_height = if row_height > 0.0 { row_height } else { ROW_HEIGHT };
        
        // Normalize local_y to be within [0, row_height]
        // If local_y is >= row_height, it means we're at or past the bottom, so clamp it
        let local_y_normalized = local_y.max(0.0).min(row_height);
        
        eprintln!("[update_drag_hover] Row: {:?}, local_y={:.2}, row_height={:.2}, normalized={:.2}", 
                 row_node_id, local_y, row_height, local_y_normalized);
        
        // Determine drop kind based on position within row
        // For folders: default to "Into" unless hovering in very top (Before) or very bottom (After)
        // For chapters: use position-based logic (top = Before, bottom = After)
        let kind = if is_row_folder {
            // For folders: default to "Into", only use Before/After at very edges
            if let NavigationItemId::Folder(folder_id) = row_node_id {
                const EXPAND_DELAY_MS: u64 = 600; // 600ms for auto-expand
                
                // Check if we're hovering over the same folder
                let should_start_timer = match &self.folder_hover {
                    Some(hover) => hover.folder_id != folder_id,
                    None => true,
                };
                
                if should_start_timer {
                    // Start or reset the hover timer
                    self.folder_hover = Some(FolderHoverState {
                        folder_id,
                        hover_start_time: std::time::Instant::now(),
                    });
                }
                
                // Auto-expand folder when hovering over it (with delay)
                if let Some(hover) = &self.folder_hover {
                    if hover.folder_id == folder_id {
                        let elapsed = hover.hover_start_time.elapsed();
                        if elapsed.as_millis() >= EXPAND_DELAY_MS as u128 {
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
                }
                
                // For folders: default to "Into" unless in very top 3% (Before) or very bottom 3% (After)
                // Since position detection is unreliable, make the edge zones extremely small
                // This makes it much easier to drop into folders (the most common case)
                const EDGE_THRESHOLD: f32 = 0.03; // 3% at top and bottom - extremely small zones
                let top_edge = row_height * EDGE_THRESHOLD;
                let bottom_edge = row_height * (1.0 - EDGE_THRESHOLD);
                
                // Default to "Into" for folders unless we're very clearly at the edges
                // Use strict comparison: only trigger Before/After if we're clearly in those zones
                if local_y_normalized < top_edge {
                    eprintln!("[update_drag_hover] Folder hover: local_y={:.2} < top_edge={:.2} -> Before", 
                             local_y_normalized, top_edge);
                    DropKind::Before
                } else if local_y_normalized > bottom_edge {
                    eprintln!("[update_drag_hover] Folder hover: local_y={:.2} > bottom_edge={:.2} -> After", 
                             local_y_normalized, bottom_edge);
                    DropKind::After
                } else {
                    eprintln!("[update_drag_hover] Folder hover: local_y={:.2} in middle [{:.2}, {:.2}] -> Into (DEFAULT)", 
                             local_y_normalized, top_edge, bottom_edge);
                    DropKind::Into
                }
            } else {
                // Not a folder, use position-based logic
                let top_threshold = row_height * 0.25;
                if local_y_normalized < top_threshold {
                    DropKind::Before
                } else {
                    DropKind::After
                }
            }
        } else {
            // For chapters: use position-based logic
            let top_threshold = row_height * 0.25;
            if local_y_normalized < top_threshold {
                DropKind::Before
            } else {
                DropKind::After
            }
        };

        // Clear folder hover state if not hovering over a folder
        if !is_row_folder {
            self.folder_hover = None;
        }

        // Always set the drop target when hovering over a valid row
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
        eprintln!("[finish_drag] === START ===");
        
        // Clear mouse down state if it exists
        self.mouse_down = None;
        // Clear folder hover state
        self.folder_hover = None;
        
        let Some(drag) = self.dragging.take() else {
            eprintln!("[finish_drag] No drag state found, returning early");
            return;
        };
        
        eprintln!("[finish_drag] Drag state found: node_id={:?}, drop_target={:?}", drag.node_id, drag.drop_target);
        
        // Mark that we just finished a drag to prevent click handler from firing
        self.just_finished_drag = true;

        let Some(drop) = drag.drop_target else {
            eprintln!("[finish_drag] No drop target found, canceling drag");
            // Clear drag state so item reappears in original position
            self.dragging = None;
            return;
        };

        let dragged_id = drag.node_id;
        eprintln!("[finish_drag] Dragged item: {:?}, Drop target: {:?}, Drop kind: {:?}", 
                 dragged_id, drop.target_id, drop.kind);
        
        // Can't drop on itself - if drop target is the dragged item, do nothing
        if dragged_id == drop.target_id {
            eprintln!("[finish_drag] Attempted to drop on itself, canceling drag");
            // Clear drag state so item reappears in original position
            self.dragging = None;
            return;
        }
        
        let app_model = self.app_model.clone();
        let mut drag_succeeded = std::cell::Cell::new(false);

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
                        eprintln!("[finish_drag] DropKind::Into");
                        // Dropping into target folder
                        if let NavigationItemId::Folder(target_folder_id) = drop.target_id {
                            let children = tree.children(&drop.target_id);
                            eprintln!("[finish_drag] Dropping into folder {:?}, children count: {}", target_folder_id, children.len());
                            (Some(target_folder_id), children.len())
                        } else {
                            eprintln!("[finish_drag] ERROR: Can only drop into folders, but target is not a folder");
                            return; // Can only drop into folders - will clear drag state below
                        }
                    }
                    DropKind::Before | DropKind::After => {
                        eprintln!("[finish_drag] DropKind::{:?}", drop.kind);
                        // Dropping before/after target
                        let target_parent = match tree.get(&drop.target_id) {
                            Some(NavigationItem::Folder { parent_id, .. }) => {
                                eprintln!("[finish_drag] Target is a folder with parent: {:?}", parent_id);
                                *parent_id
                            },
                            Some(NavigationItem::Chapter { parent_id, .. }) => {
                                eprintln!("[finish_drag] Target is a chapter with parent: {:?}", parent_id);
                                *parent_id
                            },
                            None => {
                                eprintln!("[finish_drag] ERROR: Target not found in tree");
                                return; // Target not found - will clear drag state below
                            },
                        };

                        // Get siblings at the target's parent level
                        let siblings: Vec<NavigationItemId> = if let Some(parent_id) = target_parent {
                            tree.children(&NavigationItemId::Folder(parent_id)).to_vec()
                        } else {
                            tree.root_items().to_vec()
                        };
                        eprintln!("[finish_drag] Found {} siblings at parent level", siblings.len());

                        // Find target position
                        let target_pos = siblings.iter()
                            .position(|&id| id == drop.target_id)
                            .unwrap_or(siblings.len());
                        eprintln!("[finish_drag] Target position in siblings: {}", target_pos);

                        let insert_pos = match drop.kind {
                            DropKind::Before => target_pos,
                            DropKind::After => target_pos + 1,
                            DropKind::Into => unreachable!(),
                        };
                        eprintln!("[finish_drag] Insert position: {}, new_parent_id: {:?}", insert_pos, target_parent);

                        (target_parent, insert_pos)
                    }
                };
                
                eprintln!("[finish_drag] Calculated new_parent_id: {:?}, insert_index: {}", new_parent_id, insert_index);

                // Helper to update order indices for all items at a given parent level
                // Returns the folders and chapters that need to be updated
                let update_order_indices_at_parent = |parent_id: Option<FolderId>, exclude_folder: Option<FolderId>, exclude_chapter: Option<ChapterId>| -> (Vec<Folder>, Vec<Chapter>) {
                    // Get all folders and chapters at this parent level
                    let mut folders: Vec<Folder> = open_book.folders.iter()
                        .filter(|f| {
                            f.parent_folder_id == parent_id && 
                            exclude_folder.map(|ex| ex != f.id).unwrap_or(true)
                        })
                        .cloned()
                        .collect();
                    let mut chapters: Vec<Chapter> = open_book.chapters.iter()
                        .filter(|c| {
                            c.folder_id == parent_id &&
                            exclude_chapter.map(|ex| ex != c.id).unwrap_or(true)
                        })
                        .cloned()
                        .collect();
                    
                    // Sort by current order_index
                    folders.sort_by_key(|f| f.order_index);
                    chapters.sort_by_key(|c| c.order_index);
                    
                    // Combine into a single list with order_index and type, then sort
                    let mut items: Vec<(i32, bool, usize)> = folders.iter()
                        .enumerate()
                        .map(|(i, f)| (f.order_index, true, i))
                        .chain(chapters.iter().enumerate().map(|(i, c)| (c.order_index, false, i)))
                        .collect();
                    items.sort_by_key(|(idx, _, _)| *idx);
                    
                    // Assign new sequential order indices
                    for (new_idx, (_, is_folder, orig_idx)) in items.iter().enumerate() {
                        if *is_folder {
                            folders[*orig_idx].order_index = new_idx as i32;
                        } else {
                            chapters[*orig_idx].order_index = new_idx as i32;
                        }
                    }
                    
                    (folders, chapters)
                };

                // Handle the drag operation based on item type
                match dragged_id {
                    NavigationItemId::Folder(dragged_folder_id) => {
                        eprintln!("[finish_drag] Dragging folder: {:?}", dragged_folder_id);
                        let mut dragged_folder = match open_book.folders.iter().find(|f| f.id == dragged_folder_id) {
                            Some(f) => {
                                eprintln!("[finish_drag] Found dragged folder, old parent: {:?}", f.parent_folder_id);
                                f.clone()
                            },
                            None => {
                                eprintln!("[finish_drag] ERROR: Dragged folder not found");
                                return;
                            },
                        };

                        let old_parent_id = dragged_folder.parent_folder_id;
                        dragged_folder.parent_folder_id = new_parent_id;

                        // Get all items (folders + chapters) with the same new parent (excluding dragged folder)
                        let mut sibling_folders: Vec<Folder> = open_book.folders.iter()
                            .filter(|f| f.id != dragged_folder_id && f.parent_folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        let mut sibling_chapters: Vec<Chapter> = open_book.chapters.iter()
                            .filter(|c| c.folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        
                        // Sort by current order_index
                        sibling_folders.sort_by_key(|f| f.order_index);
                        sibling_chapters.sort_by_key(|c| c.order_index);
                        
                        // Combine into a single list to find insert position
                        let mut all_siblings: Vec<(i32, bool)> = sibling_folders.iter()
                            .map(|f| (f.order_index, true))
                            .chain(sibling_chapters.iter().map(|c| (c.order_index, false)))
                            .collect();
                        all_siblings.sort_by_key(|(idx, _)| *idx);
                        
                        // Insert dragged folder at the correct position
                        let insert_idx = insert_index.min(all_siblings.len());
                        all_siblings.insert(insert_idx, (0, true));
                        
                        // Recalculate order indices sequentially for all items
                        for (new_idx, (_, is_folder)) in all_siblings.iter().enumerate() {
                            if *is_folder {
                                // Find the folder at this position
                                let folder_idx = all_siblings.iter()
                                    .take(new_idx + 1)
                                    .filter(|(_, is_f)| *is_f)
                                    .count() - 1;
                                if folder_idx < sibling_folders.len() {
                                    if sibling_folders[folder_idx].id == dragged_folder_id {
                                        dragged_folder.order_index = new_idx as i32;
                                    } else {
                                        sibling_folders[folder_idx].order_index = new_idx as i32;
                                    }
                                }
                            } else {
                                // Find the chapter at this position
                                let chapter_idx = all_siblings.iter()
                                    .take(new_idx + 1)
                                    .filter(|(_, is_f)| !*is_f)
                                    .count() - 1;
                                if chapter_idx < sibling_chapters.len() {
                                    sibling_chapters[chapter_idx].order_index = new_idx as i32;
                                }
                            }
                        }
                        
                        // Add dragged folder to the list if not already there
                        if !sibling_folders.iter().any(|f| f.id == dragged_folder_id) {
                            // Find where to insert it based on order_index
                            let pos = sibling_folders.iter()
                                .position(|f| f.order_index > dragged_folder.order_index)
                                .unwrap_or(sibling_folders.len());
                            sibling_folders.insert(pos, dragged_folder.clone());
                        }
                        
                        // Update all items at new parent
                        for folder in &sibling_folders {
                            if let Err(e) = open_book.doc.set_folder(folder) {
                                eprintln!("Failed to update folder: {}", e);
                            }
                        }
                        for chapter in &sibling_chapters {
                            if let Err(e) = open_book.doc.set_chapter(chapter) {
                                eprintln!("Failed to update chapter: {}", e);
                            }
                        }
                        
                        // Update the dragged folder
                        if let Err(e) = open_book.doc.set_folder(&dragged_folder) {
                            eprintln!("Failed to update dragged folder: {}", e);
                        }

                        // Update items in old parent location
                        let (old_folders, old_chapters) = update_order_indices_at_parent(old_parent_id, Some(dragged_folder_id), None);
                        for folder in &old_folders {
                            if let Err(e) = open_book.doc.set_folder(folder) {
                                eprintln!("Failed to update folder: {}", e);
                            }
                        }
                        for chapter in &old_chapters {
                            if let Err(e) = open_book.doc.set_chapter(chapter) {
                                eprintln!("Failed to update chapter: {}", e);
                            }
                        }
                    }
                    NavigationItemId::Chapter(dragged_chapter_id) => {
                        eprintln!("[finish_drag] Dragging chapter: {:?}", dragged_chapter_id);
                        let mut dragged_chapter = match open_book.chapters.iter().find(|c| c.id == dragged_chapter_id) {
                            Some(c) => {
                                eprintln!("[finish_drag] Found dragged chapter, old folder: {:?}", c.folder_id);
                                c.clone()
                            },
                            None => {
                                eprintln!("[finish_drag] ERROR: Dragged chapter not found");
                                return; // Will clear drag state below
                            },
                        };

                        let old_folder_id = dragged_chapter.folder_id;
                        dragged_chapter.folder_id = new_parent_id;

                        // Get all items (folders + chapters) with the same new parent (excluding dragged chapter)
                        let mut sibling_folders: Vec<Folder> = open_book.folders.iter()
                            .filter(|f| f.parent_folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        let mut sibling_chapters: Vec<Chapter> = open_book.chapters.iter()
                            .filter(|c| c.id != dragged_chapter_id && c.folder_id == new_parent_id)
                            .cloned()
                            .collect();
                        
                        // Sort by current order_index
                        sibling_folders.sort_by_key(|f| f.order_index);
                        sibling_chapters.sort_by_key(|c| c.order_index);
                        
                        // Combine into a single list to find insert position
                        let mut all_siblings: Vec<(i32, bool)> = sibling_folders.iter()
                            .map(|f| (f.order_index, true))
                            .chain(sibling_chapters.iter().map(|c| (c.order_index, false)))
                            .collect();
                        all_siblings.sort_by_key(|(idx, _)| *idx);
                        
                        // Insert dragged chapter at the correct position
                        let insert_idx = insert_index.min(all_siblings.len());
                        all_siblings.insert(insert_idx, (0, false));
                        
                        // Recalculate order indices sequentially for all items
                        for (new_idx, (_, is_folder)) in all_siblings.iter().enumerate() {
                            if *is_folder {
                                // Find the folder at this position
                                let folder_idx = all_siblings.iter()
                                    .take(new_idx + 1)
                                    .filter(|(_, is_f)| *is_f)
                                    .count() - 1;
                                if folder_idx < sibling_folders.len() {
                                    sibling_folders[folder_idx].order_index = new_idx as i32;
                                }
                            } else {
                                // Find the chapter at this position
                                let chapter_idx = all_siblings.iter()
                                    .take(new_idx + 1)
                                    .filter(|(_, is_f)| !*is_f)
                                    .count() - 1;
                                if chapter_idx < sibling_chapters.len() {
                                    if sibling_chapters[chapter_idx].id == dragged_chapter_id {
                                        dragged_chapter.order_index = new_idx as i32;
                                    } else {
                                        sibling_chapters[chapter_idx].order_index = new_idx as i32;
                                    }
                                }
                            }
                        }
                        
                        // Add dragged chapter to the list if not already there
                        if !sibling_chapters.iter().any(|c| c.id == dragged_chapter_id) {
                            // Find where to insert it based on order_index
                            let pos = sibling_chapters.iter()
                                .position(|c| c.order_index > dragged_chapter.order_index)
                                .unwrap_or(sibling_chapters.len());
                            sibling_chapters.insert(pos, dragged_chapter.clone());
                        }
                        
                        // Update all items at new parent
                        for folder in &sibling_folders {
                            if let Err(e) = open_book.doc.set_folder(folder) {
                                eprintln!("Failed to update folder: {}", e);
                            }
                        }
                        for chapter in &sibling_chapters {
                            if let Err(e) = open_book.doc.set_chapter(chapter) {
                                eprintln!("Failed to update chapter: {}", e);
                            }
                        }
                        
                        // Update the dragged chapter
                        if let Err(e) = open_book.doc.set_chapter(&dragged_chapter) {
                            eprintln!("Failed to update dragged chapter: {}", e);
                        }

                        // Update items in old parent location
                        let (old_folders, old_chapters) = update_order_indices_at_parent(old_folder_id, None, Some(dragged_chapter_id));
                        for folder in &old_folders {
                            if let Err(e) = open_book.doc.set_folder(folder) {
                                eprintln!("Failed to update folder: {}", e);
                            }
                        }
                        for chapter in &old_chapters {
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
                if drop.kind == DropKind::Into {
                    if let NavigationItemId::Folder(target_folder_id) = drop.target_id {
                        open_book.expanded_folders.insert(target_folder_id);
                    }
                }

                // Save snapshot
                if let Err(e) = open_book.save_snapshot() {
                    eprintln!("Failed to save snapshot: {}", e);
                }
                
                // Mark drag as succeeded
                drag_succeeded.set(true);
            }
        });
        
        // If drag failed (early return in closure), clear drag state so item reappears
        if !drag_succeeded.get() {
            eprintln!("[finish_drag] Drag operation failed, clearing drag state");
            self.dragging = None;
        } else {
            // Drag succeeded - clear drag state normally
            self.dragging = None;
        }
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

            // Build list of items to display
            // If dragging and there's a drop_target, exclude dragged item and re-insert at new position
            // If dragging but no drop_target, keep dragged item in original position (so it doesn't disappear)
            let mut display_items: Vec<NavigationItemId> = if drop_target.is_some() {
                // There's a drop target - exclude dragged item, will re-insert at new position
                children
                    .iter()
                    .filter(|&&id| Some(id) != dragged_id)
                    .copied()
                    .collect()
            } else {
                // No drop target - keep all items including dragged item in original position
                children.clone()
            };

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
                        // Always create folder item if it's a Folder ID, even if not found in tree
                        // (this handles cases where the tree might be stale)
                        let child_items = if let Some(NavigationItem::Folder { children: _child_ids, .. }) = tree.get(&item_id) {
                            build_tree_recursive(
                                Some(folder_id),
                                tree,
                                dragged_id,
                                drop_target,
                            )
                        } else {
                            // Folder not in tree yet - create with empty children
                            Vec::new()
                        };
                        let is_expanded = tree.is_expanded(folder_id);
                        let title = tree.title(&item_id).unwrap_or_else(|| "New Folder".to_string());
                        // Create folder item - always set children (even if empty) to mark it as a folder
                        items.push(
                            TreeItem::new(folder_id.0.to_string(), title)
                                .expanded(is_expanded)
                                .children(child_items)
                        );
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
            
            // Get drag preview info if dragging
            let drag_preview = if let Some(drag) = &self.dragging {
                let dragged_item_id = drag.node_id;
                let mouse_pos = drag.mouse_position;
                let item_title = nav_tree.title(&dragged_item_id).unwrap_or_default();
                let is_folder = matches!(dragged_item_id, NavigationItemId::Folder(_));
                Some((dragged_item_id, mouse_pos, item_title, is_folder))
            } else {
                None
            };

            v_flex()
                .w_full()
                .size_full()
                .gap_0()
                .relative()
                .on_mouse_move({
                    let panel_entity = panel_entity.clone();
                    let nav_tree_move = nav_tree_clone.clone();
                    move |ev, _, cx| {
                        panel_entity.update(cx, |panel, cx| {
                            // Update mouse position during drag for preview (global tracking)
                            if let Some(drag) = &mut panel.dragging {
                                let new_position = gpui::Point {
                                    x: ev.position.x.into(),
                                    y: ev.position.y.into(),
                                };
                                
                                // Check if dragging above the list area
                                // Account for header (~24px) and book title (~24px) = ~48px total
                                const HEADER_HEIGHT: f32 = 24.0;
                                const BOOK_TITLE_HEIGHT: f32 = 24.0;
                                const TREE_START_Y: f32 = HEADER_HEIGHT + BOOK_TITLE_HEIGHT;
                                const ROW_HEIGHT: f32 = 24.0;
                                const TOP_THRESHOLD: f32 = TREE_START_Y + ROW_HEIGHT * 0.5;
                                
                                // If dragging above the tree area (but below header), set to first root item
                                if new_position.y >= TREE_START_Y && new_position.y < TOP_THRESHOLD {
                                    let root_items = nav_tree_move.root_items();
                                    if let Some(&first_item) = root_items.first() {
                                        let old_drop_target = drag.drop_target.as_ref()
                                            .map(|dt| (dt.target_id, dt.kind));
                                        
                                        drag.drop_target = Some(DropTarget {
                                            target_id: first_item,
                                            kind: DropKind::Before,
                                        });
                                        
                                        let new_drop_target = drag.drop_target.as_ref()
                                            .map(|dt| (dt.target_id, dt.kind));
                                        
                                        // Only notify if drop target changed
                                        if old_drop_target != new_drop_target {
                                            drag.mouse_position = new_position;
                                            drag.last_notify_position = new_position;
                                            drag.last_y_position = new_position.y;
                                            cx.notify();
                                        } else {
                                            // Still update position
                                            drag.mouse_position = new_position;
                                            drag.last_y_position = new_position.y;
                                        }
                                        return;
                                    }
                                }
                                
                                // Only notify if position changed significantly (reduce re-renders)
                                let diff_x: f32 = new_position.x - drag.last_notify_position.x;
                                let diff_y: f32 = new_position.y - drag.last_notify_position.y;
                                let dx = diff_x.abs();
                                let dy = diff_y.abs();
                                if dx > 1.0 || dy > 1.0 {
                                    drag.mouse_position = new_position;
                                    drag.last_notify_position = new_position;
                                    drag.last_y_position = new_position.y;
                                    cx.notify();
                                } else {
                                    // Still update position for preview, just don't notify
                                    drag.mouse_position = new_position;
                                    drag.last_y_position = new_position.y;
                                }
                            }
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, {
                    let panel_entity = panel_entity.clone();
                    move |_, _, cx| {
                        panel_entity.update(cx, |panel, cx| {
                            // If we were dragging, finish it (allows dropping anywhere)
                            if panel.dragging.is_some() {
                                panel.finish_drag(cx);
                            } else {
                                // Otherwise just cancel mouse down
                                panel.cancel_mouse_down();
                            }
                        });
                    }
                })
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
                                                app_model.update(cx, |app, cx| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        let folder_id = domain::FolderId::new();
                                                        
                                                        // Calculate order_index - find max across all root items (folders + chapters)
                                                        let folders = &open_book.folders;
                                                        let chapters = &open_book.chapters;
                                                        let max_root_folder_index = folders
                                                            .iter()
                                                            .filter(|f| f.parent_folder_id.is_none())
                                                            .map(|f| f.order_index)
                                                            .max();
                                                        let max_root_chapter_index = chapters
                                                            .iter()
                                                            .filter(|c| c.folder_id.is_none())
                                                            .map(|c| c.order_index)
                                                            .max();
                                                        let order_index = match (max_root_folder_index, max_root_chapter_index) {
                                                            (Some(f), Some(c)) => f.max(c) + 1,
                                                            (Some(f), None) => f + 1,
                                                            (None, Some(c)) => c + 1,
                                                            (None, None) => 0,
                                                        };
                                                        
                                                        // Find next available number for folder title
                                                        let existing_folder_titles: Vec<String> = folders.iter()
                                                            .map(|f| f.title.clone())
                                                            .collect();
                                                        let folder_title = match Self::find_next_number_for_title("New Folder", &existing_folder_titles) {
                                                            None => "New Folder".to_string(),
                                                            Some(num) => format!("New Folder {}", num),
                                                        };
                                                        
                                                        let folder = Folder {
                                                            id: folder_id,
                                                            book_id: open_book.book.id,
                                                            parent_folder_id: None,
                                                            title: folder_title,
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
                                                        
                                                        // Notify to trigger re-render
                                                        cx.notify();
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
                                                        
                                                        // Calculate order_index - find max across all root items (folders + chapters)
                                                        let folders = &open_book.folders;
                                                        let chapters = &open_book.chapters;
                                                        let max_root_folder_index = folders
                                                            .iter()
                                                            .filter(|f| f.parent_folder_id.is_none())
                                                            .map(|f| f.order_index)
                                                            .max();
                                                        let max_root_chapter_index = chapters
                                                            .iter()
                                                            .filter(|c| c.folder_id.is_none())
                                                            .map(|c| c.order_index)
                                                            .max();
                                                        let order_index = match (max_root_folder_index, max_root_chapter_index) {
                                                            (Some(f), Some(c)) => f.max(c) + 1,
                                                            (Some(f), None) => f + 1,
                                                            (None, Some(c)) => c + 1,
                                                            (None, None) => 0,
                                                        };
                                                        
                                                        // Find next available number for chapter title
                                                        let existing_chapter_titles: Vec<String> = chapters.iter()
                                                            .map(|c| c.title.clone())
                                                            .collect();
                                                        let chapter_title = match Self::find_next_number_for_title("New Chapter", &existing_chapter_titles) {
                                                            None => "New Chapter".to_string(),
                                                            Some(num) => format!("New Chapter {}", num),
                                                        };
                                                        
                                                        let chapter = Chapter {
                                                            id: chapter_id,
                                                            book_id: open_book.book.id,
                                                            folder_id: None,
                                                            title: chapter_title,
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
                        .relative()
                        .on_mouse_move({
                            let panel_entity = panel_entity.clone();
                            let nav_tree_move = nav_tree_clone.clone();
                            move |ev, _, cx| {
                                panel_entity.update(cx, |panel, cx| {
                                    // Update mouse position during drag for preview
                                    if let Some(drag) = &mut panel.dragging {
                                        let new_position = gpui::Point {
                                            x: ev.position.x.into(),
                                            y: ev.position.y.into(),
                                        };
                                        
                                        // Update mouse position for drag preview
                                        // Only set drop target for empty space if there's no existing drop target
                                        // This prevents interfering with row-based drag detection
                                        const ROW_HEIGHT: f32 = 24.0;
                                        const TOP_THRESHOLD: f32 = ROW_HEIGHT * 0.5; // Half a row height
                                        
                                        let root_items = nav_tree_move.root_items();
                                        
                                        // Only set drop target for empty space if we don't already have one from a row
                                        // This allows dropping at top/bottom of root when not over any item
                                        if drag.drop_target.is_none() {
                                            if new_position.y < TOP_THRESHOLD {
                                                // Dragging above the list - set to first root item with Before
                                                if let Some(&first_item) = root_items.first() {
                                                    drag.drop_target = Some(DropTarget {
                                                        target_id: first_item,
                                                        kind: DropKind::Before,
                                                    });
                                                    drag.mouse_position = new_position;
                                                    drag.last_notify_position = new_position;
                                                    drag.last_y_position = new_position.y;
                                                    cx.notify();
                                                    return;
                                                }
                                            } else if !root_items.is_empty() {
                                                // Check if we're dragging over empty space in the root (below all items)
                                                let estimated_bottom = (root_items.len() as f32) * ROW_HEIGHT;
                                                
                                                // If dragging below all root items (with some margin), set to last root item with After
                                                if new_position.y > estimated_bottom + ROW_HEIGHT * 0.5 {
                                                    if let Some(&last_item) = root_items.last() {
                                                        drag.drop_target = Some(DropTarget {
                                                            target_id: last_item,
                                                            kind: DropKind::After,
                                                        });
                                                        drag.mouse_position = new_position;
                                                        drag.last_notify_position = new_position;
                                                        drag.last_y_position = new_position.y;
                                                        cx.notify();
                                                        return;
                                                    }
                                                }
                                            }
                                        }
                                        
                                        // When dragging outside the tree (but not above), keep the last valid drop_target
                                        // This prevents items from disappearing when dragging above/below the list
                                        // The drop_target will be updated when we hover over a row again
                                        
                                        // Only notify if position changed significantly (reduce re-renders)
                                        let diff_x: f32 = new_position.x - drag.last_notify_position.x;
                                        let diff_y: f32 = new_position.y - drag.last_notify_position.y;
                                        let dx = diff_x.abs();
                                        let dy = diff_y.abs();
                                        if dx > 1.0 || dy > 1.0 {
                                            drag.mouse_position = new_position;
                                            drag.last_notify_position = new_position;
                                            drag.last_y_position = new_position.y;
                                            cx.notify();
                                        } else {
                                            // Still update position for preview, just don't notify
                                            drag.mouse_position = new_position;
                                            drag.last_y_position = new_position.y;
                                        }
                                    }
                                });
                            }
                        })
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
                                    let is_expanded = entry.is_expanded();
                                    
                                    // Parse item ID to NavigationItemId - look up in nav_tree to determine type
                                    // (don't rely on entry.is_folder() as it may not work for empty folders)
                                    let item_id = if let Ok(uuid) = Uuid::parse_str(item_id_str) {
                                        // Try folder first
                                        let folder_id = FolderId(uuid);
                                        if nav_tree.get(&NavigationItemId::Folder(folder_id)).is_some() {
                                            NavigationItemId::Folder(folder_id)
                                        } else {
                                            // Must be a chapter
                                            NavigationItemId::Chapter(ChapterId(uuid))
                                        }
                                    } else {
                                        // Fallback - shouldn't happen
                                        return ListItem::new(ix).child(div().child("Invalid ID"));
                                    };
                                    
                                    // Determine if it's a folder based on the item_id
                                    let is_folder = matches!(item_id, NavigationItemId::Folder(_));
                                    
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
                                    
                                    let item_id_for_menu = item_id;
                                    let app_model_for_menu = app_model.clone();
                                    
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
                                                        panel_entity.update(cx, |panel, _| {
                                                            // Record mouse down position for potential drag
                                                            let position = gpui::Point {
                                                                x: ev.position.x.into(),
                                                                y: ev.position.y.into(),
                                                            };
                                                            panel.record_mouse_down(item_id, position);
                                                            // Don't notify on mouse down - wait for movement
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
                                                            
                                                            if started_drag {
                                                                // Just started dragging - notify to show drag state
                                                                cx.notify();
                                                            } else if panel.dragging.is_some() {
                                                                // Update mouse position for drag preview
                                                                if let Some(drag) = &mut panel.dragging {
                                                                    drag.mouse_position = position;
                                                                    drag.last_y_position = position.y;
                                                                    // Always notify on mouse move during drag to update preview
                                                                    cx.notify();
                                                                }
                                                                
                                                                // We're dragging - update drag hover state
                                                                // position.y is relative to the element with the handler (the inner div)
                                                                // Since the position seems unreliable, we'll use a simpler approach:
                                                                // For folders, default to "Into" unless we're at the very edges
                                                                const ROW_HEIGHT: f32 = 24.0;
                                                                // Try to get a more accurate position by using the event position
                                                                // If position.y is at or near the row height, it might be at the bottom
                                                                // Otherwise, assume we're in the middle (default to "Into" for folders)
                                                                let local_y: f32 = position.y;
                                                                
                                                                // If local_y is at or near the max (row_height), it's likely at the bottom
                                                                // Otherwise, default to middle for folders
                                                                let effective_y = if local_y >= ROW_HEIGHT * 0.9 {
                                                                    // Near bottom - use bottom value
                                                                    ROW_HEIGHT * 0.95
                                                                } else if local_y <= ROW_HEIGHT * 0.1 {
                                                                    // Near top - use top value
                                                                    ROW_HEIGHT * 0.05
                                                                } else {
                                                                    // In middle - use middle value (default to "Into" for folders)
                                                                    ROW_HEIGHT * 0.5
                                                                };
                                                                
                                                                let old_drop_target = panel.dragging.as_ref()
                                                                    .and_then(|d| d.drop_target.as_ref())
                                                                    .map(|dt| (dt.target_id, dt.kind));
                                                                
                                                                panel.update_drag_hover_on_row(
                                                                    item_id,
                                                                    effective_y,
                                                                    ROW_HEIGHT,
                                                                    &nav_tree_move,
                                                                    cx,
                                                                );
                                                                
                                                                // Check if folder should be expanded after delay
                                                                let should_notify = if let Some(hover) = &panel.folder_hover {
                                                                    let elapsed = hover.hover_start_time.elapsed();
                                                                    elapsed.as_millis() >= 600 && elapsed.as_millis() < 650
                                                                } else {
                                                                    false
                                                                };
                                                                
                                                                // Only notify if drop target changed or folder expansion/"Into" triggered
                                                                let new_drop_target = panel.dragging.as_ref()
                                                                    .and_then(|d| d.drop_target.as_ref())
                                                                    .map(|dt| (dt.target_id, dt.kind));
                                                                
                                                                if old_drop_target != new_drop_target || should_notify {
                                                                    cx.notify();
                                                                }
                                                            }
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
                                                .context_menu({
                                                    let item_id = item_id_for_menu;
                                                    let app_model = app_model_for_menu.clone();
                                                    move |menu, _window, _cx| {
                                                        match item_id {
                                                            NavigationItemId::Folder(folder_id) => {
                                                                menu.item(
                                                                    PopupMenuItem::new("Delete Folder")
                                                                        .on_click({
                                                                            let app_model = app_model.clone();
                                                                            let folder_id = folder_id;
                                                                            move |_this, _window, cx| {
                                                                                app_model.update(cx, |app, _| {
                                                                                    if let Some(open_book) = app.active_book_mut() {
                                                                                        // Delete the folder
                                                                                        if let Err(e) = open_book.doc.delete_folder(folder_id) {
                                                                                            eprintln!("Failed to delete folder: {}", e);
                                                                                            return;
                                                                                        }
                                                                                        
                                                                                        // Remove from expanded folders if present
                                                                                        open_book.expanded_folders.remove(&folder_id);
                                                                                        
                                                                                        // Refresh to update cache
                                                                                        if let Err(e) = open_book.refresh() {
                                                                                            eprintln!("Failed to refresh after delete: {}", e);
                                                                                            return;
                                                                                        }
                                                                                        
                                                                                        // Save snapshot
                                                                                        if let Err(e) = open_book.save_snapshot() {
                                                                                            eprintln!("Failed to save snapshot: {}", e);
                                                                                        }
                                                                                    }
                                                                                });
                                                                            }
                                                                        })
                                                                )
                                                            }
                                                            NavigationItemId::Chapter(chapter_id) => {
                                                                menu.item(
                                                                    PopupMenuItem::new("Delete Chapter")
                                                                        .on_click({
                                                                            let app_model = app_model.clone();
                                                                            let chapter_id = chapter_id;
                                                                            move |_this, _window, cx| {
                                                                                app_model.update(cx, |app, _| {
                                                                                    if let Some(open_book) = app.active_book_mut() {
                                                                                        // Close the chapter if it's open
                                                                                        open_book.close_chapter(chapter_id);
                                                                                        
                                                                                        // Delete the chapter
                                                                                        if let Err(e) = open_book.doc.delete_chapter(chapter_id) {
                                                                                            eprintln!("Failed to delete chapter: {}", e);
                                                                                            return;
                                                                                        }
                                                                                        
                                                                                        // Refresh to update cache
                                                                                        if let Err(e) = open_book.refresh() {
                                                                                            eprintln!("Failed to refresh after delete: {}", e);
                                                                                            return;
                                                                                        }
                                                                                        
                                                                                        // Save snapshot
                                                                                        if let Err(e) = open_book.save_snapshot() {
                                                                                            eprintln!("Failed to save snapshot: {}", e);
                                                                                        }
                                                                                    }
                                                                                });
                                                                            }
                                                                        })
                                                                )
                                                            }
                                                        }
                                                    }
                                                })
                                        )
                                }
                            })
                        })
                )
                .child(
                    // Drag preview - absolutely positioned element that follows the mouse
                    // Placed at root level to ensure visibility
                    if let Some((_dragged_item_id, mouse_pos, item_title, is_folder)) = drag_preview {
                        div()
                            .absolute()
                            .left(px(mouse_pos.x + 10.0))
                            .top(px(mouse_pos.y + 10.0))
                                    .bg(rgb(0x2a2a2a))
                            .border(px(1.0))
                            .rounded_md()
                            .px_2()
                            .py_1()
                            .shadow_lg()
                            .opacity(0.9)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        if is_folder {
                                            IconName::Folder.into_any_element()
                                        } else {
                                            IconName::File.into_any_element()
                                        }
                                    )
                                    .child(
                                        div()
                                            .child(item_title)
                                    )
                            )
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }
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


