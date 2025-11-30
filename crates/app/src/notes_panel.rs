use crate::app_model::AppModel;
use domain::Note;
use gpui::{SharedString, *};
use gpui_component::{button::Button, h_flex, v_flex, input::{Input, InputState, InputEvent}};

pub struct NotesPanel {
    app_model: Entity<AppModel>,
    note_body_input_state: Option<Entity<InputState>>,
    note_title_input_state: Option<Entity<InputState>>,
    previous_note_body: String, // Track previous content for incremental updates
    current_note_id: Option<domain::NoteId>, // Track which note we're editing
}

impl NotesPanel {
    pub fn new(app_model: Entity<AppModel>) -> Self {
        Self {
            app_model,
            note_body_input_state: None,
            note_title_input_state: None,
            previous_note_body: String::new(),
            current_note_id: None,
        }
    }
}

impl Render for NotesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Extract data first to avoid borrow conflicts
        let (notes, selected_note, note_text, selected_note_id) = {
            let app = self.app_model.read(cx);
            let active_book = app.active_book();
            
            if let Some(book) = active_book {
                let selected_id = book.active_note_id;
                let selected = selected_id.and_then(|id| {
                    book.notes.iter().find(|n| n.id == id)
                });
                let text = if let Some(note) = selected {
                    let text_key = domain::BookDoc::note_body_key(note.id);
                    book.doc.get_text(&text_key)
                } else {
                    String::new()
                };
                (book.notes.clone(), selected.cloned(), text, selected_id)
            } else {
                (Vec::new(), None, String::new(), None)
            }
        };

        v_flex()
            .size_full()
            .bg(rgb(0x252525))
            .p_4()
            .text_color(rgb(0xffffff))
            .gap_4()
            .child(
                // Notes header with create button
                h_flex()
                    .items_center()
                    .justify_between()
                    .pb_2()
                    .border_b(px(1.0))
                    .border_color(rgb(0x444444))
                    .child("Notes")
                    .child(
                        Button::new("new_note")
                            .label("+ New")
                            .on_click({
                                let app_model = self.app_model.clone();
                                move |_, _, cx| {
                                    app_model.update(cx, |app, _| {
                                        if let Some(open_book) = app.active_book_mut() {
                                            let note_id = domain::NoteId::new();
                                            let now = chrono::Utc::now();
                                            let note = Note {
                                                id: note_id,
                                                book_id: open_book.book.id,
                                                title: "New Note".to_string(),
                                                body_ytext_key: domain::BookDoc::note_body_key(note_id),
                                                created_at: now,
                                                updated_at: now,
                                            };
                                            
                                            // Insert note into storage
                                            if let Err(e) = open_book.storage.insert_note(&note) {
                                                eprintln!("Failed to create note: {}", e);
                                                return;
                                            }
                                            
                                            // Refresh cached notes
                                            if let Err(e) = open_book.refresh() {
                                                eprintln!("Failed to refresh notes: {}", e);
                                            }
                                        }
                                    });
                                }
                            })
                    )
            )
            .child(
                // Notes list
                v_flex()
                    .gap_1()
                    .flex_1()
                    .children(notes.iter().enumerate().map(|(idx, note)| {
                        let note_id = note.id;
                        let note_title = note.title.clone();
                        let is_selected = selected_note_id == Some(note_id);
                        let note_btn_id: SharedString = format!("note_{}", idx).into();
                        let delete_btn_id: SharedString = format!("delete_note_{}", idx).into();
                        
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .p_2()
                            .bg(if is_selected { rgb(0x3a3a3a) } else { rgb(0x2d2d2d) })
                            .child(
                                Button::new(note_btn_id.clone())
                                    .label(note_title.clone())
                                    .on_click({
                                        let app_model = self.app_model.clone();
                                        let note_id_click = note_id;
                                        move |_, _, cx| {
                                            app_model.update(cx, |app, _| {
                                                if let Some(open_book) = app.active_book_mut() {
                                                    open_book.active_note_id = Some(note_id_click);
                                                }
                                            });
                                        }
                                    })
                            )
                            .child(
                                Button::new(delete_btn_id.clone())
                                    .label("×")
                                    .on_click({
                                        let app_model = self.app_model.clone();
                                        move |_, _, cx| {
                                            app_model.update(cx, |app, _| {
                                                if let Some(open_book) = app.active_book_mut() {
                                                    if let Err(e) = open_book.storage.delete_note(note_id) {
                                                        eprintln!("Failed to delete note: {}", e);
                                                        return;
                                                    }
                                                    
                                                    // Refresh cached notes
                                                    if let Err(e) = open_book.refresh() {
                                                        eprintln!("Failed to refresh notes: {}", e);
                                                    }
                                                }
                                            });
                                        }
                                    })
                            )
                    }))
            )
            .child(
                // Note editor (when a note is selected)
                if let Some(note) = selected_note {
                    let note_id = note.id;
                    
                    // Initialize note body input state if needed
                    let note_changed = selected_note_id != Some(note_id);
                    if note_changed || self.note_body_input_state.is_none() {
                        let body_state = cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state = state.multi_line().rows(10).placeholder("Note body...");
                            state.set_value(note_text.clone(), window, cx);
                            state
                        });
                        self.note_body_input_state = Some(body_state);
                    }
                    
                    // Initialize note title input state if needed  
                    if note_changed || self.note_title_input_state.is_none() {
                        let title_state = cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state = state.placeholder("Note title");
                            state.set_value(note.title.clone(), window, cx);
                            state
                        });
                        self.note_title_input_state = Some(title_state);
                    }
                    
                    let body_state = self.note_body_input_state.as_ref().unwrap();
                    let title_state = self.note_title_input_state.as_ref().unwrap();
                    
                    // Subscribe to note body changes with incremental updates
                    let app_model_body = self.app_model.clone();
                    let note_id_body = note_id;
                    
                    // Update tracking when note changes
                    if self.current_note_id != Some(note_id) {
                        self.current_note_id = Some(note_id);
                        self.previous_note_body = note_text.clone();
                    }
                    
                    let _previous_body = self.previous_note_body.clone();
                    let _ = cx.subscribe(body_state, move |this: &mut NotesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                        match ev {
                            InputEvent::Change => {
                                let state = state.read(cx);
                                let new_text = state.text().to_string();
                                
                                app_model_body.update(cx, |app, _| {
                                    if let Some(open_book) = app.active_book_mut() {
                                        let text_key = domain::BookDoc::note_body_key(note_id_body);
                                        
                                        // Use incremental updates if we have previous content
                                        if !this.previous_note_body.is_empty() && this.previous_note_body != new_text {
                                            open_book.doc.apply_text_diff(&text_key, &this.previous_note_body, &new_text);
                                        } else {
                                            open_book.doc.set_text(&text_key, &new_text);
                                        }
                                        
                                        // Update previous content
                                        this.previous_note_body = new_text.clone();
                                        
                                        // Save snapshot
                                        if let Err(e) = open_book.save_snapshot() {
                                            eprintln!("Failed to save snapshot: {}", e);
                                        }
                                    }
                                });
                            }
                            _ => {}
                        }
                    });
                    
                    // Subscribe to title changes
                    let app_model_title = self.app_model.clone();
                    let note_id_title = note_id;
                    let _ = cx.subscribe(title_state, move |_this: &mut NotesPanel, state: Entity<InputState>, ev: &InputEvent, cx| {
                        match ev {
                            InputEvent::Change => {
                                let state = state.read(cx);
                                let new_title = state.text().to_string();
                                app_model_title.update(cx, |app, _| {
                                    if let Some(open_book) = app.active_book_mut() {
                                        if let Some(note) = open_book.notes.iter_mut().find(|n| n.id == note_id_title) {
                                            note.title = new_title.clone();
                                            // Update in storage
                                            if let Err(e) = open_book.storage.update_note(note) {
                                                eprintln!("Failed to update note title: {}", e);
                                            }
                                        }
                                    }
                                });
                            }
                            _ => {}
                        }
                    });
                    
                    // Get text references for this note
                    let text_refs = {
                        let app = self.app_model.read(cx);
                        if let Some(book) = app.active_book() {
                            book.text_references.iter()
                                .filter(|tr| tr.note_id == note_id)
                                .cloned()
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        }
                    };
                    
                    v_flex()
                        .gap_2()
                        .pt_4()
                        .border_t(px(1.0))
                        .border_color(rgb(0x444444))
                        .child(
                            // Note title editor
                            Input::new(title_state)
                        )
                        .child(
                            // Text references section
                            if !text_refs.is_empty() {
                                v_flex()
                                    .gap_1()
                                    .pb_2()
                                    .child("References:")
                                    .children(text_refs.iter().enumerate().map(|(idx, text_ref)| {
                                        let chapter_id_ref = text_ref.chapter_id;
                                        let label = text_ref.label.clone().unwrap_or_else(|| {
                                            format!("Chapter reference (offset {}-{})", 
                                                text_ref.anchor_start.offset, 
                                                text_ref.anchor_end.offset)
                                        });
                                        let ref_id_str: SharedString = format!("ref_{}", idx).into();
                                        
                                        Button::new(ref_id_str.clone())
                                            .label(label.clone())
                                            .on_click({
                                                let app_model_ref = self.app_model.clone();
                                                move |_, _, cx| {
                                                    app_model_ref.update(cx, |app, _| {
                                                        if let Some(open_book) = app.active_book_mut() {
                                                            // Navigate to the referenced chapter
                                                            open_book.active_chapter_id = Some(chapter_id_ref);
                                                            // TODO: Scroll to and highlight the referenced text range
                                                        }
                                                    });
                                                }
                                            })
                                    }))
                            } else {
                                v_flex()
                            }
                        )
                        .child(
                            // Note body editor
                            Input::new(body_state).h_full()
                        )
                } else {
                    v_flex()
                        .pt_4()
                        .text_color(rgb(0x888888))
                        .items_center()
                        .justify_center()
                        .child("Select a note to edit")
                }
            )
    }
}