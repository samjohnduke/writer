use crate::{ChapterId, NoteId};
use yrs::{Doc, Text, Transact, Update, ReadTxn, WriteTxn, GetString};
use yrs::updates::decoder::Decode;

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

    /// Apply incremental text changes by computing the diff between old and new text
    /// This is more efficient than full replacement and preserves CRDT history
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

    /// Get a reference to the underlying Yrs document
    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// Get a mutable reference to the underlying Yrs document
    pub fn doc_mut(&mut self) -> &mut Doc {
        &mut self.doc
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
}
