use crate::app_model::AppModel;
use domain::ChapterId;
use gpui::{SharedString, *};
use gpui_component::{button::Button, h_flex, v_flex, input::{Input, InputState, InputEvent}};
use yrs::{Transact, GetString};

pub struct ChapterEditor {
    app_model: Entity<AppModel>,
    chapter_id: ChapterId,
    title_input_state: Option<Entity<InputState>>,
    content_input_state: Option<Entity<InputState>>,
    /// Track the last value we know Yrs had (source of truth)
    /// This is used for efficient diffing
    last_yrs_content: String,
    initialized: bool, // Track if input states have been initialized
    
    /// We need to keep the subscriptions alive with the ChapterEditor entity.
    /// So if the ChapterEditor entity is dropped, the subscriptions are also dropped.
    /// This is important to avoid memory leaks.
    _subscriptions: Vec<Subscription>,
}

impl ChapterEditor {
    pub fn new(app_model: Entity<AppModel>, chapter_id: ChapterId) -> Self {
        Self {
            app_model,
            chapter_id,
            title_input_state: None,
            content_input_state: None,
            last_yrs_content: String::new(),
            initialized: false,
            _subscriptions: Vec::new(),
        }
    }
    
    /// Initialize input states and subscriptions for this chapter.
    /// This is called once when the editor is first rendered.
    fn initialize(&mut self, chapter_title: String, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.initialized {
            return; // Already initialized
        }
        
        eprintln!("Initializing chapter editor for chapter: {:?}", self.chapter_id);
        
        // Create title input state
        let title_state = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Chapter title")
                .default_value(chapter_title.clone())
        });
        self.title_input_state = Some(title_state.clone());
        
        // Create content input state (multi-line)
        let content_state = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line()
                .rows(20)
                .placeholder("Start writing...")
                .default_value(text.clone())
        });
        self.content_input_state = Some(content_state.clone());
        
        // Update last_yrs_content (this is what we think Yrs currently has)
        self.last_yrs_content = text.clone();
        
        // Set up title change subscription
        let app_model_title = self.app_model.clone();
        let chapter_id_title = self.chapter_id;
        self._subscriptions.push(
            cx.subscribe_in(&title_state, window, {
                let title_state = title_state.clone();
                move |_view: &mut ChapterEditor, _state: &Entity<InputState>, event: &InputEvent, _window: &mut Window, cx: &mut Context<ChapterEditor>| {
                    match event {
                        InputEvent::Change => {
                            eprintln!("Title change event received!");
                            let state = title_state.read(cx);
                            let new_title = state.text().to_string();
                            app_model_title.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    if let Some(chapter) = open_book.chapters.iter_mut().find(|c| c.id == chapter_id_title) {
                                        chapter.title = new_title.clone();
                                        // Update in YDoc
                                        if let Err(e) = open_book.doc.set_chapter(chapter) {
                                            eprintln!("Failed to update chapter title: {}", e);
                                        } else {
                                            // Refresh to update cache
                                            if let Err(e) = open_book.refresh() {
                                                eprintln!("Failed to refresh: {}", e);
                                            }
                                            // Save snapshot
                                            if let Err(e) = open_book.save_snapshot() {
                                                eprintln!("Failed to save snapshot: {}", e);
                                            }
                                        }
                                    }
                                }
                            });
                        }
                        _ => {}
                    }
                }
            })
        );
        
        // Subscribe to content changes with incremental updates
        let app_model_content = self.app_model.clone();
        let chapter_id_content = self.chapter_id;
        self._subscriptions.push(
            cx.subscribe_in(&content_state, window, {
                let content_state = content_state.clone();
                move |view: &mut ChapterEditor, _state: &Entity<InputState>, event: &InputEvent, _window: &mut Window, cx: &mut Context<ChapterEditor>| {
                    match event {
                        InputEvent::Change => {
                            eprintln!("Content change event received!");
                            let state = content_state.read(cx);
                            let new_text = state.text().to_string();
                            eprintln!("New text length: {}", new_text.len());
                            
                            // Skip if unchanged
                            if new_text == view.last_yrs_content {
                                return;
                            }
                            
                            // Use efficient diff to update Yrs
                            app_model_content.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    // Get or create the TextRef for this chapter
                                    let text_ref = open_book.doc.get_or_create_chapter_text_ref(chapter_id_content);
                                    
                                    // Apply efficient diff using Myers algorithm
                                    if let Err(e) = open_book.doc.apply_text_diff_efficient(
                                        &text_ref,
                                        &view.last_yrs_content,
                                        &new_text,
                                    ) {
                                        eprintln!("Failed to apply efficient diff: {}", e);
                                        return;
                                    }
                                    
                                    // Update our cache of Yrs state
                                    let txn = open_book.doc.doc().transact();
                                    view.last_yrs_content = text_ref.get_string(&txn);
                                    
                                    // Save snapshot periodically (could be optimized with debouncing)
                                    if let Err(e) = open_book.save_snapshot() {
                                        eprintln!("Failed to save snapshot: {}", e);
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
                }
            })
        );
        
        self.initialized = true;
    }
}

impl Render for ChapterEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Extract chapter data
        let (chapter_title, text) = {
            let app = self.app_model.read(cx);
            let active_book = app.active_book();
            
            if let Some(book) = active_book {
                if let Some(chapter) = book.chapters.iter().find(|c| c.id == self.chapter_id) {
                    let text_key = domain::BookDoc::chapter_text_key(self.chapter_id);
                    let text = book.doc.get_text(&text_key);
                    (Some(chapter.title.clone()), text)
                } else {
                    (None, String::new())
                }
            } else {
                (None, String::new())
            }
        };
        
        // Initialize input states and subscriptions if not already done
        if let Some(chapter_title) = chapter_title.clone() {
            if !self.initialized {
                self.initialize(chapter_title.clone(), text.clone(), window, cx);
            }
            
            // Get input states (they should exist after initialization)
            if let (Some(title_state), Some(content_state)) = (self.title_input_state.as_ref(), self.content_input_state.as_ref()) {
                    let content_state_bold = content_state.clone();
                    let content_state_italic = content_state.clone();
                    let content_state_underline = content_state.clone();
                    let content_state_strikethrough = content_state.clone();
                    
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
                        .child("Initializing...")
                }
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(rgb(0x888888))
                .child("Chapter not found")
        }
    }
}