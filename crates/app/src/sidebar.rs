use crate::app_model::AppModel;
use crate::notes_panel::NotesPanel;
use crate::resources_panel::ResourcesPanel;
use crate::search_panel::SearchPanel;
use gpui::*;
use gpui_component::{button::Button, h_flex, v_flex};

#[derive(Clone, Copy, PartialEq)]
pub enum SidebarTab {
    Notes,
    Resources,
    Search,
}

pub struct Sidebar {
    app_model: Entity<AppModel>,
}

impl Sidebar {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
        }
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();
        
        // Get active tab from app model
        let active_tab_str = {
            let app = app_model.read(cx);
            if let Some(book) = app.active_book() {
                book.active_sidebar_tab.as_deref().unwrap_or("notes")
            } else {
                "notes"
            }
        };
        let active_tab = match active_tab_str {
            "resources" => SidebarTab::Resources,
            "search" => SidebarTab::Search,
            _ => SidebarTab::Notes,
        };
        
        // Create all panels
        let notes_panel = cx.new(|_cx| NotesPanel::new(app_model.clone()));
        let resources_panel = cx.new(|_cx| ResourcesPanel::new(app_model.clone()));
        let search_panel = cx.new(|_cx| SearchPanel::new(app_model.clone()));
        
        v_flex()
            .size_full()
            .w_64()
            .bg(rgb(0x252525))
            .child(
                // Tab bar
                h_flex()
                    .gap_0()
                    .border_b(px(1.0))
                    .border_color(rgb(0x444444))
                    .child(
                        Button::new("tab_notes")
                            .label("Notes")
                            .on_click({
                                let app_model = app_model.clone();
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            open_book.active_sidebar_tab = Some("notes".to_string());
                                        }
                                    });
                                }
                            })
                    )
                    .child(
                        Button::new("tab_resources")
                            .label("Resources")
                            .on_click({
                                let app_model = app_model.clone();
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            open_book.active_sidebar_tab = Some("resources".to_string());
                                        }
                                    });
                                }
                            })
                    )
                    .child(
                        Button::new("tab_search")
                            .label("Search")
                            .on_click({
                                let app_model = app_model.clone();
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            open_book.active_sidebar_tab = Some("search".to_string());
                                        }
                                    });
                                }
                            })
                    )
            )
            .child(
                // Tab content - conditionally show the active panel
                // Always render both but set height to 0 for inactive one
                v_flex()
                    .size_full()
                    .child(
                        // Notes panel
                        {
                            let mut container = v_flex().size_full();
                            if active_tab != SidebarTab::Notes {
                                container = container.h(px(0.0)).overflow_hidden();
                            }
                            container.child(notes_panel)
                        }
                    )
                    .child(
                        // Resources panel
                        {
                            let mut container = v_flex().size_full();
                            if active_tab != SidebarTab::Resources {
                                container = container.h(px(0.0)).overflow_hidden();
                            }
                            container.child(resources_panel)
                        }
                    )
                    .child(
                        // Search panel
                        {
                            let mut container = v_flex().size_full();
                            if active_tab != SidebarTab::Search {
                                container = container.h(px(0.0)).overflow_hidden();
                            }
                            container.child(search_panel)
                        }
                    )
            )
    }
}