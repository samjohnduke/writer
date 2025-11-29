use crate::app_model::AppModel;
use domain::ChapterId;
use gpui::*;
use gpui_component::{h_flex, v_flex, *};

pub struct ChapterEditor {
    app_model: Entity<AppModel>,
    chapter_id: Option<ChapterId>,
}

impl ChapterEditor {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            chapter_id: None,
        }
    }
}

impl Render for ChapterEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app_model.read(cx);
        let active_book = app.active_book();
        
        if let Some(book) = active_book {
            if let Some(chapter_id) = book.active_chapter_id {
                // Find the chapter
                if let Some(chapter) = book.chapters.iter().find(|c| c.id == chapter_id) {
                    // Get text from BookDoc
                    let text_key = domain::BookDoc::chapter_text_key(chapter_id);
                    let text = book.doc.get_text(&text_key);
                    
                    // Update chapter_id tracking
                    if self.chapter_id != Some(chapter_id) {
                        self.chapter_id = Some(chapter_id);
                    }
                    
                    v_flex()
                        .size_full()
                        .bg(rgb(0x1e1e1e))
                        .p_4()
                        .text_color(rgb(0xffffff))
                        .child(
                            // Chapter title
                            v_flex()
                                .gap_2()
                                .pb_4()
                                .border_b(px(1.0))
                                .border_color(rgb(0x444444))
                                .child(chapter.title.clone())
                        )
                        .child(
                            // Text content display (editing will be added later)
                            v_flex()
                                .flex_1()
                                .pt_4()
                                .child(
                                    if text.is_empty() {
                                        v_flex()
                                            .text_color(rgb(0x666666))
                                            .child("Start writing...")
                                    } else {
                                        v_flex()
                                            .text_color(rgb(0xffffff))
                                            .child(text)
                                    }
                                )
                        )
                } else {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(0x888888))
                        .child("Chapter not found")
                }
            } else {
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(0x888888))
                    .child("No chapter selected")
            }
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
