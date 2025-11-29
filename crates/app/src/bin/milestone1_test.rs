//! CLI test to validate milestone 1: create book, add chapter, save/reload

use domain::{Book, BookDoc, BookId, Chapter, ChapterId};
use storage::{SqliteBookStorage, BookStorage};
use chrono::Utc;

fn main() -> anyhow::Result<()> {
    println!("Milestone 1 Validation Test");
    println!("============================");

    // Create a temporary database path
    let temp_dir = std::env::temp_dir();
    let db_path = temp_dir.join("milestone1_test.db");
    
    // Clean up any existing test database
    if db_path.exists() {
        std::fs::remove_file(&db_path)?;
    }

    println!("\n1. Creating book storage...");
    let storage = SqliteBookStorage::open(&db_path)?;
    println!("   ✓ Storage created");

    println!("\n2. Creating a new book...");
    let book_id = BookId::new();
    let now = Utc::now();
    let book = Book {
        id: book_id,
        title: "Test Book".to_string(),
        created_at: now,
        updated_at: now,
    };
    storage.save_book(&book)?;
    println!("   ✓ Book created: {}", book.title);

    println!("\n3. Creating a chapter...");
    let chapter_id = ChapterId::new();
    let chapter = Chapter {
        id: chapter_id,
        book_id,
        folder_id: None,
        title: "Chapter 1".to_string(),
        order_index: 0,
        ytext_key: BookDoc::chapter_text_key(chapter_id),
        created_at: now,
        updated_at: now,
    };
    storage.insert_chapter(&chapter)?;
    println!("   ✓ Chapter created: {}", chapter.title);

    println!("\n4. Creating BookDoc and setting chapter text...");
    let mut doc = BookDoc::new();
    let chapter_text = "This is the content of Chapter 1.\n\nIt has multiple paragraphs.";
    doc.set_text(&chapter.ytext_key, chapter_text);
    println!("   ✓ Text set in BookDoc");

    println!("\n5. Saving CRDT snapshot...");
    let snapshot = doc.encode_snapshot();
    storage.save_crdt_snapshot(&snapshot)?;
    println!("   ✓ Snapshot saved ({} bytes)", snapshot.len());

    println!("\n6. Reloading book and chapter from storage...");
    let loaded_book = storage.load_book()?;
    let chapters = storage.list_chapters()?;
    println!("   ✓ Book loaded: {}", loaded_book.title);
    println!("   ✓ Found {} chapter(s)", chapters.len());

    assert_eq!(loaded_book.id, book.id);
    assert_eq!(loaded_book.title, book.title);
    assert_eq!(chapters.len(), 1);
    assert_eq!(chapters[0].id, chapter.id);
    assert_eq!(chapters[0].title, chapter.title);

    println!("\n7. Reloading CRDT snapshot...");
    let loaded_snapshot = storage.load_crdt_snapshot()?.expect("Snapshot should exist");
    let mut reloaded_doc = BookDoc::new();
    reloaded_doc.apply_snapshot(&loaded_snapshot)?;
    println!("   ✓ Snapshot loaded and applied");

    println!("\n8. Verifying chapter text...");
    let reloaded_text = reloaded_doc.get_text(&chapter.ytext_key);
    println!("   Original text length: {} chars", chapter_text.len());
    println!("   Reloaded text length: {} chars", reloaded_text.len());
    assert_eq!(reloaded_text, chapter_text);
    println!("   ✓ Text matches!");

    println!("\n✅ Milestone 1 validation PASSED!");
    println!("\n   Summary:");
    println!("   - Created book and saved to SQLite");
    println!("   - Created chapter and saved to SQLite");
    println!("   - Set text in BookDoc (CRDT)");
    println!("   - Saved CRDT snapshot to SQLite");
    println!("   - Reloaded everything from SQLite");
    println!("   - Verified text content matches");

    // Clean up
    std::fs::remove_file(&db_path)?;
    println!("\n   Test database cleaned up.");

    Ok(())
}
