mod book_doc;

pub use book_doc::BookDoc;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Timestamp type using UTC
pub type Timestamp = chrono::DateTime<chrono::Utc>;

/// Strongly-typed ID for a Book
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BookId(pub Uuid);

impl BookId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for BookId {
    fn default() -> Self {
        Self::new()
    }
}

/// Strongly-typed ID for a Folder
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FolderId(pub Uuid);

impl FolderId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for FolderId {
    fn default() -> Self {
        Self::new()
    }
}

/// Strongly-typed ID for a Chapter
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChapterId(pub Uuid);

impl ChapterId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ChapterId {
    fn default() -> Self {
        Self::new()
    }
}

/// Strongly-typed ID for a Note
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteId(pub Uuid);

impl NoteId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for NoteId {
    fn default() -> Self {
        Self::new()
    }
}

/// Strongly-typed ID for a Resource
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResourceId(pub Uuid);

impl ResourceId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ResourceId {
    fn default() -> Self {
        Self::new()
    }
}

/// Strongly-typed ID for a TextReference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextReferenceId(pub Uuid);

impl TextReferenceId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for TextReferenceId {
    fn default() -> Self {
        Self::new()
    }
}

/// Resource categories
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResourceKind {
    Character,
    Place,
    Object,
    // Future: MagicSystem, PlotThread, etc.
}

/// A resource (Character, Place, Object, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resource {
    pub id: ResourceId,
    pub book_id: BookId,
    pub kind: ResourceKind,
    pub name: String,
    pub short_description: String,
    /// Flexible key-value attributes, e.g. "Age" -> "26".
    pub fields: BTreeMap<String, String>,
    /// Optional long-form body stored in a YText with this key.
    pub body_ytext_key: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A folder containing chapters or other folders
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub book_id: BookId,
    pub parent_folder_id: Option<FolderId>,
    pub title: String,
    pub order_index: i32,
}

/// A chapter containing text content
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: ChapterId,
    pub book_id: BookId,
    pub folder_id: Option<FolderId>,
    pub title: String,
    pub order_index: i32,
    /// Key into the YDoc's text collection (e.g. "chapter:<uuid>:content").
    pub ytext_key: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A book containing folders, chapters, notes, and resources
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: BookId,
    pub title: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Simple position as UTF-16 offset or byte offset (decide and document).
/// Initially using byte offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextPosition {
    pub offset: u32,
}

/// A reference to a text selection in a chapter
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextReference {
    pub id: TextReferenceId,
    pub book_id: BookId,
    pub note_id: NoteId,
    pub chapter_id: ChapterId,
    pub anchor_start: TextPosition,
    pub anchor_end: TextPosition,
    /// Optional label or description.
    pub label: Option<String>,
}

/// A note that can reference text selections in chapters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub book_id: BookId,
    pub title: String,
    /// Key for the YText holding the note body.
    pub body_ytext_key: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_creation() {
        let book_id = BookId::new();
        let folder_id = FolderId::new();
        let chapter_id = ChapterId::new();
        let note_id = NoteId::new();
        let resource_id = ResourceId::new();
        let text_ref_id = TextReferenceId::new();

        // IDs should be unique
        assert_ne!(book_id, BookId::new());
        assert_ne!(folder_id, FolderId::new());
        assert_ne!(chapter_id, ChapterId::new());
        assert_ne!(note_id, NoteId::new());
        assert_ne!(resource_id, ResourceId::new());
        assert_ne!(text_ref_id, TextReferenceId::new());
    }

    #[test]
    fn test_id_serialization() {
        let book_id = BookId::new();
        let serialized = serde_json::to_string(&book_id).unwrap();
        let deserialized: BookId = serde_json::from_str(&serialized).unwrap();
        assert_eq!(book_id, deserialized);
    }

    #[test]
    fn test_book_creation() {
        let book_id = BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title: "Test Book".to_string(),
            created_at: now,
            updated_at: now,
        };
        assert_eq!(book.id, book_id);
        assert_eq!(book.title, "Test Book");
    }

    #[test]
    fn test_folder_creation() {
        let book_id = BookId::new();
        let folder_id = FolderId::new();
        let folder = Folder {
            id: folder_id,
            book_id,
            parent_folder_id: None,
            title: "Chapter 1".to_string(),
            order_index: 0,
        };
        assert_eq!(folder.id, folder_id);
        assert_eq!(folder.book_id, book_id);
        assert_eq!(folder.title, "Chapter 1");
    }

    #[test]
    fn test_chapter_creation() {
        let book_id = BookId::new();
        let chapter_id = ChapterId::new();
        let now = chrono::Utc::now();
        let chapter = Chapter {
            id: chapter_id,
            book_id,
            folder_id: None,
            title: "Introduction".to_string(),
            order_index: 0,
            ytext_key: format!("chapter:{}:content", chapter_id.0),
            created_at: now,
            updated_at: now,
        };
        assert_eq!(chapter.id, chapter_id);
        assert_eq!(chapter.title, "Introduction");
        assert!(chapter.ytext_key.contains("chapter"));
    }

    #[test]
    fn test_note_creation() {
        let book_id = BookId::new();
        let note_id = NoteId::new();
        let now = chrono::Utc::now();
        let note = Note {
            id: note_id,
            book_id,
            title: "Important Note".to_string(),
            body_ytext_key: format!("note:{}:body", note_id.0),
            created_at: now,
            updated_at: now,
        };
        assert_eq!(note.id, note_id);
        assert_eq!(note.title, "Important Note");
        assert!(note.body_ytext_key.contains("note"));
    }

    #[test]
    fn test_resource_creation() {
        let book_id = BookId::new();
        let resource_id = ResourceId::new();
        let now = chrono::Utc::now();
        let mut fields = BTreeMap::new();
        fields.insert("Age".to_string(), "26".to_string());
        let resource = Resource {
            id: resource_id,
            book_id,
            kind: ResourceKind::Character,
            name: "John Doe".to_string(),
            short_description: "Main character".to_string(),
            fields,
            body_ytext_key: Some(format!("resource:{}:body", resource_id.0)),
            created_at: now,
            updated_at: now,
        };
        assert_eq!(resource.id, resource_id);
        assert_eq!(resource.kind, ResourceKind::Character);
        assert_eq!(resource.name, "John Doe");
        assert_eq!(resource.fields.get("Age"), Some(&"26".to_string()));
    }

    #[test]
    fn test_text_reference_creation() {
        let book_id = BookId::new();
        let note_id = NoteId::new();
        let chapter_id = ChapterId::new();
        let text_ref_id = TextReferenceId::new();
        let text_ref = TextReference {
            id: text_ref_id,
            book_id,
            note_id,
            chapter_id,
            anchor_start: TextPosition { offset: 0 },
            anchor_end: TextPosition { offset: 10 },
            label: Some("Important passage".to_string()),
        };
        assert_eq!(text_ref.id, text_ref_id);
        assert_eq!(text_ref.anchor_start.offset, 0);
        assert_eq!(text_ref.anchor_end.offset, 10);
        assert_eq!(text_ref.label, Some("Important passage".to_string()));
    }

    #[test]
    fn test_model_serialization() {
        let book_id = BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title: "Test Book".to_string(),
            created_at: now,
            updated_at: now,
        };
        let serialized = serde_json::to_string(&book).unwrap();
        let deserialized: Book = serde_json::from_str(&serialized).unwrap();
        assert_eq!(book.id, deserialized.id);
        assert_eq!(book.title, deserialized.title);
    }

    #[test]
    fn test_resource_kind_serialization() {
        let kinds = vec![
            ResourceKind::Character,
            ResourceKind::Place,
            ResourceKind::Object,
        ];
        for kind in kinds {
            let serialized = serde_json::to_string(&kind).unwrap();
            let deserialized: ResourceKind = serde_json::from_str(&serialized).unwrap();
            assert_eq!(kind, deserialized);
        }
    }
}