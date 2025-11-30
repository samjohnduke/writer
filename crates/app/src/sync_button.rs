use crate::app_model::{AppModel, SyncStatus};
use gpui::*;
use gpui_component::{button::Button, h_flex, v_flex, *};

pub struct SyncButton {
    app_model: Entity<AppModel>,
}

impl SyncButton {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self { app_model }
    }
}

impl Render for SyncButton {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();
        
        // Get sync status text as a String to avoid borrow checker issues
        let status_text: String = {
            let app = app_model.read(cx);
            if let Some(book) = app.active_book() {
                match &book.sync_status {
                    SyncStatus::Idle => "Not synced".to_string(),
                    SyncStatus::Syncing => "Syncing...".to_string(),
                    SyncStatus::Synced => "Synced".to_string(),
                    SyncStatus::Error(msg) => {
                        if msg.len() > 30 {
                            format!("Error: {}...", &msg[0..30])
                        } else {
                            format!("Error: {}", msg)
                        }
                    }
                }
            } else {
                "Not synced".to_string()
            }
        };
        
        v_flex()
            .gap_1()
            .p_2()
            .border_t(px(1.0))
            .border_color(rgb(0x444444))
            .child(
                Button::new("sync_button")
                    .label("🔄 Sync")
                    .on_click({
                        let app_model = app_model.clone();
                        move |_, _, cx| {
                            // For now, just show a message
                            // Full async sync integration would require proper gpui async support
                            app_model.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    open_book.sync_status = SyncStatus::Error(
                                        "Sync requires async runtime integration".to_string()
                                    );
                                }
                            });
                        }
                    })
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_color(rgb(0x888888))
                    .text_size(px(12.0))
                    .child(status_text)
            )
    }
}
