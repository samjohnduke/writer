use crate::app_model::AppModel;
use domain::{Chapter, Note, Resource};
use gpui::{SharedString, *};
use gpui_component::{button::Button, h_flex, v_flex, input::{Input, InputState, InputEvent}, *};

pub struct SearchPanel {
    app_model: Entity<AppModel>,
    search_input_state: Option<Entity<InputState>>,
    search_query: String,
    search_results: Vec<SearchResult>,
}

#[derive(Clone, Debug)]
enum SearchResult {
    Chapter(domain::ChapterId, String, String), // (id, title, snippet)
    Note(domain::NoteId, String, String),       // (id, title, snippet)
    Resource(domain::ResourceId, String, String), // (id, name, snippet)
}

impl SearchPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            search_input_state: None,
            search_query: String::new(),
            search_results: Vec::new(),
        }
    }

    fn perform_search(&mut self, query: &str, cx: &mut Context<Self>) {
        self.search_query = query.to_string();
        self.search_results.clear();

        if query.is_empty() {
            return;
        }

        let app = self.app_model.read(cx);
        if let Some(book) = app.active_book() {
            let query_lower = query.to_lowercase();

            // Search chapters
            for chapter in &book.chapters {
                let title_match = chapter.title.to_lowercase().contains(&query_lower);
                let content = book.doc.get_text(&domain::BookDoc::chapter_text_key(chapter.id));
                let content_match = content.to_lowercase().contains(&query_lower);

                if title_match || content_match {
                    let snippet = if content_match {
                        // Find first occurrence and create snippet
                        let pos = content.to_lowercase().find(&query_lower).unwrap_or(0);
                        let start = pos.saturating_sub(20);
                        let end = (pos + query.len() + 40).min(content.len());
                        format!("...{}...", &content[start..end])
                    } else {
                        chapter.title.clone()
                    };
                    self.search_results.push(SearchResult::Chapter(
                        chapter.id,
                        chapter.title.clone(),
                        snippet,
                    ));
                }
            }

            // Search notes
            for note in &book.notes {
                let title_match = note.title.to_lowercase().contains(&query_lower);
                let content = book.doc.get_text(&domain::BookDoc::note_body_key(note.id));
                let content_match = content.to_lowercase().contains(&query_lower);

                if title_match || content_match {
                    let snippet = if content_match {
                        let pos = content.to_lowercase().find(&query_lower).unwrap_or(0);
                        let start = pos.saturating_sub(20);
                        let end = (pos + query.len() + 40).min(content.len());
                        format!("...{}...", &content[start..end])
                    } else {
                        note.title.clone()
                    };
                    self.search_results.push(SearchResult::Note(
                        note.id,
                        note.title.clone(),
                        snippet,
                    ));
                }
            }

            // Search resources
            for resource in &book.resources {
                let name_match = resource.name.to_lowercase().contains(&query_lower);
                let desc_match = resource.short_description.to_lowercase().contains(&query_lower);

                if name_match || desc_match {
                    let snippet = if desc_match {
                        resource.short_description.clone()
                    } else {
                        resource.name.clone()
                    };
                    self.search_results.push(SearchResult::Resource(
                        resource.id,
                        resource.name.clone(),
                        snippet,
                    ));
                }
            }
        }
    }
}

impl Render for SearchPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_model = self.app_model.clone();

        // Initialize search input if needed
        if self.search_input_state.is_none() {
            let search_state = cx.new(|cx| {
                let mut state = InputState::new(window, cx);
                state = state.placeholder("Search...");
                state
            });
            self.search_input_state = Some(search_state);
        }

        let search_state = self.search_input_state.as_ref().unwrap();

        // Subscribe to search input changes
        let app_model_search = self.app_model.clone();
        cx.subscribe(search_state, move |this: &mut SearchPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
            match ev {
                InputEvent::Change => {
                    let query = state.read(cx).text().to_string();
                    this.perform_search(&query, cx);
                }
                _ => {}
            }
        });

        v_flex()
            .size_full()
            .bg(rgb(0x252525))
            .p_4()
            .text_color(rgb(0xffffff))
            .gap_4()
            .child(
                // Search header
                h_flex()
                    .items_center()
                    .justify_between()
                    .pb_2()
                    .border_b(px(1.0))
                    .border_color(rgb(0x444444))
                    .child("Search")
            )
            .child(
                // Search input
                Input::new(search_state)
            )
            .child(
                // Search results
                v_flex()
                    .gap_1()
                    .flex_1()
                    .children(self.search_results.iter().map(|result| {
                        match result {
                            SearchResult::Chapter(id, title, snippet) => {
                                let chapter_id = *id;
                                let title_clone = title.clone();
                                let btn_id: SharedString = format!("search_chapter_{}", chapter_id.0).into();
                                h_flex()
                                    .gap_2()
                                    .p_2()
                                    .bg(rgb(0x2d2d2d))
                                    .child(
                                        Button::new(btn_id.clone())
                                            .label(title_clone.clone())
                                            .on_click({
                                                let app_model = app_model.clone();
                                                move |_, _, cx| {
                                                    app_model.update(cx, |app, _| {
                                                        if let Some(open_book) = app.active_book_mut() {
                                                            open_book.active_chapter_id = Some(chapter_id);
                                                        }
                                                    });
                                                }
                                            })
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .text_color(rgb(0x888888))
                                            .text_size(px(12.0))
                                            .child(snippet.clone())
                                    )
                            }
                            SearchResult::Note(id, title, snippet) => {
                                let note_id = *id;
                                let title_clone = title.clone();
                                let btn_id: SharedString = format!("search_note_{}", note_id.0).into();
                                h_flex()
                                    .gap_2()
                                    .p_2()
                                    .bg(rgb(0x2d2d2d))
                                    .child(
                                        Button::new(btn_id.clone())
                                            .label(title_clone.clone())
                                            .on_click({
                                                let app_model = app_model.clone();
                                                move |_, _, cx| {
                                                    app_model.update(cx, |app, _| {
                                                        if let Some(open_book) = app.active_book_mut() {
                                                            open_book.active_note_id = Some(note_id);
                                                            open_book.active_sidebar_tab = Some("notes".to_string());
                                                        }
                                                    });
                                                }
                                            })
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .text_color(rgb(0x888888))
                                            .text_size(px(12.0))
                                            .child(snippet.clone())
                                    )
                            }
                            SearchResult::Resource(id, name, snippet) => {
                                let resource_id = *id;
                                let name_clone = name.clone();
                                let btn_id: SharedString = format!("search_resource_{}", resource_id.0).into();
                                h_flex()
                                    .gap_2()
                                    .p_2()
                                    .bg(rgb(0x2d2d2d))
                                    .child(
                                        Button::new(btn_id.clone())
                                            .label(name_clone.clone())
                                            .on_click({
                                                let app_model = app_model.clone();
                                                move |_, _, cx| {
                                                    app_model.update(cx, |app, _| {
                                                        if let Some(open_book) = app.active_book_mut() {
                                                            open_book.active_resource_id = Some(resource_id);
                                                            open_book.active_sidebar_tab = Some("resources".to_string());
                                                        }
                                                    });
                                                }
                                            })
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .text_color(rgb(0x888888))
                                            .text_size(px(12.0))
                                            .child(snippet.clone())
                                    )
                            }
                        }
                    }))
            )
            .child(
                if self.search_results.is_empty() && !self.search_query.is_empty() {
                    v_flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(0x888888))
                        .child("No results found")
                } else {
                    v_flex()
                }
            )
    }
}

