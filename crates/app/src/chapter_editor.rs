use crate::app_model::AppModel;
use domain::ChapterId;
use gpui::{SharedString, *};
use gpui_component::{button::Button, h_flex, v_flex, input::{Input, InputState, InputEvent}};

pub struct ChapterEditor {
    app_model: Entity<AppModel>,
    chapter_id: Option<ChapterId>,
    title_input_state: Option<Entity<InputState>>,
    content_input_state: Option<Entity<InputState>>,
    previous_content: String, // Track previous content for incremental updates
}

impl ChapterEditor {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            chapter_id: None,
            title_input_state: None,
            content_input_state: None,
            previous_content: String::new(),
        }
    }
}

impl Render for ChapterEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Extract data first to avoid borrow conflicts
        let (chapter_id, chapter_title, text, chapter_changed) = {
            let app = self.app_model.read(cx);
            let active_book = app.active_book();
            
            if let Some(book) = active_book {
                if let Some(chapter_id) = book.active_chapter_id {
                    if let Some(chapter) = book.chapters.iter().find(|c| c.id == chapter_id) {
                        let text_key = domain::BookDoc::chapter_text_key(chapter_id);
                        let text = book.doc.get_text(&text_key);
                        let chapter_changed = self.chapter_id != Some(chapter_id);
                        (Some(chapter_id), Some(chapter.title.clone()), text, chapter_changed)
                    } else {
                        (None, None, String::new(), false)
                    }
                } else {
                    (None, None, String::new(), false)
                }
            } else {
                (None, None, String::new(), false)
            }
        };
        
        if let Some(chapter_id) = chapter_id {
            if let Some(chapter_title) = chapter_title {
                // Update chapter_id tracking and initialize input states if needed
                if chapter_changed {
                    eprintln!("Chapter changed! Setting up input states for chapter: {:?}", chapter_id);
                    self.chapter_id = Some(chapter_id);
                    
                    // Create title input state
                    let title_state = cx.new(|cx| {
                        let mut state = InputState::new(window, cx);
                        state = state.placeholder("Chapter title");
                        state.set_value(chapter_title.clone(), window, cx);
                        state
                    });
                    self.title_input_state = Some(title_state);
                    
                    // Create content input state (multi-line)
                    let content_state = cx.new(|cx| {
                        let mut state = InputState::new(window, cx);
                        state = state.multi_line().rows(20).placeholder("Start writing...");
                        state.set_value(text.clone(), window, cx);
                        state
                    });
                    self.content_input_state = Some(content_state);
                    
                    // Update previous_content when chapter changes
                    self.previous_content = text.clone();
                }
                
                let title_state = self.title_input_state.as_ref().unwrap();
                let content_state = self.content_input_state.as_ref().unwrap();
                
                // Set up subscriptions every render (like notes_panel and search_panel do)
                // The subscription system should handle duplicates
                let app_model_title = self.app_model.clone();
                let chapter_id_title = chapter_id;
                let _ = cx.subscribe(title_state, move |_this: &mut ChapterEditor, state: Entity<InputState>, ev: &InputEvent, cx| {
                    match ev {
                        InputEvent::Change => {
                            eprintln!("Title change event received!");
                            let state = state.read(cx);
                            let new_title = state.text().to_string();
                            app_model_title.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    if let Some(chapter) = open_book.chapters.iter_mut().find(|c| c.id == chapter_id_title) {
                                        chapter.title = new_title.clone();
                                        // Update in storage
                                        if let Err(e) = open_book.storage.update_chapter(chapter) {
                                            eprintln!("Failed to update chapter title: {}", e);
                                        }
                                    }
                                }
                            });
                        }
                        _ => {}
                    }
                });
                
                // Subscribe to content changes with incremental updates
                let app_model_content = self.app_model.clone();
                let chapter_id_content = chapter_id;
                let _ = cx.subscribe(content_state, move |this: &mut ChapterEditor, state: Entity<InputState>, ev: &InputEvent, cx| {
                    match ev {
                        InputEvent::Change => {
                            eprintln!("Content change event received!");
                            let state = state.read(cx);
                            let new_text = state.text().to_string();
                            eprintln!("New text length: {}", new_text.len());
                            
                            // Use incremental updates if we have previous content
                            app_model_content.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    let text_key = domain::BookDoc::chapter_text_key(chapter_id_content);
                                    eprintln!("Updating chapter content, key: {}", text_key);
                                    
                                    if !this.previous_content.is_empty() && this.previous_content != new_text {
                                        // Apply incremental diff
                                        open_book.doc.apply_text_diff(&text_key, &this.previous_content, &new_text);
                                    } else {
                                        // First time or full replacement needed
                                        open_book.doc.set_text(&text_key, &new_text);
                                    }
                                    
                                    // Update previous content
                                    this.previous_content = new_text.clone();
                                    
                                    // Save snapshot periodically (could be optimized with debouncing)
                                    eprintln!("Saving snapshot...");
                                    if let Err(e) = open_book.save_snapshot() {
                                        eprintln!("Failed to save snapshot: {}", e);
                                    } else {
                                        eprintln!("Snapshot saved successfully");
                                    }
                                } else {
                                    eprintln!("No active book found!");
                                }
                            });
                        }
                        _ => {
                            eprintln!("Other input event received");
                        }
                    }
                });
                
                // Formatting button handlers
                let content_state_bold = content_state.clone();
                let content_state_italic = content_state.clone();
                let content_state_underline = content_state.clone();
                let content_state_strikethrough = content_state.clone();
                let content_state_note = content_state.clone();
                
                // Button to create note from selection
                let app_model_note = self.app_model.clone();
                let chapter_id_note = chapter_id;
                
                v_flex()
                    .size_full()
                    .bg(rgb(0x1e1e1e))
                    .p_4()
                    .text_color(rgb(0xffffff))
                    .gap_4()
                    .child(
                        // Formatting toolbar
                        h_flex()
                            .gap_2()
                            .pb_2()
                            .border_b(px(1.0))
                            .border_color(rgb(0x444444))
                            .child(
                                Button::new("bold")
                                    .label("B")
                                    .on_click(move |_, window, cx| {
                                        content_state_bold.update(cx, |state, cx| {
                                            state.insert(SharedString::from("****"), window, cx);
                                        });
                                    })
                            )
                            .child(
                                Button::new("italic")
                                    .label("I")
                                    .on_click(move |_, window, cx| {
                                        content_state_italic.update(cx, |state, cx| {
                                            state.insert(SharedString::from("**"), window, cx);
                                        });
                                    })
                            )
                            .child(
                                Button::new("underline")
                                    .label("U")
                                    .on_click(move |_, window, cx| {
                                        content_state_underline.update(cx, |state, cx| {
                                            state.insert(SharedString::from("<u></u>"), window, cx);
                                        });
                                    })
                            )
                            .child(
                                Button::new("strikethrough")
                                    .label("S")
                                    .on_click(move |_, window, cx| {
                                        content_state_strikethrough.update(cx, |state, cx| {
                                            state.insert(SharedString::from("~~~~"), window, cx);
                                        });
                                    })
                            )
                            .child(
                                Button::new("create_note")
                                    .label("📝 Note")
                                    .on_click({
                                        let app_model_note = app_model_note.clone();
                                        let chapter_id_note = chapter_id_note;
                                        move |_, _window, cx| {
                                            // Get current text from the input state
                                            let current_text = {
                                                let state = content_state_note.read(cx);
                                                state.text().to_string()
                                            };
                                            
                                            // For now, create a note with a preview of the text
                                            // In a full implementation, we'd get the selected range
                                            // and extract just that portion
                                            let _preview_text = if current_text.len() > 100 {
                                                format!("{}...", &current_text[..100])
                                            } else {
                                                current_text.clone()
                                            };
                                            
                                            // Create a new note with the text
                                            app_model_note.update(cx, |app, _| {
                                                if let Some(open_book) = app.active_book_mut() {
                                                    let note_id = domain::NoteId::new();
                                                    let now = chrono::Utc::now();
                                                    
                                                    // Use the full text for the note body
                                                    // TODO: Get actual selection range from InputState
                                                    let note_text = if current_text.is_empty() {
                                                        "Note created from chapter".to_string()
                                                    } else {
                                                        current_text.clone()
                                                    };
                                                    
                                                    let note = domain::Note {
                                                        id: note_id,
                                                        book_id: open_book.book.id,
                                                        title: format!("Note from Chapter"),
                                                        body_ytext_key: domain::BookDoc::note_body_key(note_id),
                                                        created_at: now,
                                                        updated_at: now,
                                                    };
                                                    
                                                    // Insert note into storage
                                                    if let Err(e) = open_book.storage.insert_note(&note) {
                                                        eprintln!("Failed to create note: {}", e);
                                                        return;
                                                    }
                                                    
                                                    // Set note body text
                                                    let text_key = domain::BookDoc::note_body_key(note_id);
                                                    open_book.doc.set_text(&text_key, &note_text);
                                                    
                                                    // Create text reference (using byte offsets for now)
                                                    // TODO: Get actual selection start/end positions
                                                    // For now, reference the entire chapter text
                                                    let text_ref_id = domain::TextReferenceId::new();
                                                    let text_ref = domain::TextReference {
                                                        id: text_ref_id,
                                                        book_id: open_book.book.id,
                                                        note_id,
                                                        chapter_id: chapter_id_note,
                                                        anchor_start: domain::TextPosition { offset: 0 },
                                                        anchor_end: domain::TextPosition { offset: current_text.len() as u32 },
                                                        label: Some(format!("Reference to chapter text")),
                                                    };
                                                    
                                                    if let Err(e) = open_book.storage.insert_text_reference(&text_ref) {
                                                        eprintln!("Failed to create text reference: {}", e);
                                                    }
                                                    
                                                    // Refresh cached notes
                                                    if let Err(e) = open_book.refresh() {
                                                        eprintln!("Failed to refresh notes: {}", e);
                                                    }
                                                    
                                                    // Select the newly created note
                                                    open_book.active_note_id = Some(note_id);
                                                    
                                                    // Save snapshot
                                                    if let Err(e) = open_book.save_snapshot() {
                                                        eprintln!("Failed to save snapshot: {}", e);
                                                    }
                                                }
                                            });
                                        }
                                    })
                            )
                    )
                    .child(
                        // Chapter title editor
                        v_flex()
                            .gap_2()
                            .pb_4()
                            .border_b(px(1.0))
                            .border_color(rgb(0x444444))
                            .child(Input::new(title_state))
                    )
                    .child(
                        // Text content editor
                        v_flex()
                            .flex_1()
                            .child(Input::new(content_state).h_full())
                    )
            } else {
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(0x888888))
                    .child("Chapter not found")
            }
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(rgb(0x888888))
                .child("No chapter selected")
        }
    }
}