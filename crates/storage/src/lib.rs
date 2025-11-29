mod migrations;
mod sqlite_storage;

pub use sqlite_storage::{SqliteBookStorage, BookStorage};

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Book, Chapter, Resource, ResourceKind};
    use std::collections::BTreeMap;

    #[test]
    fn test_migration() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        // Verify tables exist by trying to query them
        let _folders = storage.list_folders().unwrap();
        let _chapters = storage.list_chapters().unwrap();
        let _notes = storage.list_notes().unwrap();
        let _resources = storage.list_resources().unwrap();
    }

    #[test]
    fn test_create_book() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        let book_id = domain::BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title: "Test Book".to_string(),
            created_at: now,
            updated_at: now,
        };
        storage.save_book(&book).unwrap();
        let loaded = storage.load_book().unwrap();
        assert_eq!(book.id, loaded.id);
        assert_eq!(book.title, loaded.title);
    }

    #[test]
    fn test_create_chapter() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        let book_id = domain::BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title: "Test Book".to_string(),
            created_at: now,
            updated_at: now,
        };
        storage.save_book(&book).unwrap();

        let chapter_id = domain::ChapterId::new();
        let chapter = Chapter {
            id: chapter_id,
            book_id,
            folder_id: None,
            title: "Chapter 1".to_string(),
            order_index: 0,
            ytext_key: format!("chapter:{}:content", chapter_id.0),
            created_at: now,
            updated_at: now,
        };
        storage.insert_chapter(&chapter).unwrap();

        let chapters = storage.list_chapters().unwrap();
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0].id, chapter_id);
        assert_eq!(chapters[0].title, "Chapter 1");
    }

    #[test]
    fn test_round_trip_chapter() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        let book_id = domain::BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title: "Test Book".to_string(),
            created_at: now,
            updated_at: now,
        };
        storage.save_book(&book).unwrap();

        let chapter_id = domain::ChapterId::new();
        let chapter = Chapter {
            id: chapter_id,
            book_id,
            folder_id: None,
            title: "Chapter 1".to_string(),
            order_index: 0,
            ytext_key: format!("chapter:{}:content", chapter_id.0),
            created_at: now,
            updated_at: now,
        };
        storage.insert_chapter(&chapter).unwrap();

        let loaded_chapters = storage.list_chapters().unwrap();
        assert_eq!(loaded_chapters.len(), 1);
        let loaded = &loaded_chapters[0];
        assert_eq!(loaded.id, chapter.id);
        assert_eq!(loaded.title, chapter.title);
        assert_eq!(loaded.ytext_key, chapter.ytext_key);
    }

    #[test]
    fn test_crdt_snapshot() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        let data = b"test snapshot data";
        storage.save_crdt_snapshot(data).unwrap();
        let loaded = storage.load_crdt_snapshot().unwrap();
        assert_eq!(loaded, Some(data.to_vec()));
    }

    #[test]
    fn test_empty_snapshot() {
        let storage = SqliteBookStorage::in_memory().unwrap();
        let loaded = storage.load_crdt_snapshot().unwrap();
        assert_eq!(loaded, None);
    }
}