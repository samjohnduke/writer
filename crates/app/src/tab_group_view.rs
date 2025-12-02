use crate::app_model::AppModel;
use crate::chapter_editor::ChapterEditor;
use domain::ChapterId;
use gpui::*;
use gpui_component::{button::{Button, ButtonVariants}, h_flex, v_flex};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A view that renders a tab group with its tabs and active content
/// The tabs are determined by the open_editors passed from RootView
pub struct TabGroupView {
    app_model: Entity<AppModel>,
    /// Open editors passed from RootView (chapter_id -> editor)
    open_editors: HashMap<ChapterId, Entity<ChapterEditor>>,
    /// Shared channel for requesting tab closes (chapter_id -> close request)
    close_requests: Arc<Mutex<Vec<ChapterId>>>,
}

impl TabGroupView {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            open_editors: HashMap::new(),
            close_requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Update the open editors from RootView
    pub fn update_open_editors(&mut self, editors: HashMap<ChapterId, Entity<ChapterEditor>>) {
        self.open_editors = editors;
    }

    /// Get close requests and clear them
    pub fn take_close_requests(&mut self) -> Vec<ChapterId> {
        self.close_requests.lock().unwrap().drain(..).collect()
    }
}

impl Render for TabGroupView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();
        
        // Get open chapter IDs, chapter titles, and active chapter from app model (source of truth)
        let (open_chapter_ids, chapter_titles, active_chapter_id) = {
            let app = app_model.read(cx);
            if let Some(open_book) = app.active_book() {
                let open_ids: std::collections::HashSet<ChapterId> = open_book.open_chapters().clone();
                let titles: HashMap<ChapterId, String> = open_book.chapters.iter()
                    .map(|c| (c.id, c.title.clone()))
                    .collect();
                (open_ids, titles, open_book.active_chapter_id)
            } else {
                (std::collections::HashSet::new(), HashMap::new(), None)
            }
        };

        // Build tabs from open_chapter_ids (from app model) matched with editors
        let tabs: Vec<(ChapterId, String, Entity<ChapterEditor>)> = open_chapter_ids.iter()
            .filter_map(|chapter_id| {
                // Get title and editor for this chapter
                chapter_titles.get(chapter_id)
                    .and_then(|title| {
                        self.open_editors.get(chapter_id).map(|editor| {
                            (*chapter_id, title.clone(), editor.clone())
                        })
                    })
            })
            .collect();

        // Render tab bar
        let tab_bar = if tabs.is_empty() {
            h_flex()
                .h_8()
                .w_full()
                .bg(rgb(0x2d2d2d))
                .border_b(px(1.0))
                .border_color(rgb(0x333333))
        } else {
            let close_requests = self.close_requests.clone();
            h_flex()
                .h_8()
                .w_full()
                .bg(rgb(0x2d2d2d))
                .border_b(px(1.0))
                .border_color(rgb(0x333333))
                .items_center()
                .gap_0()
                .children(tabs.iter().map(|(chapter_id, title, _editor)| {
                    let is_active = active_chapter_id == Some(*chapter_id);
                    let chapter_id_clone = *chapter_id;
                    let title_clone = title.clone();
                    // Use chapter_id as the key to ensure proper re-rendering when tabs are removed
                    let tab_id: SharedString = format!("tab_{}", chapter_id.0).into();
                    let close_id: SharedString = format!("close_tab_{}", chapter_id.0).into();
                    
                    Button::new(tab_id.clone())
                        .text()
                        .on_click({
                            let app_model = app_model.clone();
                            move |_, _, cx| {
                                app_model.update(cx, |app, _| {
                                    let _ = app.set_active_chapter(chapter_id_clone);
                                });
                            }
                        })
                        .child(
                            h_flex()
                                .h_full()
                                .px_3()
                                .items_center()
                                .gap_2()
                                .bg(if is_active { rgb(0x1e1e1e) } else { rgb(0x2d2d2d) })
                                .border_r(px(1.0))
                                .border_color(rgb(0x333333))
                                .child(
                                    div()
                                        .text_color(if is_active { rgb(0xffffff) } else { rgb(0xcccccc) })
                                        .text_size(px(12.0))
                                        .child(title_clone.clone())
                                )
                                .child(
                                    Button::new(close_id.clone())
                                        .text()
                                        .label("×")
                                        .on_click({
                                            let close_requests = close_requests.clone();
                                            move |_, _, _cx| {
                                                // Request tab close (will be handled by RootView which calls AppModel.close_chapter)
                                                close_requests.lock().unwrap().push(chapter_id_clone);
                                                // Re-render will be triggered when RootView processes the close request
                                            }
                                        })
                                )
                        )
                }))
        };

        // Get active editor
        let active_editor = active_chapter_id.and_then(|active_id| {
            self.open_editors.get(&active_id).cloned()
        });

        // Render content area
        let content = if let Some(editor) = active_editor {
            editor
        } else {
            return v_flex()
                .size_full()
                .child(tab_bar)
                .child(
                    div()
                        .flex_1()
                        .size_full()
                        .child(
                            v_flex()
                                .size_full()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(0x888888))
                                .child("No tab selected")
                        )
                );
        };

        v_flex()
            .size_full()
            .child(tab_bar)
            .child(
                div()
                    .flex_1()
                    .size_full()
                    .child(content)
            )
    }
}
