use app::{AppModel, NavigationPanel, ChapterEditor};
use app::sidebar::Sidebar;
use gpui::*;
use gpui_component::{button::{Button, ButtonVariants}, h_flex, v_flex, Root};
use std::sync::Arc;

pub struct RootView {
    app_model: Entity<AppModel>,
    available_books: Arc<Vec<(domain::BookId, String, std::path::PathBuf)>>,
    nav_panel: Option<Entity<NavigationPanel>>,
    chapter_editor: Option<Entity<ChapterEditor>>,
    sidebar: Option<Entity<Sidebar>>,
}

impl RootView {
    fn discover_books(&mut self) {
        if self.available_books.is_empty() {
            if let Ok(books) = AppModel::discover_books() {
                self.available_books = Arc::new(books);
            }
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.app_model.read(cx).active_book().is_some() {
            // Initialize child views once and reuse them to preserve event handlers
            // Entity should be Copy, so we can clone it
            let nav_panel = self.nav_panel.get_or_insert_with(|| {
                cx.new(|_cx| NavigationPanel::new(self.app_model.clone()))
            }).clone();
            let chapter_editor = self.chapter_editor.get_or_insert_with(|| {
                cx.new(|_cx| ChapterEditor::new(self.app_model.clone()))
            }).clone();
            let sidebar = self.sidebar.get_or_insert_with(|| {
                cx.new(|_cx| Sidebar::new(self.app_model.clone()))
            }).clone();
            
            h_flex()
                .size_full()
                .child(
                    // Navigation panel
                    nav_panel
                )
                .child(
                    // Chapter editor
                    chapter_editor
                )
                .child(
                    // Right sidebar with tabs for Resources and Search
                    sidebar
                )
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
        }
    }
}

fn main() {
    let app = Application::new();

    app.run(move |cx| {
        // Initialize gpui-component - must be called before using any components
        gpui_component::init(cx);

        let app_model = cx.new(|_| AppModel::new());
        
        cx.spawn(async move |cx| {
            cx.open_window(WindowOptions::default(), |window, cx| {
                let view = cx.new(|_| RootView {
                    app_model: app_model.clone(),
                    available_books: Arc::new(Vec::new()),
                    nav_panel: None,
                    chapter_editor: None,
                    sidebar: None,
                });
                // Root must be the first level view in the window
                cx.new(|cx| Root::new(view, window, cx))
            })?;

            Ok::<_, anyhow::Error>(())
        })
        .detach();
    });
}