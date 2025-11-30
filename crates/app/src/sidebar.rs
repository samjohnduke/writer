use crate::app_model::AppModel;
use crate::resources_panel::ResourcesPanel;
use gpui::*;
use gpui_component::v_flex;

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
        
        // Create resources panel
        let resources_panel = cx.new(|_cx| ResourcesPanel::new(app_model.clone()));
        
        v_flex()
            .size_full()
            .w_64()
            .bg(rgb(0x252525))
            .child(resources_panel)
    }
}