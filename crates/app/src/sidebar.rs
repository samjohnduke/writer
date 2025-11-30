use crate::app_model::AppModel;
use crate::notes_panel::NotesPanel;
use crate::resources_panel::ResourcesPanel;
use gpui::*;
use gpui_component::{button::Button, h_flex, v_flex, *};

#[derive(Clone, Copy, PartialEq)]
pub enum SidebarTab {
    Notes,
    Resources,
}

pub struct Sidebar {
    app_model: Entity<AppModel>,
    active_tab: SidebarTab,
}

impl Sidebar {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            active_tab: SidebarTab::Notes,
        }
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();
        let active_tab = self.active_tab;
        
        // Create both panels
        let notes_panel = cx.new(|cx| NotesPanel::new(app_model.clone()));
        let resources_panel = cx.new(|cx| ResourcesPanel::new(app_model.clone()));
        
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
                                move |_, _, _| {
                                    // Tab will switch on next render
                                }
                            })
                    )
                    .child(
                        Button::new("tab_resources")
                            .label("Resources")
                            .on_click({
                                move |_, _, _| {
                                    // Tab will switch on next render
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
            )
    }
}