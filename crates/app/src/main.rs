use app::{AppModel, NavigationPanel, ChapterEditor};
use app::sidebar::Sidebar;
use gpui::*;
use gpui_component::{button::{Button, ButtonVariants}, h_flex, v_flex, Root};
use std::sync::Arc;

// Define our keyboard actions in a dedicated namespace, following gpui's actions! macro pattern.
actions!(app_actions, [ToggleSidebar]);

pub struct RootView {
    app_model: Entity<AppModel>,
    available_books: Arc<Vec<(domain::BookId, String, std::path::PathBuf)>>,
    nav_panel: Option<Entity<NavigationPanel>>,
    chapter_editor: Option<Entity<ChapterEditor>>,
    current_chapter_id: Option<domain::ChapterId>, // Track current chapter to detect changes
    sidebar: Option<Entity<Sidebar>>,
    sidebar_visible: bool,
    focus_handle: FocusHandle,
    active_activity: String, // "explorer", "search", etc.
    open_tabs: Vec<(domain::ChapterId, String)>, // Track open tabs
}

impl RootView {
    fn discover_books(&mut self) {
        if self.available_books.is_empty() {
            if let Ok(books) = AppModel::discover_books() {
                self.available_books = Arc::new(books);
            }
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_visible = !self.sidebar_visible;
        cx.notify();
    }

    // gpui-style action handler: called when the ToggleSidebar action is dispatched.
    fn on_toggle_sidebar(
        &mut self,
        _action: &ToggleSidebar,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_sidebar(cx);
    }

    fn ensure_tab_open(&mut self, chapter_id: domain::ChapterId, title: String) {
        if !self.open_tabs.iter().any(|(id, _)| *id == chapter_id) {
            self.open_tabs.push((chapter_id, title));
        }
    }

    fn close_tab(&mut self, chapter_id: domain::ChapterId, cx: &mut Context<Self>) {
        self.open_tabs.retain(|(id, _)| *id != chapter_id);
        // If we closed the active chapter, switch to another tab or clear selection
        if let Some(active_id) = self.current_chapter_id {
            if active_id == chapter_id {
                if let Some((new_id, _)) = self.open_tabs.first() {
                    self.current_chapter_id = Some(*new_id);
                    self.app_model.update(cx, |app, _| {
                        if let Some(open_book) = app.active_book_mut() {
                            open_book.active_chapter_id = Some(*new_id);
                        }
                    });
                } else {
                    self.current_chapter_id = None;
                    self.app_model.update(cx, |app, _| {
                        if let Some(open_book) = app.active_book_mut() {
                            open_book.active_chapter_id = None;
                        }
                    });
                }
            }
        }
        cx.notify();
    }

    fn sync_tabs_from_app_model(&mut self, cx: &mut Context<Self>) {
        let app = self.app_model.read(cx);
        if let Some(open_book) = app.active_book() {
            // Keep tabs in sync with chapters that have been opened
            // For now, just ensure current chapter is in tabs
            if let Some(chapter_id) = open_book.active_chapter_id {
                if let Some(chapter) = open_book.chapters.iter().find(|c| c.id == chapter_id) {
                    if !self.open_tabs.iter().any(|(id, _)| *id == chapter_id) {
                        self.open_tabs.push((chapter_id, chapter.title.clone()));
                    }
                }
            }
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Pull out some high-level state for the chrome (header, tab strip)
        let (active_book_title, active_chapter_title, all_chapters) = {
            let app = self.app_model.read(cx);
            if let Some(open_book) = app.active_book() {
                let chapter_title = open_book
                    .active_chapter_id
                    .and_then(|id| open_book.chapters.iter().find(|c| c.id == id))
                    .map(|c| c.title.clone());
                let chapters: Vec<(domain::ChapterId, String)> = open_book.chapters
                    .iter()
                    .map(|c| (c.id, c.title.clone()))
                    .collect();
                (Some(open_book.book.title.clone()), chapter_title, chapters)
            } else {
                (None, None, Vec::new())
            }
        };

        // Sync tabs with app model state
        self.sync_tabs_from_app_model(cx);
        
        // Ensure current chapter is in open tabs
        if let Some(chapter_id) = self.current_chapter_id {
            if let Some(title) = active_chapter_title.clone() {
                self.ensure_tab_open(chapter_id, title);
            }
        }

        // Build the main content view (navigation + editor + sidebar or book selector)
        let content = if self.app_model.read(cx).active_book().is_some() {
            // Initialize child views once and reuse them to preserve event handlers
            let nav_panel = self.nav_panel.get_or_insert_with(|| {
                cx.new(|_cx| NavigationPanel::new(self.app_model.clone()))
            }).clone();

            // Get current chapter_id from app model
            let current_chapter_id = self.app_model.read(cx)
                .active_book()
                .and_then(|book| book.active_chapter_id);

            // Create or destroy chapter editor based on chapter changes
            if current_chapter_id != self.current_chapter_id {
                // Chapter changed - drop old editor (subscriptions cleaned up automatically)
                self.chapter_editor = None;
                self.current_chapter_id = current_chapter_id;
            }

            // Get or create chapter editor for current chapter
            let chapter_editor = if let Some(chapter_id) = current_chapter_id {
                // Ensure tab is open
                if let Some(chapter) = all_chapters.iter().find(|(id, _)| *id == chapter_id) {
                    self.ensure_tab_open(chapter_id, chapter.1.clone());
                }
                Some(self.chapter_editor.get_or_insert_with(|| {
                    cx.new(|_cx| ChapterEditor::new(self.app_model.clone(), chapter_id))
                }).clone())
            } else {
                self.chapter_editor = None;
                None
            };

            let mut flex = h_flex()
                .size_full()
                .child(
                    // Navigation panel
                    nav_panel
                );

            // Add chapter editor if we have one, otherwise add placeholder
            if let Some(editor) = chapter_editor {
                flex = flex.child(editor);
            } else {
                flex = flex.child(
                    // Empty placeholder when no chapter is selected
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(0x888888))
                        .child("No chapter selected")
                );
            }

            // Conditionally add sidebar based on visibility
            if self.sidebar_visible {
                let sidebar = self.sidebar.get_or_insert_with(|| {
                    cx.new(|_cx| Sidebar::new(self.app_model.clone()))
                }).clone();
                flex = flex.child(sidebar);
            }

            flex.into_element()
        } else {
            // Show book selector when no book is open
            self.discover_books();
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_4()
                .p_8()
                .child("Writer")
                .child(
                    v_flex()
                        .gap_2()
                        .w_96()
                        .child(
                            Button::new("new_book")
                                .primary()
                                .label("New Book")
                                .on_click({
                                    let app_model = self.app_model.clone();
                                    move |_, _, cx| {
                                        eprintln!("New Book button clicked!");
                                        app_model.update(cx, |app, _| {
                                            match app.create_book("New Book".to_string()) {
                                                Ok(_) => {
                                                    eprintln!("Book created successfully");
                                                }
                                                Err(e) => {
                                                    eprintln!("Failed to create book: {}", e);
                                                }
                                            }
                                        });
                                    }
                                }),
                        )
                        .child("Or open an existing book:")
                        .child(
                            if self.available_books.is_empty() {
                                v_flex()
                                    .p_4()
                                    .text_color(rgb(0x888888))
                                    .child("No books found. Create a new book to get started.")
                            } else {
                                v_flex()
                                    .gap_1()
                                    .children(self.available_books.iter().enumerate().map(|(idx, (_, title, path))| {
                                        let title_clone = title.clone();
                                        let path_clone = path.clone();
                                        let app_model = self.app_model.clone();
                                        Button::new(("book", idx))
                                            .label(title.clone())
                                            .on_click(move |_, _, cx| {
                                                app_model.update(cx, |app, _| {
                                                    match app.open_book(path_clone.clone()) {
                                                        Ok(_) => {
                                                            println!("Opened book: {}", title_clone);
                                                        }
                                                        Err(e) => {
                                                            eprintln!("Failed to open book: {}", e);
                                                        }
                                                    }
                                                });
                                            })
                                    }))
                            }
                        )
                )
                .into_element()
        };

        // Activity Bar (leftmost vertical bar)
        let activity_bar = v_flex()
            .w_12()
            .bg(rgb(0x181818))
            .border_r(px(1.0))
            .border_color(rgb(0x333333))
            .items_center()
            .pt_2()
            .gap_0()
            .child(
                // Explorer icon (active)
                div()
                    .w_full()
                    .h_12()
                    .items_center()
                    .justify_center()
                    .bg(if self.active_activity == "explorer" { rgb(0x2d2d2d) } else { rgb(0x181818) })
                    .cursor_pointer()
                    .text_size(px(18.0))
                    .child("📁")
            )
            .child(
                // Search icon
                div()
                    .w_full()
                    .h_12()
                    .items_center()
                    .justify_center()
                    .bg(if self.active_activity == "search" { rgb(0x2d2d2d) } else { rgb(0x181818) })
                    .cursor_pointer()
                    .text_size(px(18.0))
                    .child("🔍")
            );

        // Top bar with navigation and menu
        let top_bar = h_flex()
            .h_8()
            .w_full()
            .bg(rgb(0x1e1e1e))
            .border_b(px(1.0))
            .border_color(rgb(0x333333))
            .items_center()
            .px_2()
            .gap_2()
            .text_color(rgb(0xcccccc))
            .text_size(px(12.0))
            .child(
                // Navigation arrows - minimal icon buttons
                h_flex()
                    .gap_0()
                    .items_center()
                    .child(
                        div()
                            .w_6()
                            .h_6()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xcccccc))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .child("←")
                    )
                    .child(
                        div()
                            .w_6()
                            .h_6()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xcccccc))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .child("→")
                    )
            )
            .child(
                // File path / book title
                h_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(
                        active_book_title
                            .clone()
                            .unwrap_or_else(|| "No book open".to_string())
                    )
            )
            .child(
                // Right side menu
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        // Sign in button - minimal text button
                        div()
                            .px_3()
                            .py_1()
                            .text_color(rgb(0xcccccc))
                            .text_size(px(12.0))
                            .cursor_pointer()
                            .child("Sign in")
                    )
                    .child(
                        // Settings icon button
                        div()
                            .w_6()
                            .h_6()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xcccccc))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .child("⚙")
                    )
            );

        // Tab bar
        let tab_bar = h_flex()
            .h_8()
            .w_full()
            .bg(rgb(0x2d2d2d))
            .border_b(px(1.0))
            .border_color(rgb(0x333333))
            .items_center()
            .gap_0()
            .children(self.open_tabs.iter().enumerate().map(|(idx, (chapter_id, title))| {
                let is_active = self.current_chapter_id == Some(*chapter_id);
                let chapter_id_clone = *chapter_id;
                let title_clone = title.clone();
                let tab_id: SharedString = format!("tab_{}", idx).into();
                let close_id: SharedString = format!("close_tab_{}", idx).into();
                
                h_flex()
                    .h_full()
                    .px_3()
                    .items_center()
                    .gap_2()
                    .bg(if is_active { rgb(0x1e1e1e) } else { rgb(0x2d2d2d) })
                    .border_r(px(1.0))
                    .border_color(rgb(0x333333))
                    .child(
                        // Tab title - clickable via Button
                        Button::new(tab_id.clone())
                            .label(title_clone.clone())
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
                    )
                    .child(
                        // Close button - small, subtle
                        Button::new(close_id.clone())
                            .label("×")
                            .on_click({
                                let app_model = self.app_model.clone();
                                let chapter_id_to_close = chapter_id_clone;
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            if open_book.active_chapter_id == Some(chapter_id_to_close) {
                                                open_book.active_chapter_id = None;
                                            }
                                        }
                                    });
                                }
                            })
                    )
            }));

        // Status bar
        let status_bar = h_flex()
            .h_6()
            .w_full()
            .bg(rgb(0x007acc))
            .items_center()
            .justify_between()
            .px_2()
            .text_color(rgb(0xffffff))
            .text_size(px(11.0))
            .child(
                // Left side icons
                h_flex()
                    .gap_2()
                    .items_center()
                    .child("🔀") // Git icon
                    .child("⚠") // Problems icon
                    .child("🔍") // Search icon
                    .child("✓") // Checkmark icon
            )
            .child(
                // Right side info
                h_flex()
                    .gap_3()
                    .items_center()
                    .child("1:1") // Line:Column
                    .child("Markdown") // File type
                    .child("Z") // Zoom level
                    .child("⇄") // Word wrap
                    .child("☰") // Split editor
                    .child("🔔") // Notifications
            );

        // Main layout: Activity Bar + Content Area
        let main_layout = h_flex()
            .size_full()
            .child(activity_bar)
            .child(
                v_flex()
                    .flex_1()
                    .size_full()
                    .child(top_bar)
                    .child(tab_bar)
                    .child(
                        div()
                            .flex_1()
                            .size_full()
                            .track_focus(&self.focus_handle)
                            .child(content)
                    )
                    .child(status_bar)
            );

        // Wrap everything in a key_context + on_action + focus tracking,
        // following gpui's documented key_dispatch pattern.
        v_flex()
            .size_full()
            .bg(rgb(0x1e1e1e))
            .key_context("app")
            .on_action(cx.listener(RootView::on_toggle_sidebar))
            .child(main_layout)
    }
}

fn main() {
    let app = Application::new();

    app.run(move |cx| {
        // Initialize gpui-component - must be called before using any components
        gpui_component::init(cx);

        // Register keybindings once at app startup, gpui-style.
        cx.bind_keys(vec![
            // ctrl-b to toggle the sidebar in the "app" key context
            KeyBinding::new("ctrl-b", ToggleSidebar, Some("app")),
        ]);

        let app_model = cx.new(|_| AppModel::new());
        
        cx.spawn(async move |cx| {
            cx.open_window(WindowOptions::default(), |window, cx| {
                let view = cx.new(|cx| RootView {
                    app_model: app_model.clone(),
                    available_books: Arc::new(Vec::new()),
                    nav_panel: None,
                    chapter_editor: None,
                    current_chapter_id: None,
                    sidebar: None,
                    sidebar_visible: false,
                    focus_handle: cx.focus_handle(),
                    active_activity: "explorer".to_string(),
                    open_tabs: Vec::new(),
                });
                // Root must be the first level view in the window
                let root = cx.new(|cx| Root::new(view, window, cx));
                
                // Try to set up keyboard handler after Root is created
                // Use a workaround: we'll handle keyboard events through the view's render method
                // For now, keyboard shortcuts are disabled until we find the correct API
                
                root
            })?;

            Ok::<_, anyhow::Error>(())
        })
        .detach();
    });
}