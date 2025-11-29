use crate::app_model::AppModel;
use gpui::*;
use gpui_component::{button::{Button, ButtonVariants}, h_flex, v_flex, list::*, *};
use std::sync::Arc;

pub struct BookSelector {
    available_books: Arc<Vec<(domain::BookId, String, std::path::PathBuf)>>,
}

impl BookSelector {
    pub fn new() -> Self {
        Self {
            available_books: Arc::new(Vec::new()),
        }
    }
}

impl Render for BookSelector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Discover books on first render
        if self.available_books.is_empty() {
            if let Ok(books) = AppModel::discover_books() {
                self.available_books = Arc::new(books);
            }
        }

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
                            .on_click(|_, _, _| {
                                // TODO: Open dialog to create new book
                                println!("Create new book");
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
                                .children(self.available_books.iter().enumerate().map(|(idx, (_, title, _))| {
                                    let title_clone = title.clone();
                                    Button::new(("book", idx))
                                        .label(title.clone())
                                        .on_click(move |_, _, _| {
                                            println!("Open book: {}", title_clone);
                                            // TODO: Open the book
                                        })
                                }))
                        }
                    )
            )
    }
}
