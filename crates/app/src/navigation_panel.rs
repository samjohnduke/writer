use crate::app_model::AppModel;
use crate::styled_button;
use domain::{Chapter, Folder};
use gpui::*;
use gpui_component::{h_flex, v_flex, tree::{tree, TreeState, TreeItem, TreeEntry}, list::ListItem, IconName};
use std::collections::HashMap;
use uuid::Uuid;

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
    tree_state: Option<Entity<TreeState>>,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            tree_state: None,
        }
    }

}

impl NavigationPanel {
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
                    // Tree view
                    tree(&tree_state, {
                        let app_model = app_model.clone();
                        let folders_map = folders_map.clone();
                        let chapters_map = chapters_map.clone();
                        let active_chapter_id = active_chapter_id;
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
                            
                            // Handle click for expand/collapse and selection
                            let app_model_clone = app_model.clone();
                            let item_id_clone = item_id.clone();
                            
                            ListItem::new(ix)
                                .selected(selected || is_active)
                                .pl(px(16.) * depth as f32 + px(12.))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .w_full()
                                        .child(
                                            // Chevron or spacer
                                            if is_folder {
                                                if is_expanded { 
                                                    IconName::ChevronDown.into_any_element()
                                                } else { 
                                                    IconName::ChevronRight.into_any_element()
                                                }
                                            } else {
                                                div().into_any_element()
                                            }
                                        )
                                        .child(icon)
                                        .child(
                                            // Label
                                            div()
                                                .child(label)
                                        )
                                )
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
                        }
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

