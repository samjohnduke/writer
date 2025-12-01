use crate::app_model::AppModel;
use domain::Chapter;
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
                .w_64()
                .size_full()
                .gap_0()
                .bg(rgb(0x252525))
                .text_color(rgb(0xcccccc))
                .child(
                    // Explorer header
                    h_flex()
                        .h_8()
                        .items_center()
                        .px_3()
                        .bg(rgb(0x2d2d2d))
                        .border_b(px(1.0))
                        .border_color(rgb(0x333333))
                        .text_size(px(11.0))
                        .text_color(rgb(0xcccccc))
                        .child("EXPLORER")
                )
                .child(
                    // Book title / root folder
                    h_flex()
                        .h_8()
                        .items_center()
                        .px_3()
                        .gap_2()
                        .bg(rgb(0x252525))
                        .border_b(px(1.0))
                        .border_color(rgb(0x333333))
                        .child("📁")
                        .child(book.book.title.clone())
                )
                .child(
                    // Chapters list (file explorer style)
                    v_flex()
                        .flex_1()
                        .gap_0()
                        .children(book.chapters.iter().enumerate().map(|(idx, chapter)| {
                            let chapter_id = chapter.id;
                            let title = chapter.title.clone();
                            let is_active = book.active_chapter_id == Some(chapter_id);
                            
                            h_flex()
                                .h_6()
                                .items_center()
                                .px_3()
                                .gap_2()
                                .bg(if is_active { rgb(0x094771) } else { rgb(0x252525) })
                                .child("📄") // File icon
                                .child(
                                    Button::new(("chapter", idx))
                                        .label(title.clone())
                                        .on_click({
                                            let app_model = self.app_model.clone();
                                            move |_, _, cx| {
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        open_book.active_chapter_id = Some(chapter_id);
                                                    }
                                                });
                                            }
                                        })
                                )
                        }))
                        .child(
                            // New chapter button at bottom
                            h_flex()
                                .h_6()
                                .items_center()
                                .px_3()
                                .gap_2()
                                .child("+")
                                .child(
                                    Button::new("new_chapter")
                                        .label("New Chapter")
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
