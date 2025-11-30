use crate::migrations;
use domain::{
    Book, BookId, Chapter, ChapterId, Folder, FolderId, Note, NoteId, Resource, ResourceId,
    ResourceKind, TextPosition, TextReference, TextReferenceId, Timestamp,
};
use anyhow::{Context, Result};
use rusqlite::{params, Connection, Row, types::Type};
use serde_json;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use tracing::{error, info};

// Helper function to convert UUID parse errors
fn parse_uuid(s: &str, col_idx: usize) -> Result<uuid::Uuid, rusqlite::Error> {
    uuid::Uuid::parse_str(s).map_err(|e| rusqlite::Error::InvalidColumnType(col_idx, format!("{}", e), Type::Text))
}

/// Trait for book storage operations
pub trait BookStorage: Send + Sync {
    fn load_book(&self) -> Result<Book>;
    fn save_book(&self, book: &Book) -> Result<()>;

    fn list_folders(&self) -> Result<Vec<Folder>>;
    fn insert_folder(&self, folder: &Folder) -> Result<()>;
    fn update_folder(&self, folder: &Folder) -> Result<()>;
    fn delete_folder(&self, folder_id: FolderId) -> Result<()>;

    fn list_chapters(&self) -> Result<Vec<Chapter>>;
    fn insert_chapter(&self, chapter: &Chapter) -> Result<()>;
    fn update_chapter(&self, chapter: &Chapter) -> Result<()>;
    fn delete_chapter(&self, chapter_id: ChapterId) -> Result<()>;

    fn list_notes(&self) -> Result<Vec<Note>>;
    fn insert_note(&self, note: &Note) -> Result<()>;
    fn update_note(&self, note: &Note) -> Result<()>;
    fn delete_note(&self, note_id: NoteId) -> Result<()>;

    fn list_resources(&self) -> Result<Vec<Resource>>;
    fn insert_resource(&self, resource: &Resource) -> Result<()>;
    fn update_resource(&self, resource: &Resource) -> Result<()>;
    fn delete_resource(&self, resource_id: ResourceId) -> Result<()>;

    fn list_text_references_for_chapter(
        &self,
        chapter_id: ChapterId,
    ) -> Result<Vec<TextReference>>;
    fn list_text_references_for_note(&self, note_id: NoteId) -> Result<Vec<TextReference>>;
    fn insert_text_reference(&self, text_ref: &TextReference) -> Result<()>;
    fn delete_text_reference(&self, text_ref_id: TextReferenceId) -> Result<()>;

    fn save_crdt_snapshot(&self, data: &[u8]) -> Result<()>;
    fn load_crdt_snapshot(&self) -> Result<Option<Vec<u8>>>;
}

/// SQLite-based implementation of BookStorage
pub struct SqliteBookStorage {
    conn: Mutex<Connection>,
}

impl SqliteBookStorage {
    /// Open or create a book database at the given path
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        info!("Opening book storage at: {:?}", path);

        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory for {:?}", path))?;
        }

        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open database at {:?}", path))?;

        // Run migrations
        migrations::create_schema(&conn)?;

        Ok(Self { conn: Mutex::new(conn) })
    }

    /// Create a new in-memory database (useful for testing)
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        migrations::create_schema(&conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }
}

impl BookStorage for SqliteBookStorage {
    fn load_book(&self) -> Result<Book> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, title, created_at, updated_at FROM book LIMIT 1")?;
        let book = stmt.query_row([], |row| {
            Ok(Book {
                id: BookId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                title: row.get(1)?,
                created_at: row.get::<_, String>(2)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(2, format!("{}", e), rusqlite::types::Type::Text))?,
                updated_at: row.get::<_, String>(3)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(3, format!("{}", e), rusqlite::types::Type::Text))?,
            })
        })?;
        Ok(book)
    }

    fn save_book(&self, book: &Book) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO book (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                book.id.0.to_string(),
                book.title,
                book.created_at.to_rfc3339(),
                book.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn list_folders(&self) -> Result<Vec<Folder>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, parent_folder_id, title, order_index FROM folders ORDER BY order_index"
        )?;
        let folders = stmt.query_map([], |row| {
            Ok(Folder {
                id: FolderId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                parent_folder_id: row.get::<_, Option<String>>(2)?
                    .and_then(|s| parse_uuid(s.as_str(), 2).ok())
                    .map(FolderId),
                title: row.get(3)?,
                order_index: row.get(4)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(folders)
    }

    fn insert_folder(&self, folder: &Folder) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO folders (id, book_id, parent_folder_id, title, order_index) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                folder.id.0.to_string(),
                folder.book_id.0.to_string(),
                folder.parent_folder_id.map(|id| id.0.to_string()),
                folder.title,
                folder.order_index,
            ],
        )?;
        Ok(())
    }

    fn update_folder(&self, folder: &Folder) -> Result<()> {
        self.insert_folder(folder)?; // INSERT OR REPLACE
        Ok(())
    }

    fn delete_folder(&self, folder_id: FolderId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM folders WHERE id = ?1",
            params![folder_id.0.to_string()],
        )?;
        Ok(())
    }

    fn list_chapters(&self) -> Result<Vec<Chapter>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, folder_id, title, order_index, ytext_key, created_at, updated_at FROM chapters ORDER BY order_index"
        )?;
        let chapters = stmt.query_map([], |row| {
            Ok(Chapter {
                id: ChapterId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                folder_id: row.get::<_, Option<String>>(2)?
                    .and_then(|s| parse_uuid(s.as_str(), 2).ok())
                    .map(FolderId),
                title: row.get(3)?,
                order_index: row.get(4)?,
                ytext_key: row.get(5)?,
                created_at: row.get::<_, String>(6)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(6, format!("{}", e), rusqlite::types::Type::Text))?,
                updated_at: row.get::<_, String>(7)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(7, format!("{}", e), rusqlite::types::Type::Text))?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(chapters)
    }

    fn insert_chapter(&self, chapter: &Chapter) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chapters (id, book_id, folder_id, title, order_index, ytext_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                chapter.id.0.to_string(),
                chapter.book_id.0.to_string(),
                chapter.folder_id.map(|id| id.0.to_string()),
                chapter.title,
                chapter.order_index,
                chapter.ytext_key,
                chapter.created_at.to_rfc3339(),
                chapter.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn update_chapter(&self, chapter: &Chapter) -> Result<()> {
        self.insert_chapter(chapter)?; // INSERT OR REPLACE
        Ok(())
    }

    fn delete_chapter(&self, chapter_id: ChapterId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM chapters WHERE id = ?1",
            params![chapter_id.0.to_string()],
        )?;
        Ok(())
    }

    fn list_notes(&self) -> Result<Vec<Note>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, title, body_ytext_key, created_at, updated_at FROM notes ORDER BY created_at DESC"
        )?;
        let notes = stmt.query_map([], |row| {
            Ok(Note {
                id: NoteId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                title: row.get(2)?,
                body_ytext_key: row.get(3)?,
                created_at: row.get::<_, String>(4)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(4, format!("{}", e), rusqlite::types::Type::Text))?,
                updated_at: row.get::<_, String>(5)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(5, format!("{}", e), rusqlite::types::Type::Text))?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(notes)
    }

    fn insert_note(&self, note: &Note) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO notes (id, book_id, title, body_ytext_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                note.id.0.to_string(),
                note.book_id.0.to_string(),
                note.title,
                note.body_ytext_key,
                note.created_at.to_rfc3339(),
                note.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn update_note(&self, note: &Note) -> Result<()> {
        self.insert_note(note)?; // INSERT OR REPLACE
        Ok(())
    }

    fn delete_note(&self, note_id: NoteId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM notes WHERE id = ?1",
            params![note_id.0.to_string()],
        )?;
        Ok(())
    }

    fn list_resources(&self) -> Result<Vec<Resource>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, kind, name, short_description, fields_json, body_ytext_key, created_at, updated_at FROM resources ORDER BY kind, name"
        )?;
        let resources = stmt.query_map([], |row| {
            let kind_str: String = row.get(2)?;
            let kind = match kind_str.as_str() {
                "Character" => ResourceKind::Character,
                "Place" => ResourceKind::Place,
                "Object" => ResourceKind::Object,
                _ => return Err(rusqlite::Error::InvalidColumnType(2, kind_str, rusqlite::types::Type::Text)),
            };
            Ok(Resource {
                id: ResourceId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                kind,
                name: row.get(3)?,
                short_description: row.get(4)?,
                fields: serde_json::from_str(row.get::<_, String>(5)?.as_str()).map_err(|e| rusqlite::Error::InvalidColumnType(5, format!("{}", e), Type::Text))?,
                body_ytext_key: row.get(6)?,
                created_at: row.get::<_, String>(7)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(7, format!("{}", e), rusqlite::types::Type::Text))?,
                updated_at: row.get::<_, String>(8)?.parse().map_err(|e| rusqlite::Error::InvalidColumnType(8, format!("{}", e), rusqlite::types::Type::Text))?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(resources)
    }

    fn insert_resource(&self, resource: &Resource) -> Result<()> {
        let kind_str = match resource.kind {
            ResourceKind::Character => "Character",
            ResourceKind::Place => "Place",
            ResourceKind::Object => "Object",
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO resources (id, book_id, kind, name, short_description, fields_json, body_ytext_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                resource.id.0.to_string(),
                resource.book_id.0.to_string(),
                kind_str,
                resource.name,
                resource.short_description,
                serde_json::to_string(&resource.fields)?,
                resource.body_ytext_key,
                resource.created_at.to_rfc3339(),
                resource.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn update_resource(&self, resource: &Resource) -> Result<()> {
        let kind_str = match resource.kind {
            ResourceKind::Character => "Character",
            ResourceKind::Place => "Place",
            ResourceKind::Object => "Object",
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO resources (id, book_id, kind, name, short_description, fields_json, body_ytext_key, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                resource.id.0.to_string(),
                resource.book_id.0.to_string(),
                kind_str,
                resource.name,
                resource.short_description,
                serde_json::to_string(&resource.fields)?,
                resource.body_ytext_key,
                resource.created_at.to_rfc3339(),
                resource.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn delete_resource(&self, resource_id: ResourceId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM resources WHERE id = ?1",
            params![resource_id.0.to_string()],
        )?;
        Ok(())
    }

    fn list_text_references_for_chapter(
        &self,
        chapter_id: ChapterId,
    ) -> Result<Vec<TextReference>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, note_id, chapter_id, anchor_start_offset, anchor_end_offset, label FROM text_references WHERE chapter_id = ?1"
        )?;
        let refs = stmt.query_map(params![chapter_id.0.to_string()], |row| {
            Ok(TextReference {
                id: TextReferenceId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                note_id: NoteId(parse_uuid(row.get::<_, String>(2)?.as_str(), 2)?),
                chapter_id: ChapterId(parse_uuid(row.get::<_, String>(3)?.as_str(), 3)?),
                anchor_start: TextPosition { offset: row.get(4)? },
                anchor_end: TextPosition { offset: row.get(5)? },
                label: row.get(6)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(refs)
    }

    fn list_text_references_for_note(&self, note_id: NoteId) -> Result<Vec<TextReference>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, book_id, note_id, chapter_id, anchor_start_offset, anchor_end_offset, label FROM text_references WHERE note_id = ?1"
        )?;
        let refs = stmt.query_map(params![note_id.0.to_string()], |row| {
            Ok(TextReference {
                id: TextReferenceId(parse_uuid(row.get::<_, String>(0)?.as_str(), 0)?),
                book_id: BookId(parse_uuid(row.get::<_, String>(1)?.as_str(), 1)?),
                note_id: NoteId(parse_uuid(row.get::<_, String>(2)?.as_str(), 2)?),
                chapter_id: ChapterId(parse_uuid(row.get::<_, String>(3)?.as_str(), 3)?),
                anchor_start: TextPosition { offset: row.get(4)? },
                anchor_end: TextPosition { offset: row.get(5)? },
                label: row.get(6)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(refs)
    }

    fn insert_text_reference(&self, text_ref: &TextReference) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO text_references (id, book_id, note_id, chapter_id, anchor_start_offset, anchor_end_offset, label) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                text_ref.id.0.to_string(),
                text_ref.book_id.0.to_string(),
                text_ref.note_id.0.to_string(),
                text_ref.chapter_id.0.to_string(),
                text_ref.anchor_start.offset,
                text_ref.anchor_end.offset,
                text_ref.label,
            ],
        )?;
        Ok(())
    }

    fn delete_text_reference(&self, text_ref_id: TextReferenceId) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM text_references WHERE id = ?1",
            params![text_ref_id.0.to_string()],
        )?;
        Ok(())
    }

    fn save_crdt_snapshot(&self, data: &[u8]) -> Result<()> {
        // Delete old snapshots and insert new one
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM crdt_snapshot", [])?;
        conn.execute(
            "INSERT INTO crdt_snapshot (data, created_at) VALUES (?1, ?2)",
            params![data, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    fn load_crdt_snapshot(&self) -> Result<Option<Vec<u8>>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT data FROM crdt_snapshot ORDER BY id DESC LIMIT 1"
        )?;
        let result = stmt.query_row([], |row| {
            Ok(row.get::<_, Vec<u8>>(0)?)
        });
        match result {
            Ok(data) => Ok(Some(data)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
