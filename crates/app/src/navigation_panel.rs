use crate::app_model::AppModel;
use crate::styled_button;
use domain::{Chapter, Folder};
use gpui::*;
use gpui_component::{h_flex, v_flex};
use std::collections::HashMap;

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
        }
    }

    fn is_expanded(&self, folder_id: &domain::FolderId, cx: &Context<Self>) -> bool {
        self.app_model.read(cx)
            .active_book()
            .map(|book| book.expanded_folders.contains(folder_id))
            .unwrap_or(false)
    }
}

// Tree node structure
#[derive(Debug, Clone)]
enum TreeNode {
    Folder {
        folder: Folder,
        children: Vec<TreeNode>,
    },
    Chapter {
        chapter: Chapter,
    },
}

impl NavigationPanel {
    fn build_tree(&self, folders: &[Folder], chapters: &[Chapter]) -> Vec<TreeNode> {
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
        ) -> Vec<TreeNode> {
            let mut nodes = Vec::new();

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
                );
                nodes.push(TreeNode::Folder {
                    folder: folder.clone(),
                    children,
                });
            }

            // Add chapters in this folder
            if let Some(chapters) = chapters_by_folder.get(&parent_id) {
                let mut sorted_chapters: Vec<&Chapter> = chapters.iter().copied().collect();
                sorted_chapters.sort_by_key(|c| c.order_index);
                for chapter in sorted_chapters {
                    nodes.push(TreeNode::Chapter {
                        chapter: chapter.clone(),
                    });
                }
            }

            nodes
        }

        build_tree_recursive(None, folders, &folder_map, &chapters_by_folder)
    }

    fn render_tree_node(
        &mut self,
        node: &TreeNode,
        depth: usize,
        active_chapter_id: Option<domain::ChapterId>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        match node {
            TreeNode::Folder { folder, children } => {
                let is_expanded = self.is_expanded(&folder.id, cx);
                let folder_id = folder.id;
                let has_children = !children.is_empty();

                v_flex()
                    .gap_0()
                    .child(
                        // Folder row - make entire row handle click  
                        styled_button::text_button_simple(SharedString::from(format!("folder_row_{}", folder_id.0)))
                            .label("")
                            .on_click({
                                let app_model = self.app_model.clone();
                                let folder_id = folder_id;
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            if open_book.expanded_folders.contains(&folder_id) {
                                                open_book.expanded_folders.remove(&folder_id);
                                            } else {
                                                open_book.expanded_folders.insert(folder_id);
                                            }
                                        }
                                    });
                                }
                            })
                            .child(
                                h_flex()
                                    .h_6()
                                    .items_center()
                                    .px_2()
                                    .gap_1()
                                    .w_full()
                                    .bg(rgb(0x1e1e1e))
                                    .hover(|style| style.bg(rgb(0x2a2d2e)))
                                    .child(
                                        // Indentation
                                        div()
                                            .w(px((depth * 16) as f32))
                                    )
                                    .child(
                                        // Chevron or spacer
                                        div()
                                            .w_4()
                                            .h_4()
                                            .items_center()
                                            .justify_center()
                                            .text_color(rgb(0x888888))
                                            .text_size(px(10.0))
                                            .child(if has_children {
                                                if is_expanded { "▼" } else { "▶" }
                                            } else {
                                                ""
                                            })
                                    )
                                    .child(
                                        // Folder icon - Zed blue
                                        div()
                                            .text_color(rgb(0x7aa2f7))
                                            .text_size(px(16.0))
                                            .child("📁")
                                    )
                                    .child(
                                        // Folder name
                                        div()
                                            .text_color(rgb(0xe0e0e0))
                                            .text_size(px(13.0))
                                            .child(folder.title.clone())
                                    )
                            )
                    )
                    .children(if is_expanded {
                        children
                            .iter()
                            .map(|child| {
                                self.render_tree_node(child, depth + 1, active_chapter_id, cx)
                            })
                            .collect::<Vec<_>>()
                    } else {
                        Vec::new()
                    })
            }
            TreeNode::Chapter { chapter } => {
                let chapter_id = chapter.id;
                let is_active = active_chapter_id == Some(chapter_id);
                let title = chapter.title.clone();

                h_flex()
                    .h_6()
                    .items_center()
                    .px_2()
                    .gap_1()
                    .bg(if is_active {
                        rgb(0x264f78)
                    } else {
                        rgb(0x1e1e1e)
                    })
                    .hover(|style| {
                        if !is_active {
                            style.bg(rgb(0x2a2d2e))
                        } else {
                            style
                        }
                    })
                    .child(
                        // Indentation
                        div()
                            .w(px((depth * 16) as f32))
                    )
                    .child(
                        // Spacer for chevron
                        div()
                            .w_4()
                            .h_4()
                    )
                    .child(
                        // File icon - Zed green
                        div()
                            .text_color(rgb(0x9ece6a))
                            .text_size(px(16.0))
                            .child("📄")
                    )
                    .child(
                        // Chapter name
                        styled_button::text_button_simple(SharedString::from(format!("chapter_{}", chapter_id.0)))
                            .label(title.clone())
                            .on_click({
                                let app_model = self.app_model.clone();
                                let chapter_id = chapter_id;
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            open_book.active_chapter_id = Some(chapter_id);
                                        }
                                    });
                                }
                            })
                    )
            }
        }
    }
}

impl Render for NavigationPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app_model.read(cx);
        let active_book = app.active_book();

        if let Some(book) = active_book {
            let tree = self.build_tree(&book.folders, &book.chapters);
            let active_chapter_id = book.active_chapter_id;

            v_flex()
                .w_full()
                .size_full()
                .gap_0()
                .bg(rgb(0x1e1e1e))
                .text_color(rgb(0xcccccc))
                .child(
                    // Explorer header with actions
                    h_flex()
                        .h_8()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .bg(rgb(0x252525))
                        .border_b(px(1.0))
                        .border_color(rgb(0x333333))
                        .text_size(px(11.0))
                        .text_color(rgb(0xcccccc))
                        .child("EXPLORER")
                        .child(
                            // Action buttons
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(
                                    // New folder button
                                    styled_button::icon_button_simple("new_folder_header")
                                        .label("📁")
                                        .on_click({
                                            let app_model = self.app_model.clone();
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
                                        .label("+")
                                        .on_click({
                                            let app_model = self.app_model.clone();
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
                    // Book title / root - Zed style
                    h_flex()
                        .h_7()
                        .items_center()
                        .px_3()
                        .gap_2()
                        .bg(rgb(0x252525))
                        .border_b(px(1.0))
                        .border_color(rgb(0x333333))
                        .child(
                            div()
                                .text_color(rgb(0x7aa2f7))
                                .text_size(px(16.0))
                                .child("📁")
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(0xe0e0e0))
                                .child(book.book.title.clone())
                        )
                )
                .child(
                    // Tree view
                    v_flex()
                        .flex_1()
                        .gap_0()
                        .children(tree.iter().map(|node| {
                            self.render_tree_node(node, 0, active_chapter_id, cx)
                        }))
                )
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(rgb(0x888888))
                .child("No book open")
        }
    }
}
