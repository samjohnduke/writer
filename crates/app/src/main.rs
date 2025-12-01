use app::{AppModel, NavigationPanel, TabGroupView};
use app::sidebar::Sidebar;
use app::styled_button;
use gpui::*;
use gpui_component::{button::Button, h_flex, v_flex, Root};
use gpui_component::resizable::{
    h_resizable, resizable_panel,
};
use gpui_component::theme::Theme;
use std::sync::Arc;

// Define our keyboard actions in a dedicated namespace, following gpui's actions! macro pattern.
actions!(app_actions, [ToggleSidebar]);

pub struct RootView {
    app_model: Entity<AppModel>,
    available_books: Arc<Vec<(domain::BookId, String, std::path::PathBuf)>>,
    nav_panel: Option<Entity<NavigationPanel>>,
    /// Tab groups - can have 1 or more for split view
    tab_groups: Vec<Entity<TabGroupView>>,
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

    /// Ensure we have at least one tab group
    fn ensure_tab_group(&mut self, cx: &mut Context<Self>) -> Entity<TabGroupView> {
        if self.tab_groups.is_empty() {
            let tab_group = cx.new(|_cx| TabGroupView::new(self.app_model.clone()));
            self.tab_groups.push(tab_group.clone());
            tab_group
        } else {
            self.tab_groups[0].clone()
        }
    }

    /// Sync tabs with app model - ensure current chapter is in the active tab group
    fn sync_tabs_from_app_model(&mut self, cx: &mut Context<Self>) {
        let (chapter_id, chapter_title) = {
            let app = self.app_model.read(cx);
            if let Some(open_book) = app.active_book() {
                if let Some(ch_id) = open_book.active_chapter_id {
                    if let Some(chapter) = open_book.chapters.iter().find(|c| c.id == ch_id) {
                        (Some(ch_id), Some(chapter.title.clone()))
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        };
        
        if let (Some(ch_id), Some(title)) = (chapter_id, chapter_title) {
            let _tab_group = self.ensure_tab_group(cx);
            _tab_group.update(cx, |tg, _| {
                tg.ensure_tab(ch_id, title);
                tg.set_active(ch_id);
            });
        }
        // Note: TabGroupView handles syncing/removing invalid tabs in its own render method
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Pull out some high-level state for the chrome (header)
        let active_book_title = {
            let app = self.app_model.read(cx);
            if let Some(open_book) = app.active_book() {
                Some(open_book.book.title.clone())
            } else {
                None
            }
        };

        // Sync tabs with app model state
        self.sync_tabs_from_app_model(cx);

        // Build the main content view (navigation + tab groups + sidebar or book selector)
        let content = if self.app_model.read(cx).active_book().is_some() {
            // Initialize child views once and reuse them to preserve event handlers
            let nav_panel = self.nav_panel.get_or_insert_with(|| {
                cx.new(|_cx| NavigationPanel::new(self.app_model.clone()))
            }).clone();

            // Ensure we have at least one tab group (created if needed in ensure_tab_group)
            let _tab_group = self.ensure_tab_group(cx);

            // Build resizable horizontal layout: nav panel + tab groups area + sidebar
            let mut resizable = h_resizable("main-layout");

            // Navigation panel (resizable, left side)
            resizable = resizable.child(
                resizable_panel()
                    .size(px(256.0)) // w_64 = 256px
                    .size_range(px(150.0)..px(500.0)) // Allow resizing between 150px and 500px
                    .child(
                        div()
                            .size_full()
                            .border_r(px(1.0))
                            .border_color(rgb(0x1e1e1e)) // Match background to cover white handle border
                            .child(nav_panel)
                    )
            );

            // Tab groups area (flexible middle section)
            if self.tab_groups.is_empty() {
                // Shouldn't happen due to ensure_tab_group, but handle gracefully
                resizable = resizable.child(
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(0x888888))
                        .child("No tab group")
                        .into_any_element()
                );
            } else {
                // Render tab groups side by side (for now just one, but can be extended)
                let tab_groups_flex = h_flex()
                    .flex_1()
                    .size_full()
                    .children(self.tab_groups.iter().map(|tg| tg.clone()));
                
                resizable = resizable.child(
                    tab_groups_flex.into_any_element()
                );
            }

            // Sidebar (resizable, right side) - conditionally visible
            if self.sidebar_visible {
                let sidebar = self.sidebar.get_or_insert_with(|| {
                    cx.new(|_cx| Sidebar::new(self.app_model.clone()))
                }).clone();
                
                resizable = resizable.child(
                    resizable_panel()
                        .size(px(256.0)) // w_64 = 256px
                        .size_range(px(150.0)..px(500.0)) // Allow resizing between 150px and 500px
                        .child(
                            div()
                                .size_full()
                                .border_l(px(1.0))
                                .border_color(rgb(0x1e1e1e)) // Match background to cover white handle border
                                .child(sidebar)
                        )
                );
            }

            // Wrap in a container with background color to match the border
            div()
                .size_full()
                .bg(rgb(0x1e1e1e))
                .child(resizable)
                .into_element()
        } else {
            // Show book selector when no book is open
            self.discover_books();
            div()
                .size_full()
                .bg(rgb(0x1e1e1e))
                .child(
                    h_resizable("book-selector-layout")
                        .child(
                            resizable_panel()
                                .child(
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
                                                    // Use styled button helper for better default styling
                                                    styled_button::styled_button_simple("new_book")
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
                                )
                        )
                )
                .into_element()
        };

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

        // Main layout: Content Area
        let main_layout = v_flex()
            .size_full()
            .child(top_bar)
            .child(
                div()
                    .flex_1()
                    .size_full()
                    .track_focus(&self.focus_handle)
                    .child(content)
            )
            .child(status_bar);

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

        // Customize theme to set border colors to match dark background
        let theme = Theme::global_mut(cx);
        let dark_border = rgb(0x1e1e1e).into();
        theme.border = dark_border;
        theme.drag_border = dark_border;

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
                    tab_groups: Vec::new(),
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