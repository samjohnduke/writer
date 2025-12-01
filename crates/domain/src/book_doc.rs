use crate::{
    Book, BookId, Chapter, ChapterId, Folder, FolderId, Note, NoteId, Resource, ResourceId,
};
use yrs::{Doc, Map, MapPrelim, MapRef, Text, TextRef, Transact, Update, ReadTxn, WriteTxn, GetString};
use yrs::updates::decoder::Decode;
use similar::{TextDiff, ChangeTag, Algorithm};
use serde_json;
use std::path::{Path, PathBuf};
use std::fs;

/// Wrapper around Yrs Doc for managing book text content
pub struct BookDoc {
    pub doc: Doc,
}

impl BookDoc {
    /// Create a new empty BookDoc
    pub fn new() -> Self {
        Self {
            doc: Doc::new(),
        }
    }

    /// Create a key for chapter text content
    pub fn chapter_text_key(chapter_id: ChapterId) -> String {
        format!("chapter:{}:content", chapter_id.0)
    }

    /// Create a key for note body content
    pub fn note_body_key(note_id: NoteId) -> String {
        format!("note:{}:body", note_id.0)
    }

    // ===== Direct TextRef Access (for efficient editing) =====

    /// Get a TextRef for a chapter's content
    /// This allows direct access to the CRDT text for efficient updates
    /// Returns None if the text doesn't exist yet
    pub fn get_chapter_text_ref(&self, chapter_id: ChapterId) -> Option<TextRef> {
        let txn = self.doc.transact();
        let key = Self::chapter_text_key(chapter_id);
        txn.get_text(key.as_str())
    }

    /// Get or create a TextRef for a chapter's content
    /// This is the preferred method when you know you'll be editing
    pub fn get_or_create_chapter_text_ref(&mut self, chapter_id: ChapterId) -> TextRef {
        let key = Self::chapter_text_key(chapter_id);
        let mut txn = self.doc.transact_mut();
        txn.get_or_insert_text(key.as_str())
    }

    /// Get a TextRef for a note's body
    pub fn get_note_text_ref(&self, note_id: NoteId) -> Option<TextRef> {
        let txn = self.doc.transact();
        let key = Self::note_body_key(note_id);
        txn.get_text(key.as_str())
    }

    /// Get or create a TextRef for a note's body
    pub fn get_or_create_note_text_ref(&mut self, note_id: NoteId) -> TextRef {
        let key = Self::note_body_key(note_id);
        let mut txn = self.doc.transact_mut();
        txn.get_or_insert_text(key.as_str())
    }

    /// Get a TextRef by key (generic method)
    pub fn get_text_ref(&self, key: &str) -> Option<TextRef> {
        let txn = self.doc.transact();
        txn.get_text(key)
    }

    /// Get or create a TextRef by key (generic method)
    pub fn get_or_create_text_ref(&mut self, key: &str) -> TextRef {
        let mut txn = self.doc.transact_mut();
        txn.get_or_insert_text(key)
    }

    // ===== Text Content Access (convenience methods) =====

    /// Get text content from a YText by key
    pub fn get_text(&self, key: &str) -> String {
        let txn = self.doc.transact();
        if let Some(ytext) = txn.get_text(key) {
            // Get string representation of the text using GetString trait
            ytext.get_string(&txn)
        } else {
            String::new()
        }
    }

    /// Set text content for a YText by key (replaces existing content)
    /// This is a convenience method that does full replacement.
    /// For better performance, use `apply_text_diff` for incremental updates.
    pub fn set_text(&mut self, key: &str, new_text: &str) {
        let mut txn = self.doc.transact_mut();
        // Get or create the text
        let ytext = txn.get_or_insert_text(key);
        let len = ytext.len(&txn);
        if len > 0 {
            ytext.remove_range(&mut txn, 0, len);
        }
        if !new_text.is_empty() {
            ytext.push(&mut txn, new_text);
        }
    }

    /// Apply text changes using efficient diff algorithm (Myers)
    /// This is much better than the simple prefix/suffix approach
    /// 
    /// # Arguments
    /// * `text_ref` - The TextRef to update
    /// * `old_text` - The previous text value (what we think Yrs currently has)
    /// * `new_text` - The new text value (from InputState)
    pub fn apply_text_diff_efficient(
        &mut self,
        text_ref: &TextRef,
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

        // Collect all operations first, then apply in reverse order to preserve indices
        let mut changes: Vec<(ChangeTag, usize, usize, String)> = Vec::new();
        
        for op in diff.ops() {
            for change in diff.iter_changes(op) {
                match change.tag() {
                    ChangeTag::Delete => {
                        let idx = change.old_index().unwrap();
                        let text = change.value();
                        changes.push((ChangeTag::Delete, idx, text.chars().count(), String::new()));
                    }
                    ChangeTag::Insert => {
                        let idx = change.new_index().unwrap();
                        let text = change.value();
                        changes.push((ChangeTag::Insert, idx, 0, text.to_string()));
                    }
                    ChangeTag::Equal => {
                        // Skip equal sections
                    }
                }
            }
        }

        // Apply changes in reverse order to preserve indices
        changes.reverse();

        for (tag, idx, len, text) in changes {
            match tag {
                ChangeTag::Delete => {
                    let idx_u32 = idx as u32;
                    let len_u32 = len as u32;
                    if len_u32 > 0 && idx_u32 < text_ref.len(&txn) {
                        let actual_len = len_u32.min(text_ref.len(&txn) - idx_u32);
                        if actual_len > 0 {
                            text_ref.remove_range(&mut txn, idx_u32, actual_len);
                        }
                    }
                }
                ChangeTag::Insert => {
                    let idx_u32 = idx as u32;
                    let current_len = text_ref.len(&txn);
                    if idx_u32 <= current_len {
                        text_ref.insert(&mut txn, idx_u32, &text);
                    }
                }
                ChangeTag::Equal => {
                    // No change needed
                }
            }
        }

        Ok(())
    }

    /// Apply incremental text changes by computing the diff between old and new text
    /// This is a simpler version using prefix/suffix matching (kept for backward compatibility)
    /// For better performance, use `apply_text_diff_efficient` instead
    pub fn apply_text_diff(&mut self, key: &str, old_text: &str, new_text: &str) {
        let mut txn = self.doc.transact_mut();
        let ytext = txn.get_or_insert_text(key);
        
        // If texts are identical, no changes needed
        if old_text == new_text {
            return;
        }
        
        // Get current text from YText to ensure we're working with the actual state
        let _current_text = ytext.get_string(&txn);
        
        // Simple diff algorithm: find longest common prefix and suffix
        let old_chars: Vec<char> = old_text.chars().collect();
        let new_chars: Vec<char> = new_text.chars().collect();
        
        // Find common prefix
        let prefix_len = old_chars.iter()
            .zip(new_chars.iter())
            .take_while(|(a, b)| a == b)
            .count();
        
        // Find common suffix (after prefix)
        let old_remaining = old_chars.len().saturating_sub(prefix_len);
        let new_remaining = new_chars.len().saturating_sub(prefix_len);
        let suffix_len = if old_remaining > 0 && new_remaining > 0 {
            old_chars[prefix_len..]
                .iter()
                .rev()
                .zip(new_chars[prefix_len..].iter().rev())
                .take_while(|(a, b)| a == b)
                .count()
        } else {
            0
        };
        
        let delete_start = prefix_len;
        let delete_len = old_remaining.saturating_sub(suffix_len);
        let insert_start = prefix_len;
        let insert_len = new_remaining.saturating_sub(suffix_len);
        
        // Apply deletions first (from end to start to preserve indices)
        if delete_len > 0 {
            let delete_start_u32: u32 = delete_start.try_into().unwrap_or(0);
            let delete_len_u32: u32 = delete_len.try_into().unwrap_or(0);
            if delete_len_u32 > 0 && delete_start_u32 < ytext.len(&txn) {
                let actual_delete_len = delete_len_u32.min(ytext.len(&txn) - delete_start_u32);
                if actual_delete_len > 0 {
                    ytext.remove_range(&mut txn, delete_start_u32, actual_delete_len);
                }
            }
        }
        
        // Apply insertions
        if insert_len > 0 {
            let insert_text: String = new_chars[insert_start..insert_start + insert_len].iter().collect();
            let insert_pos_u32: u32 = insert_start.try_into().unwrap_or(0);
            let current_len = ytext.len(&txn);
            if insert_pos_u32 <= current_len {
                ytext.insert(&mut txn, insert_pos_u32, &insert_text);
            }
        }
    }

    /// Encode the current state as a binary snapshot
    pub fn encode_snapshot(&self) -> Vec<u8> {
        let txn = self.doc.transact();
        // Encode the full document state (empty state vector means encode everything)
        let empty_sv = yrs::StateVector::default();
        txn.encode_state_as_update_v1(&empty_sv)
    }

    /// Apply a snapshot to this document
    pub fn apply_snapshot(&mut self, data: &[u8]) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let update = Update::decode_v1(data)
            .map_err(|e| anyhow::anyhow!("Failed to decode snapshot: {:?}", e))?;
        txn.apply_update(update);
        Ok(())
    }

    // ===== File-based Persistence =====

    /// Save the YDoc to a file on disk
    /// The file will contain the encoded snapshot of the entire document
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), anyhow::Error> {
        let path = path.as_ref();
        
        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| anyhow::anyhow!("Failed to create directory for {:?}: {}", path, e))?;
        }
        
        // Encode the snapshot
        let snapshot = self.encode_snapshot();
        
        // Write to file atomically (write to temp file, then rename)
        let temp_path = path.with_extension(format!("{}.tmp", path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("ydoc")));
        
        fs::write(&temp_path, &snapshot)
            .map_err(|e| anyhow::anyhow!("Failed to write YDoc to {:?}: {}", temp_path, e))?;
        
        // Atomic rename
        fs::rename(&temp_path, path)
            .map_err(|e| anyhow::anyhow!("Failed to rename temp file to {:?}: {}", path, e))?;
        
        Ok(())
    }

    /// Load the YDoc from a file on disk
    /// Creates a new empty BookDoc if the file doesn't exist
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, anyhow::Error> {
        let path = path.as_ref();
        
        let mut doc = BookDoc::new();
        
        if path.exists() {
            let data = fs::read(path)
                .map_err(|e| anyhow::anyhow!("Failed to read YDoc from {:?}: {}", path, e))?;
            
            if !data.is_empty() {
                doc.apply_snapshot(&data)?;
            }
        }
        
        Ok(doc)
    }

    /// Get the default file path for a book's YDoc
    /// This creates a path like: `books_dir/{book_id}.ydoc`
    pub fn default_file_path(book_id: BookId) -> PathBuf {
        let mut path = Self::default_books_dir();
        path.push(format!("{}.ydoc", book_id.0));
        path
    }

    /// Get the default books directory
    pub fn default_books_dir() -> PathBuf {
        let mut path = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("writer");
        path.push("books");
        path
    }

    /// Save to the default file path for a book
    pub fn save_to_default_path(&self, book_id: BookId) -> Result<(), anyhow::Error> {
        let path = Self::default_file_path(book_id);
        self.save_to_file(path)
    }

    /// Load from the default file path for a book
    pub fn load_from_default_path(book_id: BookId) -> Result<Self, anyhow::Error> {
        let path = Self::default_file_path(book_id);
        Self::load_from_file(path)
    }

    /// Get a reference to the underlying Yrs document
    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// Get a mutable reference to the underlying Yrs document
    pub fn doc_mut(&mut self) -> &mut Doc {
        &mut self.doc
    }

    // ===== Structured Data Storage (YDoc-only) =====

    // ===== Book Metadata =====

    /// Set book metadata
    pub fn set_book(&mut self, book: &Book) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        let book_map = if let Some(existing) = root.get(&txn, "metadata") {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("metadata is not a map"))?
        } else {
            root.insert(&mut txn, "metadata", MapPrelim::default());
            MapRef::try_from(root.get(&txn, "metadata").unwrap()).map_err(|_| anyhow::anyhow!("Failed to get metadata map"))?
        };
        
        book_map.insert(&mut txn, "id", book.id.0.to_string());
        book_map.insert(&mut txn, "title", book.title.clone());
        book_map.insert(&mut txn, "created_at", book.created_at.to_rfc3339());
        book_map.insert(&mut txn, "updated_at", book.updated_at.to_rfc3339());
        
        Ok(())
    }

    /// Get book metadata
    pub fn get_book(&self) -> Result<Option<Book>, anyhow::Error> {
        let txn = self.doc.transact();
        if let Some(root) = txn.get_map("book") {
            if let Some(book_map_val) = root.get(&txn, "metadata") {
                if let Ok(book_map) = MapRef::try_from(book_map_val) {
                    let id_str: String = book_map.get_as(&txn, "id").map_err(|_| anyhow::anyhow!("Missing or invalid id"))?;
                    let title: String = book_map.get_as(&txn, "title").map_err(|_| anyhow::anyhow!("Missing or invalid title"))?;
                    let created_at_str: String = book_map.get_as(&txn, "created_at").map_err(|_| anyhow::anyhow!("Missing or invalid created_at"))?;
                    let updated_at_str: String = book_map.get_as(&txn, "updated_at").map_err(|_| anyhow::anyhow!("Missing or invalid updated_at"))?;
                    
                    return Ok(Some(Book {
                        id: BookId(uuid::Uuid::parse_str(&id_str)?),
                        title,
                        created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)?.with_timezone(&chrono::Utc),
                        updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)?.with_timezone(&chrono::Utc),
                    }));
                }
            }
        }
        Ok(None)
    }

    // ===== Chapters =====

    /// Insert or update a chapter
    pub fn set_chapter(&mut self, chapter: &Chapter) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        let chapters_map = if let Some(existing) = root.get(&txn, "chapters") {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("chapters is not a map"))?
        } else {
            root.insert(&mut txn, "chapters", MapPrelim::default());
            MapRef::try_from(root.get(&txn, "chapters").unwrap()).map_err(|_| anyhow::anyhow!("Failed to get chapters map"))?
        };
        
        let chapter_key = chapter.id.0.to_string();
        let chapter_map = if let Some(existing) = chapters_map.get(&txn, &chapter_key) {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("chapter is not a map"))?
        } else {
            chapters_map.insert(&mut txn, chapter_key.as_str(), MapPrelim::default());
            MapRef::try_from(chapters_map.get(&txn, chapter_key.as_str()).unwrap()).map_err(|_| anyhow::anyhow!("Failed to get chapter map"))?
        };
        
        chapter_map.insert(&mut txn, "id", chapter.id.0.to_string());
        chapter_map.insert(&mut txn, "book_id", chapter.book_id.0.to_string());
        if let Some(folder_id) = chapter.folder_id {
            chapter_map.insert(&mut txn, "folder_id", folder_id.0.to_string());
        } else {
            chapter_map.remove(&mut txn, "folder_id");
        }
        chapter_map.insert(&mut txn, "title", chapter.title.clone());
        chapter_map.insert(&mut txn, "order_index", chapter.order_index);
        chapter_map.insert(&mut txn, "ytext_key", chapter.ytext_key.clone());
        chapter_map.insert(&mut txn, "created_at", chapter.created_at.to_rfc3339());
        chapter_map.insert(&mut txn, "updated_at", chapter.updated_at.to_rfc3339());
        
        Ok(())
    }

    /// Get a chapter by ID
    pub fn get_chapter(&self, chapter_id: ChapterId) -> Result<Option<Chapter>, anyhow::Error> {
        let txn = self.doc.transact();
        if let Some(root) = txn.get_map("book") {
            if let Some(chapters_map_val) = root.get(&txn, "chapters") {
                if let Ok(chapters_map) = MapRef::try_from(chapters_map_val) {
                    let chapter_key = chapter_id.0.to_string();
                    if let Some(chapter_map_val) = chapters_map.get(&txn, chapter_key.as_str()) {
                        if let Ok(chapter_map) = MapRef::try_from(chapter_map_val) {
                            let id_str: String = chapter_map.get_as(&txn, "id").map_err(|_| anyhow::anyhow!("Missing or invalid id"))?;
                            let book_id_str: String = chapter_map.get_as(&txn, "book_id").map_err(|_| anyhow::anyhow!("Missing or invalid book_id"))?;
                            let folder_id_str: Option<String> = chapter_map.get_as(&txn, "folder_id").ok();
                            let title: String = chapter_map.get_as(&txn, "title").map_err(|_| anyhow::anyhow!("Missing or invalid title"))?;
                            let order_index: i32 = chapter_map.get_as(&txn, "order_index").map_err(|_| anyhow::anyhow!("Missing or invalid order_index"))?;
                            let ytext_key: String = chapter_map.get_as(&txn, "ytext_key").map_err(|_| anyhow::anyhow!("Missing or invalid ytext_key"))?;
                            let created_at_str: String = chapter_map.get_as(&txn, "created_at").map_err(|_| anyhow::anyhow!("Missing or invalid created_at"))?;
                            let updated_at_str: String = chapter_map.get_as(&txn, "updated_at").map_err(|_| anyhow::anyhow!("Missing or invalid updated_at"))?;
                            
                            return Ok(Some(Chapter {
                                id: ChapterId(uuid::Uuid::parse_str(&id_str)?),
                                book_id: BookId(uuid::Uuid::parse_str(&book_id_str)?),
                                folder_id: folder_id_str.map(|s| FolderId(uuid::Uuid::parse_str(&s).unwrap_or_default())),
                                title,
                                order_index,
                                ytext_key,
                                created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)?.with_timezone(&chrono::Utc),
                                updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)?.with_timezone(&chrono::Utc),
                            }));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// List all chapters
    pub fn list_chapters(&self) -> Result<Vec<Chapter>, anyhow::Error> {
        let txn = self.doc.transact();
        let mut chapters = Vec::new();
        
        if let Some(root) = txn.get_map("book") {
            if let Some(chapters_map_val) = root.get(&txn, "chapters") {
                if let Ok(chapters_map) = MapRef::try_from(chapters_map_val) {
                    for (key, _) in chapters_map.iter(&txn) {
                        if let Ok(chapter_id) = uuid::Uuid::parse_str(key) {
                            if let Ok(Some(chapter)) = self.get_chapter(ChapterId(chapter_id)) {
                                chapters.push(chapter);
                            }
                        }
                    }
                }
            }
        }
        
        // Sort by order_index
        chapters.sort_by_key(|c| c.order_index);
        Ok(chapters)
    }

    /// Delete a chapter
    pub fn delete_chapter(&mut self, chapter_id: ChapterId) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        if let Some(chapters_map_val) = root.get(&mut txn, "chapters") {
            if let Ok(chapters_map) = MapRef::try_from(chapters_map_val) {
                let chapter_key = chapter_id.0.to_string();
                chapters_map.remove(&mut txn, chapter_key.as_str());
            }
        }
        Ok(())
    }

    // ===== Folders =====

    /// Insert or update a folder
    pub fn set_folder(&mut self, folder: &Folder) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        let folders_map = if let Some(existing) = root.get(&txn, "folders") {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("folders is not a map"))?
        } else {
            root.insert(&mut txn, "folders", MapPrelim::default());
            MapRef::try_from(root.get(&txn, "folders").unwrap()).map_err(|_| anyhow::anyhow!("Failed to get folders map"))?
        };
        
        let folder_key = folder.id.0.to_string();
        let folder_map = if let Some(existing) = folders_map.get(&txn, &folder_key) {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("folder is not a map"))?
        } else {
            folders_map.insert(&mut txn, folder_key.as_str(), MapPrelim::default());
            MapRef::try_from(folders_map.get(&txn, folder_key.as_str()).unwrap()).map_err(|_| anyhow::anyhow!("Failed to get folder map"))?
        };
        
        folder_map.insert(&mut txn, "id", folder.id.0.to_string());
        folder_map.insert(&mut txn, "book_id", folder.book_id.0.to_string());
        if let Some(parent_id) = folder.parent_folder_id {
            folder_map.insert(&mut txn, "parent_folder_id", parent_id.0.to_string());
        } else {
            folder_map.remove(&mut txn, "parent_folder_id");
        }
        folder_map.insert(&mut txn, "title", folder.title.clone());
        folder_map.insert(&mut txn, "order_index", folder.order_index);
        
        Ok(())
    }

    /// List all folders
    pub fn list_folders(&self) -> Result<Vec<Folder>, anyhow::Error> {
        let txn = self.doc.transact();
        let mut folders = Vec::new();
        
        if let Some(root) = txn.get_map("book") {
            if let Some(folders_map_val) = root.get(&txn, "folders") {
                if let Ok(folders_map) = MapRef::try_from(folders_map_val) {
                    for (key, _) in folders_map.iter(&txn) {
                        if let Ok(_folder_id) = uuid::Uuid::parse_str(key) {
                            if let Some(folder_map_val) = folders_map.get(&txn, key) {
                                if let Ok(folder_map) = MapRef::try_from(folder_map_val) {
                                    let id_str: String = folder_map.get_as(&txn, "id").map_err(|_| anyhow::anyhow!("Missing or invalid id"))?;
                                    let book_id_str: String = folder_map.get_as(&txn, "book_id").map_err(|_| anyhow::anyhow!("Missing or invalid book_id"))?;
                                    let parent_id_str: Option<String> = folder_map.get_as(&txn, "parent_folder_id").ok();
                                    let title: String = folder_map.get_as(&txn, "title").map_err(|_| anyhow::anyhow!("Missing or invalid title"))?;
                                    let order_index: i32 = folder_map.get_as(&txn, "order_index").map_err(|_| anyhow::anyhow!("Missing or invalid order_index"))?;
                                    
                                    folders.push(Folder {
                                        id: FolderId(uuid::Uuid::parse_str(&id_str)?),
                                        book_id: BookId(uuid::Uuid::parse_str(&book_id_str)?),
                                        parent_folder_id: parent_id_str.map(|s| FolderId(uuid::Uuid::parse_str(&s).unwrap_or_default())),
                                        title,
                                        order_index,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        
        // Sort by order_index
        folders.sort_by_key(|f| f.order_index);
        Ok(folders)
    }

    /// Delete a folder
    pub fn delete_folder(&mut self, folder_id: FolderId) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        if let Some(folders_map_val) = root.get(&mut txn, "folders") {
            if let Ok(folders_map) = MapRef::try_from(folders_map_val) {
                let folder_key = folder_id.0.to_string();
                folders_map.remove(&mut txn, folder_key.as_str());
            }
        }
        Ok(())
    }

    // ===== Resources =====

    /// Insert or update a resource
    pub fn set_resource(&mut self, resource: &Resource) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        let resources_map = if let Some(existing) = root.get(&txn, "resources") {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("resources is not a map"))?
        } else {
            root.insert(&mut txn, "resources", MapPrelim::default());
            MapRef::try_from(root.get(&txn, "resources").unwrap()).map_err(|_| anyhow::anyhow!("Failed to get resources map"))?
        };
        
        let resource_key = resource.id.0.to_string();
        let resource_map = if let Some(existing) = resources_map.get(&txn, &resource_key) {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("resource is not a map"))?
        } else {
            resources_map.insert(&mut txn, resource_key.as_str(), MapPrelim::default());
            MapRef::try_from(resources_map.get(&txn, resource_key.as_str()).unwrap()).map_err(|_| anyhow::anyhow!("Failed to get resource map"))?
        };
        
        resource_map.insert(&mut txn, "id", resource.id.0.to_string());
        resource_map.insert(&mut txn, "book_id", resource.book_id.0.to_string());
        resource_map.insert(&mut txn, "kind", serde_json::to_string(&resource.kind)?);
        resource_map.insert(&mut txn, "name", resource.name.clone());
        resource_map.insert(&mut txn, "short_description", resource.short_description.clone());
        resource_map.insert(&mut txn, "fields", serde_json::to_string(&resource.fields)?);
        if let Some(ref body_key) = resource.body_ytext_key {
            resource_map.insert(&mut txn, "body_ytext_key", body_key.clone());
        } else {
            resource_map.remove(&mut txn, "body_ytext_key");
        }
        resource_map.insert(&mut txn, "created_at", resource.created_at.to_rfc3339());
        resource_map.insert(&mut txn, "updated_at", resource.updated_at.to_rfc3339());
        
        Ok(())
    }

    /// List all resources
    pub fn list_resources(&self) -> Result<Vec<Resource>, anyhow::Error> {
        let txn = self.doc.transact();
        let mut resources = Vec::new();
        
        if let Some(root) = txn.get_map("book") {
            if let Some(resources_map_val) = root.get(&txn, "resources") {
                if let Ok(resources_map) = MapRef::try_from(resources_map_val) {
                    for (key, _) in resources_map.iter(&txn) {
                        if let Ok(_resource_id) = uuid::Uuid::parse_str(key) {
                            if let Some(resource_map_val) = resources_map.get(&txn, key) {
                                if let Ok(resource_map) = MapRef::try_from(resource_map_val) {
                                    let id_str: String = resource_map.get_as(&txn, "id").map_err(|_| anyhow::anyhow!("Missing or invalid id"))?;
                                    let book_id_str: String = resource_map.get_as(&txn, "book_id").map_err(|_| anyhow::anyhow!("Missing or invalid book_id"))?;
                                    let kind_str: String = resource_map.get_as(&txn, "kind").map_err(|_| anyhow::anyhow!("Missing or invalid kind"))?;
                                    let name: String = resource_map.get_as(&txn, "name").map_err(|_| anyhow::anyhow!("Missing or invalid name"))?;
                                    let short_description: String = resource_map.get_as(&txn, "short_description").map_err(|_| anyhow::anyhow!("Missing or invalid short_description"))?;
                                    let fields_str: String = resource_map.get_as(&txn, "fields").map_err(|_| anyhow::anyhow!("Missing or invalid fields"))?;
                                    let body_ytext_key: Option<String> = resource_map.get_as(&txn, "body_ytext_key").ok();
                                    let created_at_str: String = resource_map.get_as(&txn, "created_at").map_err(|_| anyhow::anyhow!("Missing or invalid created_at"))?;
                                    let updated_at_str: String = resource_map.get_as(&txn, "updated_at").map_err(|_| anyhow::anyhow!("Missing or invalid updated_at"))?;
                                    
                                    resources.push(Resource {
                                        id: ResourceId(uuid::Uuid::parse_str(&id_str)?),
                                        book_id: BookId(uuid::Uuid::parse_str(&book_id_str)?),
                                        kind: serde_json::from_str(&kind_str)?,
                                        name,
                                        short_description,
                                        fields: serde_json::from_str(&fields_str)?,
                                        body_ytext_key,
                                        created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)?.with_timezone(&chrono::Utc),
                                        updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)?.with_timezone(&chrono::Utc),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        
        Ok(resources)
    }

    /// Delete a resource
    pub fn delete_resource(&mut self, resource_id: ResourceId) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        if let Some(resources_map_val) = root.get(&mut txn, "resources") {
            if let Ok(resources_map) = MapRef::try_from(resources_map_val) {
                let resource_key = resource_id.0.to_string();
                resources_map.remove(&mut txn, resource_key.as_str());
            }
        }
        Ok(())
    }

    // ===== Notes =====

    /// Insert or update a note
    pub fn set_note(&mut self, note: &Note) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        let notes_map = if let Some(existing) = root.get(&txn, "notes") {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("notes is not a map"))?
        } else {
            root.insert(&mut txn, "notes", MapPrelim::default());
            MapRef::try_from(root.get(&txn, "notes").unwrap()).map_err(|_| anyhow::anyhow!("Failed to get notes map"))?
        };
        
        let note_key = note.id.0.to_string();
        let note_map = if let Some(existing) = notes_map.get(&txn, &note_key) {
            MapRef::try_from(existing).map_err(|_| anyhow::anyhow!("note is not a map"))?
        } else {
            notes_map.insert(&mut txn, note_key.as_str(), MapPrelim::default());
            MapRef::try_from(notes_map.get(&txn, note_key.as_str()).unwrap()).map_err(|_| anyhow::anyhow!("Failed to get note map"))?
        };
        
        note_map.insert(&mut txn, "id", note.id.0.to_string());
        note_map.insert(&mut txn, "book_id", note.book_id.0.to_string());
        note_map.insert(&mut txn, "title", note.title.clone());
        note_map.insert(&mut txn, "body_ytext_key", note.body_ytext_key.clone());
        note_map.insert(&mut txn, "created_at", note.created_at.to_rfc3339());
        note_map.insert(&mut txn, "updated_at", note.updated_at.to_rfc3339());
        
        Ok(())
    }

    /// List all notes
    pub fn list_notes(&self) -> Result<Vec<Note>, anyhow::Error> {
        let txn = self.doc.transact();
        let mut notes = Vec::new();
        
        if let Some(root) = txn.get_map("book") {
            if let Some(notes_map_val) = root.get(&txn, "notes") {
                if let Ok(notes_map) = MapRef::try_from(notes_map_val) {
                    for (key, _) in notes_map.iter(&txn) {
                        if let Ok(_note_id) = uuid::Uuid::parse_str(key) {
                            if let Some(note_map_val) = notes_map.get(&txn, key) {
                                if let Ok(note_map) = MapRef::try_from(note_map_val) {
                                    let id_str: String = note_map.get_as(&txn, "id").map_err(|_| anyhow::anyhow!("Missing or invalid id"))?;
                                    let book_id_str: String = note_map.get_as(&txn, "book_id").map_err(|_| anyhow::anyhow!("Missing or invalid book_id"))?;
                                    let title: String = note_map.get_as(&txn, "title").map_err(|_| anyhow::anyhow!("Missing or invalid title"))?;
                                    let body_ytext_key: String = note_map.get_as(&txn, "body_ytext_key").map_err(|_| anyhow::anyhow!("Missing or invalid body_ytext_key"))?;
                                    let created_at_str: String = note_map.get_as(&txn, "created_at").map_err(|_| anyhow::anyhow!("Missing or invalid created_at"))?;
                                    let updated_at_str: String = note_map.get_as(&txn, "updated_at").map_err(|_| anyhow::anyhow!("Missing or invalid updated_at"))?;
                                    
                                    notes.push(Note {
                                        id: NoteId(uuid::Uuid::parse_str(&id_str)?),
                                        book_id: BookId(uuid::Uuid::parse_str(&book_id_str)?),
                                        title,
                                        body_ytext_key,
                                        created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)?.with_timezone(&chrono::Utc),
                                        updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)?.with_timezone(&chrono::Utc),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        
        Ok(notes)
    }

    /// Delete a note
    pub fn delete_note(&mut self, note_id: NoteId) -> Result<(), anyhow::Error> {
        let mut txn = self.doc.transact_mut();
        let root = txn.get_or_insert_map("book");
        if let Some(notes_map_val) = root.get(&mut txn, "notes") {
            if let Ok(notes_map) = MapRef::try_from(notes_map_val) {
                let note_key = note_id.0.to_string();
                notes_map.remove(&mut txn, note_key.as_str());
            }
        }
        Ok(())
    }
}

impl Default for BookDoc {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_book_doc_creation() {
        let doc = BookDoc::new();
        assert_eq!(doc.get_text("test"), "");
    }

    #[test]
    fn test_set_and_get_text() {
        let mut doc = BookDoc::new();
        doc.set_text("test", "Hello, world!");
        assert_eq!(doc.get_text("test"), "Hello, world!");
    }

    #[test]
    fn test_snapshot_encode_decode() {
        let mut doc1 = BookDoc::new();
        doc1.set_text("test", "Hello, world!");

        let snapshot = doc1.encode_snapshot();
        assert!(!snapshot.is_empty());

        let mut doc2 = BookDoc::new();
        doc2.apply_snapshot(&snapshot).unwrap();
        assert_eq!(doc2.get_text("test"), "Hello, world!");
    }

    #[test]
    fn test_chapter_and_note_keys() {
        let chapter_id = ChapterId::new();
        let note_id = NoteId::new();
        assert!(BookDoc::chapter_text_key(chapter_id).contains("chapter"));
        assert!(BookDoc::note_body_key(note_id).contains("note"));
    }

    #[test]
    fn test_incremental_edits() {
        let mut doc = BookDoc::new();
        let key = "test";
        
        // Set initial text
        doc.set_text(key, "Hello, world!");
        assert_eq!(doc.get_text(key), "Hello, world!");
        
        // Apply incremental edit: insert at beginning
        doc.apply_text_diff(key, "Hello, world!", "Hi, Hello, world!");
        assert_eq!(doc.get_text(key), "Hi, Hello, world!");
        
        // Apply incremental edit: delete from middle
        doc.apply_text_diff(key, "Hi, Hello, world!", "Hi, world!");
        assert_eq!(doc.get_text(key), "Hi, world!");
        
        // Apply incremental edit: replace middle section
        doc.apply_text_diff(key, "Hi, world!", "Hi, beautiful world!");
        assert_eq!(doc.get_text(key), "Hi, beautiful world!");
    }

    #[test]
    fn test_file_persistence() {
        use tempfile::TempDir;
        
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.ydoc");
        
        // Create a document with some content
        let mut doc1 = BookDoc::new();
        doc1.set_text("chapter1", "Hello, world!");
        doc1.set_text("chapter2", "This is chapter 2");
        
        // Save to file
        doc1.save_to_file(&file_path).unwrap();
        assert!(file_path.exists());
        
        // Load from file
        let doc2 = BookDoc::load_from_file(&file_path).unwrap();
        assert_eq!(doc2.get_text("chapter1"), "Hello, world!");
        assert_eq!(doc2.get_text("chapter2"), "This is chapter 2");
        
        // Modify and save again
        let mut doc3 = BookDoc::load_from_file(&file_path).unwrap();
        doc3.set_text("chapter1", "Hello, updated world!");
        doc3.save_to_file(&file_path).unwrap();
        
        // Verify changes persisted
        let doc4 = BookDoc::load_from_file(&file_path).unwrap();
        assert_eq!(doc4.get_text("chapter1"), "Hello, updated world!");
    }

    #[test]
    fn test_load_nonexistent_file() {
        use tempfile::TempDir;
        
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("nonexistent.ydoc");
        
        // Loading a non-existent file should create an empty doc
        let doc = BookDoc::load_from_file(&file_path).unwrap();
        assert_eq!(doc.get_text("test"), "");
    }
}
