use domain::{Book, BookDoc, BookId, Chapter, ChapterId};
use storage::{BookStorage, SqliteBookStorage};
use anyhow::Result;

fn main() -> Result<()> {
    // Create a temporary database path
    let temp_dir = std::env::temp_dir();
    let db_path = temp_dir.join(format!("milestone2_test_{}.db", domain::BookId::new().0));

    // Create storage
    let storage = SqliteBookStorage::open(&db_path)?;

    // Create a book
    let book_id = BookId::new();
    let now = chrono::Utc::now();
    let book = Book {
        id: book_id,
        title: "Milestone 2 Test Book".to_string(),
        created_at: now,
        updated_at: now,
    };
    storage.save_book(&book)?;

    // Create a chapter
    let chapter_id = ChapterId::new();
    let chapter = Chapter {
        id: chapter_id,
        book_id,
        folder_id: None,
        title: "Test Chapter".to_string(),
        order_index: 0,
        ytext_key: format!("chapter:{}:content", chapter_id.0),
        created_at: now,
        updated_at: now,
    };
    storage.insert_chapter(&chapter)?;

    // Create BookDoc and set some text
    let mut doc = BookDoc::new();
    let text_key = BookDoc::chapter_text_key(chapter_id);
    let test_text = "This is test content that should persist after restart.\n\nIt has multiple lines.\n\nAnd some formatting: **bold**, *italic*, <u>underline</u>, ~~strikethrough~~.";
    doc.set_text(&text_key, test_text);

    // Save CRDT snapshot
    let snapshot = doc.encode_snapshot();
    storage.save_crdt_snapshot(&snapshot)?;

    println!("✓ Created book and chapter");
    println!("✓ Set chapter text: {}", test_text);
    println!("✓ Saved CRDT snapshot");

    // Now reload everything
    let loaded_book = storage.load_book()?;
    let loaded_chapters = storage.list_chapters()?;
    let loaded_snapshot = storage.load_crdt_snapshot()?.expect("Snapshot should exist");

    // Recreate BookDoc and apply snapshot
    let mut loaded_doc = BookDoc::new();
    loaded_doc.apply_snapshot(&loaded_snapshot)?;

    // Get the text back
    let loaded_text = loaded_doc.get_text(&text_key);

    println!("\n✓ Reloaded book and chapter");
    println!("✓ Applied CRDT snapshot");
    println!("✓ Retrieved text: {}", loaded_text);

    // Verify
    assert_eq!(book.id, loaded_book.id);
    assert_eq!(book.title, loaded_book.title);
    assert_eq!(1, loaded_chapters.len());
    assert_eq!(chapter.id, loaded_chapters[0].id);
    assert_eq!(test_text, loaded_text);

    println!("\n✅ Milestone 2 validation PASSED!");
    println!("   - Book persisted correctly");
    println!("   - Chapter persisted correctly");
    println!("   - CRDT text content persisted correctly");
    println!("   - Text matches original after reload");

    // Cleanup
    std::fs::remove_file(&db_path)?;
    println!("\n✓ Cleaned up test database");

    Ok(())
}
