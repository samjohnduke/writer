# Text Editing Architecture: InputState + Yrs TextRef

## Current Issues

1. **Simple diff algorithm** - prefix/suffix matching is inefficient
2. **No bidirectional sync** - Yrs changes don't update InputState
3. **Manual state tracking** - `previous_content` is error-prone
4. **Inefficient reads** - reading from YDoc on every render

## Proposed Architecture

### Core Principle: Yrs as Source of Truth

```
┌─────────────────┐
│   Yrs TextRef   │ ← Source of Truth (CRDT)
└────────┬────────┘
         │
         ├─→ Local edits (InputState → Yrs via diff)
         │
         └─→ Remote updates (Yrs → InputState via observer)
         
┌─────────────────┐
│  InputState     │ ← UI Projection
└─────────────────┘
```

### Key Components

1. **BookDoc methods** - Direct access to `TextRef`
2. **Efficient diffing** - Use `similar` crate for proper diff algorithm
3. **Yrs observers** - Subscribe to text changes
4. **Bidirectional sync** - Both directions work seamlessly

## Implementation Plan

### Step 1: Add TextRef Access to BookDoc

Add methods to get `TextRef` directly instead of just strings:

```rust
impl BookDoc {
    /// Get a TextRef for a chapter's content
    /// This allows direct access to the CRDT text for efficient updates
    pub fn get_chapter_text_ref(&self, chapter_id: ChapterId) -> Option<yrs::TextRef> {
        let txn = self.doc.transact();
        let key = Self::chapter_text_key(chapter_id);
        txn.get_text(&key)
    }
    
    /// Get or create a TextRef for a chapter's content
    pub fn get_or_create_chapter_text_ref(&self, chapter_id: ChapterId) -> yrs::TextRef {
        let key = Self::chapter_text_key(chapter_id);
        let txn = self.doc.transact();
        txn.get_or_insert_text(&key)
    }
}
```

### Step 2: Add Efficient Diff Helper

Add a method that uses proper diff algorithm:

```rust
use similar::{TextDiff, ChangeTag, Algorithm};

impl BookDoc {
    /// Apply text changes using efficient diff algorithm
    /// This is much better than the simple prefix/suffix approach
    pub fn apply_text_diff_efficient(
        &mut self,
        text_ref: &yrs::TextRef,
        old_text: &str,
        new_text: &str,
    ) -> Result<(), anyhow::Error> {
        if old_text == new_text {
            return Ok(());
        }
        
        let mut txn = self.doc.transact_mut();
        
        // Use Myers diff algorithm for efficient character-level diffing
        let diff = TextDiff::configure()
            .algorithm(Algorithm::Myers)
            .diff_chars(old_text, new_text);
        
        // Apply changes in reverse order to preserve indices
        let mut ops: Vec<_> = diff.ops().collect();
        ops.reverse();
        
        for op in ops {
            for change in diff.iter_changes(op) {
                match change.tag() {
                    ChangeTag::Delete => {
                        let idx = change.old_index().unwrap() as u32;
                        let len = change.value().chars().count() as u32;
                        if len > 0 {
                            text_ref.remove_range(&mut txn, idx, len);
                        }
                    }
                    ChangeTag::Insert => {
                        let idx = change.new_index().unwrap() as u32;
                        let text = change.value();
                        text_ref.insert(&mut txn, idx, text);
                    }
                    ChangeTag::Equal => {
                        // No change needed
                    }
                }
            }
        }
        
        Ok(())
    }
}
```

### Step 3: Update ChapterEditor Architecture

Restructure `ChapterEditor` to:
- Hold reference to `TextRef`
- Track last known Yrs value
- Subscribe to Yrs changes
- Use efficient diffing

```rust
pub struct ChapterEditor {
    app_model: Entity<AppModel>,
    chapter_id: ChapterId,
    title_input_state: Option<Entity<InputState>>,
    content_input_state: Option<Entity<InputState>>,
    
    // Track the last value we know Yrs had
    // This is our source of truth, not InputState
    last_yrs_content: String,
    
    // Keep subscription to Yrs text changes
    _yrs_subscription: Option<yrs::Subscription>,
    
    initialized: bool,
    _subscriptions: Vec<Subscription>,
}

impl ChapterEditor {
    fn initialize(&mut self, chapter_title: String, window: &mut Window, cx: &mut Context<Self>) {
        // Get initial text from Yrs (source of truth)
        let (initial_text, text_ref) = {
            let app = self.app_model.read(cx);
            if let Some(book) = app.active_book() {
                let text_ref = book.doc.get_or_create_chapter_text_ref(self.chapter_id);
                let txn = book.doc.doc().transact();
                let text = text_ref.get_string(&txn);
                (text, text_ref)
            } else {
                (String::new(), None)
            }
        };
        
        self.last_yrs_content = initial_text.clone();
        
        // Create InputState with initial value from Yrs
        let content_state = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line()
                .rows(20)
                .placeholder("Start writing...")
                .default_value(initial_text)
        });
        self.content_input_state = Some(content_state.clone());
        
        // Subscribe to InputState changes (local edits → Yrs)
        self.subscribe_input_to_yrs(content_state, text_ref, window, cx);
        
        // Subscribe to Yrs changes (remote updates → InputState)
        if let Some(text_ref) = text_ref {
            self.subscribe_yrs_to_input(text_ref, content_state, window, cx);
        }
    }
    
    /// Subscribe to InputState changes and apply to Yrs
    fn subscribe_input_to_yrs(
        &mut self,
        content_state: Entity<InputState>,
        text_ref: Option<yrs::TextRef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app_model = self.app_model.clone();
        let chapter_id = self.chapter_id;
        
        self._subscriptions.push(
            cx.subscribe_in(&content_state, window, {
                let content_state = content_state.clone();
                move |view: &mut ChapterEditor, _state: &Entity<InputState>, event: &InputEvent, _window: &mut Window, cx: &mut Context<ChapterEditor>| {
                    match event {
                        InputEvent::Change => {
                            let state = content_state.read(cx);
                            let new_text = state.text().to_string();
                            
                            // Skip if unchanged
                            if new_text == view.last_yrs_content {
                                return;
                            }
                            
                            app_model.update(cx, |app, _| {
                                if let Some(open_book) = app.active_book_mut() {
                                    let text_ref = open_book.doc.get_or_create_chapter_text_ref(chapter_id);
                                    
                                    // Apply efficient diff
                                    if let Err(e) = open_book.doc.apply_text_diff_efficient(
                                        &text_ref,
                                        &view.last_yrs_content,
                                        &new_text,
                                    ) {
                                        eprintln!("Failed to apply diff: {}", e);
                                        return;
                                    }
                                    
                                    // Update our cache of Yrs state
                                    let txn = open_book.doc.doc().transact();
                                    view.last_yrs_content = text_ref.get_string(&txn);
                                    
                                    // Save snapshot (could debounce this)
                                    if let Err(e) = open_book.save_snapshot() {
                                        eprintln!("Failed to save snapshot: {}", e);
                                    }
                                }
                            });
                        }
                        _ => {}
                    }
                }
            })
        );
    }
    
    /// Subscribe to Yrs changes and apply to InputState
    fn subscribe_yrs_to_input(
        &mut self,
        text_ref: yrs::TextRef,
        content_state: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use yrs::types::text::TextEvent;
        
        // Subscribe to Yrs text changes
        let content_state_clone = content_state.clone();
        let app_model = self.app_model.clone();
        
        let sub = text_ref.observe(move |txn, event: &TextEvent| {
            // This runs on Yrs thread, need to schedule UI update
            // For now, we'll use a simple approach: read full text and update
            
            // Get the full text from Yrs
            let full_text = event.target().get_string(txn);
            
            // Schedule UI update (pseudo-code - need to check gpui API)
            // In practice, you'd use cx.spawn or similar to get back to UI thread
            app_model.update(cx, |app, _| {
                // Update InputState with new text from Yrs
                content_state_clone.update(cx, |input, window, cx| {
                    input.replace(&full_text, window, cx);
                });
            });
        });
        
        self._yrs_subscription = Some(sub);
    }
}
```

## Benefits

1. **Efficient diffing** - Myers algorithm handles complex edits well
2. **Bidirectional sync** - Both local and remote changes work
3. **Single source of truth** - Yrs is authoritative
4. **Better performance** - Minimal CRDT operations
5. **Future-ready** - Easy to add real-time collaboration

## Migration Path

1. Add `similar` dependency to `domain` crate
2. Add `get_chapter_text_ref` methods to `BookDoc`
3. Add `apply_text_diff_efficient` method
4. Update `ChapterEditor` to use new architecture
5. Test with local edits first
6. Add Yrs observer for remote updates

## Dependencies Needed

Add to `crates/domain/Cargo.toml`:
```toml
similar = "2.5"  # For efficient text diffing
```

## Next Steps

1. Implement TextRef access methods
2. Implement efficient diff helper
3. Refactor ChapterEditor
4. Add Yrs observer subscription
5. Test bidirectional sync

