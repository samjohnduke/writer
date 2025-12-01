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
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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

        // Wrap content in a key_context + on_action + focus tracking,
        // following gpui's documented key_dispatch pattern.
        div()
            .size_full()
            .key_context("app")
            .on_action(cx.listener(RootView::on_toggle_sidebar))
            .child(
                div()
                    .size_full()
                    .track_focus(&self.focus_handle)
                    .child(content),
            )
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