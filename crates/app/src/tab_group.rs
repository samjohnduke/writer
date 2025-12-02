use domain::ChapterId;

/// A tab group contains multiple tabs and tracks which one is active
pub struct TabGroup {
    pub tabs: Vec<(ChapterId, String)>, // (chapter_id, title)
    pub active_tab: Option<ChapterId>,
}

impl TabGroup {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    pub fn ensure_tab(&mut self, chapter_id: ChapterId, title: String) {
        if let Some((_, existing_title)) = self.tabs.iter_mut().find(|(id, _)| *id == chapter_id) {
            // Update title if tab already exists
            *existing_title = title;
        } else {
            // Add new tab if it doesn't exist
            self.tabs.push((chapter_id, title));
        }
    }

    pub fn set_active(&mut self, chapter_id: ChapterId) {
        if self.tabs.iter().any(|(id, _)| *id == chapter_id) {
            self.active_tab = Some(chapter_id);
        }
    }

    pub fn close_tab(&mut self, chapter_id: ChapterId) -> Option<ChapterId> {
        self.tabs.retain(|(id, _)| *id != chapter_id);
        
        // If we closed the active tab, switch to another one
        if self.active_tab == Some(chapter_id) {
            if let Some((new_id, _)) = self.tabs.first() {
                self.active_tab = Some(*new_id);
                Some(*new_id)
            } else {
                self.active_tab = None;
                None
            }
        } else {
            self.active_tab
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }
}

