//! CLI test to validate milestone 1: create book, add chapter, save/reload

use domain::{Book, BookDoc, BookId, Chapter, ChapterId};
use chrono::Utc;

fn main() -> anyhow::Result<()> {
    println!("Milestone 1 Validation Test");
    println!("============================");

    // Create a temporary file path
    let temp_dir = std::env::temp_dir();
    let ydoc_path = temp_dir.join("milestone1_test.ydoc");
    
    // Clean up any existing test file
    if ydoc_path.exists() {
        std::fs::remove_file(&ydoc_path)?;
    }

    println!("\n1. Creating new BookDoc...");
    let mut doc = BookDoc::new();
    println!("   ✓ BookDoc created");

    println!("\n2. Creating a new book...");
    let book_id = BookId::new();
    let now = Utc::now();
    let book = Book {
        id: book_id,
        title: "Test Book".to_string(),
        created_at: now,
        updated_at: now,
    };
    doc.set_book(&book)?;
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
    doc.set_chapter(&chapter)?;
    println!("   ✓ Chapter created: {}", chapter.title);

    println!("\n4. Setting chapter text...");
    let chapter_text = "This is the content of Chapter 1.\n\nIt has multiple paragraphs.";
    doc.set_text(&chapter.ytext_key, chapter_text);
    println!("   ✓ Text set in BookDoc");

    println!("\n5. Saving YDoc to file...");
    doc.save_to_file(&ydoc_path)?;
    println!("   ✓ YDoc saved to {:?}", ydoc_path);

    println!("\n6. Reloading book and chapter from YDoc...");
    let loaded_doc = BookDoc::load_from_file(&ydoc_path)?;
    let loaded_book = loaded_doc.get_book()?.expect("Book should exist");
    let chapters = loaded_doc.list_chapters()?;
    println!("   ✓ Book loaded: {}", loaded_book.title);
    println!("   ✓ Found {} chapter(s)", chapters.len());

    assert_eq!(loaded_book.id, book.id);
    assert_eq!(loaded_book.title, book.title);
    assert_eq!(chapters.len(), 1);
    assert_eq!(chapters[0].id, chapter.id);
    assert_eq!(chapters[0].title, chapter.title);

    println!("\n7. Verifying chapter text...");
    let reloaded_text = loaded_doc.get_text(&chapter.ytext_key);
    println!("   Original text length: {} chars", chapter_text.len());
    println!("   Reloaded text length: {} chars", reloaded_text.len());
    assert_eq!(reloaded_text, chapter_text);
    println!("   ✓ Text matches!");

    println!("\n✅ Milestone 1 validation PASSED!");
    println!("\n   Summary:");
    println!("   - Created book and saved to YDoc");
    println!("   - Created chapter and saved to YDoc");
    println!("   - Set text in BookDoc (CRDT)");
    println!("   - Saved YDoc to file");
    println!("   - Reloaded everything from YDoc");
    println!("   - Verified text content matches");

    // Clean up
    std::fs::remove_file(&ydoc_path)?;
    println!("\n   Test file cleaned up.");

    Ok(())
}
