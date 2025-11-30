use crate::app_model::AppModel;
use crate::sync_button::SyncButton;
use domain::{Chapter, ResourceKind};
use gpui::*;
use gpui_component::{button::Button, h_flex, v_flex};

pub struct NavigationPanel {
    app_model: Entity<AppModel>,
    _expanded_folders: std::collections::HashSet<domain::FolderId>,
}

impl NavigationPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            _expanded_folders: std::collections::HashSet::new(),
        }
    }

    #[allow(dead_code)]
    fn toggle_folder(&mut self, folder_id: domain::FolderId) {
        if self._expanded_folders.contains(&folder_id) {
            self._expanded_folders.remove(&folder_id);
        } else {
            self._expanded_folders.insert(folder_id);
        }
    }
}

impl Render for NavigationPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app_model.read(cx);
        let active_book = app.active_book();

        if let Some(book) = active_book {
            v_flex()
                .size_full()
                .gap_2()
                .p_4()
                .bg(rgb(0x2d2d2d))
                .text_color(rgb(0xffffff))
                .child(
                    // Book title
                    v_flex()
                        .gap_1()
                        .pb_4()
                        .border_b(px(1.0))
                        .border_color(rgb(0x444444))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(book.book.title.clone())
                        )
                )
                .child(
                    // Chapters section
                    v_flex()
                        .gap_1()
                        .flex_1()
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .child("Chapters")
                                .child(
                                    Button::new("new_chapter")
                                        .label("+ New")
                                        .on_click({
                                            let app_model = self.app_model.clone();
                                            move |_, _, cx| {
                                                eprintln!("New chapter button clicked!");
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        let chapter_id = domain::ChapterId::new();
                                                        let now = chrono::Utc::now();
                                                        
                                                        // Calculate order_index (max + 1, or 0 if no chapters)
                                                        let order_index = open_book.chapters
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
                                                        
                                                        // Insert chapter into storage
                                                        if let Err(e) = open_book.storage.insert_chapter(&chapter) {
                                                            eprintln!("Failed to create chapter: {}", e);
                                                            return;
                                                        }
                                                        
                                                        // Refresh cached chapters
                                                        if let Err(e) = open_book.refresh() {
                                                            eprintln!("Failed to refresh chapters: {}", e);
                                                            return;
                                                        }
                                                        
                                                        // Set as active chapter
                                                        open_book.active_chapter_id = Some(chapter_id);
                                                        
                                                        // Save snapshot
                                                        if let Err(e) = open_book.save_snapshot() {
                                                            eprintln!("Failed to save snapshot: {}", e);
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                )
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .children(book.chapters.iter().enumerate().map(|(idx, chapter)| {
                                    let chapter_id = chapter.id;
                                    let title = chapter.title.clone();
                                    let title_for_click = title.clone();
                                    Button::new(("chapter", idx))
                                        .label(title)
                                        .on_click({
                                            let app_model = self.app_model.clone();
                                            move |_, _, cx| {
                                                eprintln!("Chapter button clicked: {}", title_for_click);
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        open_book.active_chapter_id = Some(chapter_id);
                                                    }
                                                });
                                            }
                                        })
                                }))
                        )
                )
                .child(
                    // Notes section
                    v_flex()
                        .gap_1()
                        .child("Notes")
                        .child(
                            v_flex()
                                .gap_1()
                                .children(book.notes.iter().take(5).enumerate().map(|(idx, note)| {
                                    Button::new(("note", idx))
                                        .label(note.title.clone())
                                        .on_click({
                                            let title = note.title.clone();
                                            move |_, _, _| {
                                                println!("Open note: {}", title);
                                            }
                                        })
                                }))
                        )
                )
                .child(
                    // Resources section
                    v_flex()
                        .gap_1()
                        .child("Resources")
                        .child(
                            v_flex()
                                .gap_1()
                                .children(book.resources.iter().take(5).enumerate().map(|(idx, resource)| {
                                    let name = resource.name.clone();
                                    let kind_str = match resource.kind {
                                        ResourceKind::Character => "Character",
                                        ResourceKind::Place => "Place",
                                        ResourceKind::Object => "Object",
                                    };
                                    Button::new(("resource", idx))
                                        .label(format!("{}: {}", kind_str, resource.name))
                                        .on_click(move |_, _, _| {
                                            println!("Open resource: {}", name);
                                        })
                                }))
                        )
                )
                .child(
                    // Sync button at the bottom
                    cx.new(|_cx| SyncButton::new(self.app_model.clone()))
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
