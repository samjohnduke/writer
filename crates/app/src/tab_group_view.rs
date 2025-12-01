use crate::app_model::AppModel;
use crate::chapter_editor::ChapterEditor;
use crate::tab_group::TabGroup;
use domain::ChapterId;
use gpui::*;
use gpui_component::{button::{Button, ButtonVariants}, h_flex, v_flex};
use std::collections::HashMap;

/// A view that renders a tab group with its tabs and active content
pub struct TabGroupView {
    app_model: Entity<AppModel>,
    tab_group: TabGroup,
    /// Map of chapter_id to ChapterEditor entity
    editors: HashMap<ChapterId, Entity<ChapterEditor>>,
}

impl TabGroupView {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            tab_group: TabGroup::new(),
            editors: HashMap::new(),
        }
    }

    pub fn ensure_tab(&mut self, chapter_id: ChapterId, title: String) {
        self.tab_group.ensure_tab(chapter_id, title);
    }

    pub fn set_active(&mut self, chapter_id: ChapterId) {
        self.tab_group.set_active(chapter_id);
    }

    pub fn close_tab(&mut self, chapter_id: ChapterId) -> Option<ChapterId> {
        // Remove editor when closing tab
        self.editors.remove(&chapter_id);
        self.tab_group.close_tab(chapter_id)
    }

    /// Remove tabs that are no longer in the active book
    pub fn sync_with_app_model(&mut self, cx: &mut Context<Self>) {
        let app = self.app_model.read(cx);
        if let Some(open_book) = app.active_book() {
            let valid_chapter_ids: std::collections::HashSet<_> = open_book.chapters.iter()
                .map(|c| c.id)
                .collect();
            
            // Remove tabs for chapters that no longer exist
            let tabs_to_remove: Vec<ChapterId> = self.tab_group.tabs.iter()
                .filter_map(|(id, _)| {
                    if !valid_chapter_ids.contains(id) {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .collect();
            
            for chapter_id in tabs_to_remove {
                self.editors.remove(&chapter_id);
                self.tab_group.close_tab(chapter_id);
            }
            
            // If active tab is no longer valid, clear it
            if let Some(active_id) = self.tab_group.active_tab {
                if !valid_chapter_ids.contains(&active_id) {
                    self.tab_group.active_tab = None;
                }
            }
        } else {
            // No book open, clear all tabs
            self.editors.clear();
            self.tab_group.tabs.clear();
            self.tab_group.active_tab = None;
        }
    }

    pub fn active_tab(&self) -> Option<ChapterId> {
        self.tab_group.active_tab
    }

    pub fn tabs(&self) -> &[(ChapterId, String)] {
        &self.tab_group.tabs
    }
}

impl Render for TabGroupView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();
        
        // Sync tabs with app model (remove closed/invalid tabs)
        self.sync_with_app_model(cx);

        // Get or create editor for active tab
        let active_editor = if let Some(active_id) = self.tab_group.active_tab {
            // Ensure editor exists for active tab
            if !self.editors.contains_key(&active_id) {
                let editor = cx.new(|_cx| ChapterEditor::new(app_model.clone(), active_id));
                self.editors.insert(active_id, editor.clone());
                Some(editor)
            } else {
                self.editors.get(&active_id).cloned()
            }
        } else {
            None
        };

        // Render tab bar
        let tab_bar = if self.tab_group.tabs.is_empty() {
            h_flex()
                .h_8()
                .w_full()
                .bg(rgb(0x2d2d2d))
                .border_b(px(1.0))
                .border_color(rgb(0x333333))
        } else {
            h_flex()
                .h_8()
                .w_full()
                .bg(rgb(0x2d2d2d))
                .border_b(px(1.0))
                .border_color(rgb(0x333333))
                .items_center()
                .gap_0()
                .children(self.tab_group.tabs.iter().enumerate().map(|(idx, (chapter_id, title))| {
                    let is_active = self.tab_group.active_tab == Some(*chapter_id);
                    let chapter_id_clone = *chapter_id;
                    let title_clone = title.clone();
                    let tab_id: SharedString = format!("tab_{}_{}", chapter_id.0, idx).into();
                    let close_id: SharedString = format!("close_tab_{}_{}", chapter_id.0, idx).into();
                    
                    Button::new(tab_id.clone())
                        .text() // Use text variant for minimal styling
                        .on_click({
                            let app_model = self.app_model.clone();
                            move |_, _, cx| {
                                app_model.update(cx, |app, _| {
                                    if let Some(open_book) = app.active_book_mut() {
                                        open_book.active_chapter_id = Some(chapter_id_clone);
                                    }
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
                                    // Tab title
                                    div()
                                        .text_color(if is_active { rgb(0xffffff) } else { rgb(0xcccccc) })
                                        .text_size(px(12.0))
                                        .child(title_clone.clone())
                                )
                                .child(
                                    // Close button
                                    Button::new(close_id.clone())
                                        .text()
                                        .label("×")
                                        .on_click({
                                            let app_model = self.app_model.clone();
                                            let chapter_id_to_close = chapter_id_clone;
                                            move |_, _, cx| {
                                                // Update app model - if this was the active chapter, switch to another
                                                app_model.update(cx, |app, _| {
                                                    if let Some(open_book) = app.active_book_mut() {
                                                        if open_book.active_chapter_id == Some(chapter_id_to_close) {
                                                            // Find another chapter to switch to
                                                            if let Some(other_chapter) = open_book.chapters.iter()
                                                                .find(|c| c.id != chapter_id_to_close) {
                                                                open_book.active_chapter_id = Some(other_chapter.id);
                                                            } else {
                                                                open_book.active_chapter_id = None;
                                                            }
                                                        }
                                                    }
                                                });
                                            }
                                        })
                                )
                        )
                }))
        };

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

