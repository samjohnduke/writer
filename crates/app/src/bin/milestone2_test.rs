use domain::{Book, BookDoc, BookId, Chapter, ChapterId};
use anyhow::Result;

fn main() -> Result<()> {
    // Create a temporary file path
    let temp_dir = std::env::temp_dir();
    let ydoc_path = temp_dir.join(format!("milestone2_test_{}.ydoc", domain::BookId::new().0));

    // Create a book
    let book_id = BookId::new();
    let now = chrono::Utc::now();
    let book = Book {
        id: book_id,
        title: "Milestone 2 Test Book".to_string(),
        created_at: now,
        updated_at: now,
    };

    // Create a chapter
    let chapter_id = ChapterId::new();
    let chapter = Chapter {
        id: chapter_id,
        book_id,
        folder_id: None,
        title: "Test Chapter".to_string(),
        order_index: 0,
        ytext_key: BookDoc::chapter_text_key(chapter_id),
        created_at: now,
        updated_at: now,
    };

    // Create BookDoc and set some text
    let mut doc = BookDoc::new();
    doc.set_book(&book)?;
    doc.set_chapter(&chapter)?;
    let text_key = BookDoc::chapter_text_key(chapter_id);
    let test_text = "This is test content that should persist after restart.\n\nIt has multiple lines.\n\nAnd some formatting: **bold**, *italic*, <u>underline</u>, ~~strikethrough~~.";
    doc.set_text(&text_key, test_text);

    // Save YDoc to file
    doc.save_to_file(&ydoc_path)?;

    println!("✓ Created book and chapter");
    println!("✓ Set chapter text: {}", test_text);
    println!("✓ Saved YDoc to file");

    // Now reload everything
    let loaded_doc = BookDoc::load_from_file(&ydoc_path)?;
    let loaded_book = loaded_doc.get_book()?.expect("Book should exist");
    let loaded_chapters = loaded_doc.list_chapters()?;

    // Get the text back
    let loaded_text = loaded_doc.get_text(&text_key);

    println!("\n✓ Reloaded book and chapter");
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
    std::fs::remove_file(&ydoc_path)?;
    println!("\n✓ Cleaned up test file");

    Ok(())
}
