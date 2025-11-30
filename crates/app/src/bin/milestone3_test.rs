use domain::{Book, BookId, Chapter, ChapterId, Note, NoteId, Resource, ResourceId, ResourceKind, TextReference, TextReferenceId, TextPosition};
use storage::{BookStorage, SqliteBookStorage};
use domain::BookDoc;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    // Create a temporary database path
    let test_dir = std::env::temp_dir();
    let db_path = test_dir.join(format!("milestone3_test_{}.db", domain::BookId::new().0));
    
    println!("Testing Milestone 3: Notes and Resources");
    println!("Database: {:?}", db_path);
    
    // Create a new book
    let storage = Arc::new(SqliteBookStorage::open(&db_path)?);
    let book_id = BookId::new();
    let book = Book {
        id: book_id,
        title: "Test Book".to_string(),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    storage.save_book(&book)?;
    
    // Create a chapter
    let chapter_id = ChapterId::new();
    let chapter = Chapter {
        id: chapter_id,
        book_id,
        folder_id: None,
        title: "Chapter 1".to_string(),
        order_index: 0,
        ytext_key: domain::BookDoc::chapter_text_key(chapter_id),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    storage.insert_chapter(&chapter)?;
    
    // Initialize BookDoc and add some chapter text
    let mut doc = BookDoc::new();
    let chapter_text_key = BookDoc::chapter_text_key(chapter_id);
    doc.set_text(&chapter_text_key, "This is a test chapter with some text.");
    storage.save_crdt_snapshot(&doc.encode_snapshot())?;
    
    // Test 1: Create a note
    println!("\n1. Creating a note...");
    let note_id = NoteId::new();
    let note = Note {
        id: note_id,
        book_id,
        title: "Test Note".to_string(),
        body_ytext_key: BookDoc::note_body_key(note_id),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    storage.insert_note(&note)?;
    
    // Add note body text
    let note_body_key = BookDoc::note_body_key(note_id);
    doc.set_text(&note_body_key, "This is the note body content.");
    storage.save_crdt_snapshot(&doc.encode_snapshot())?;
    
    // Test 2: Create a text reference linking note to chapter
    println!("2. Creating a text reference...");
    let text_ref_id = TextReferenceId::new();
    let text_ref = TextReference {
        id: text_ref_id,
        book_id,
        note_id,
        chapter_id,
        anchor_start: TextPosition { offset: 10 },
        anchor_end: TextPosition { offset: 20 },
        label: Some("test chapter".to_string()),
    };
    storage.insert_text_reference(&text_ref)?;
    
    // Test 3: Create a resource
    println!("3. Creating a resource...");
    let resource_id = ResourceId::new();
    let mut resource = Resource {
        id: resource_id,
        book_id,
        kind: ResourceKind::Character,
        name: "Test Character".to_string(),
        short_description: "A test character".to_string(),
        fields: std::collections::BTreeMap::new(),
        body_ytext_key: Some(format!("resource:{}:body", resource_id.0)),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    resource.fields.insert("Age".to_string(), "25".to_string());
    resource.fields.insert("Occupation".to_string(), "Writer".to_string());
    storage.insert_resource(&resource)?;
    
    // Add resource body text
    if let Some(ref body_key) = resource.body_ytext_key {
        doc.set_text(body_key, "This is the character's backstory.");
        storage.save_crdt_snapshot(&doc.encode_snapshot())?;
    }
    
    // Test 4: Reload and verify everything
    println!("4. Reloading and verifying...");
    let loaded_book = storage.load_book()?;
    assert_eq!(loaded_book.id, book_id);
    
    let loaded_chapters = storage.list_chapters()?;
    assert_eq!(loaded_chapters.len(), 1);
    assert_eq!(loaded_chapters[0].id, chapter_id);
    
    let loaded_notes = storage.list_notes()?;
    assert_eq!(loaded_notes.len(), 1);
    assert_eq!(loaded_notes[0].id, note_id);
    assert_eq!(loaded_notes[0].title, "Test Note");
    
    let loaded_text_refs = storage.list_text_references_for_note(note_id)?;
    assert_eq!(loaded_text_refs.len(), 1);
    assert_eq!(loaded_text_refs[0].note_id, note_id);
    assert_eq!(loaded_text_refs[0].chapter_id, chapter_id);
    
    let loaded_resources = storage.list_resources()?;
    assert_eq!(loaded_resources.len(), 1);
    assert_eq!(loaded_resources[0].id, resource_id);
    assert_eq!(loaded_resources[0].name, "Test Character");
    assert_eq!(loaded_resources[0].fields.len(), 2);
    assert_eq!(loaded_resources[0].fields.get("Age"), Some(&"25".to_string()));
    
    // Reload CRDT snapshot and verify text content
    let snapshot = storage.load_crdt_snapshot()?;
    assert!(snapshot.is_some());
    let mut loaded_doc = BookDoc::new();
    loaded_doc.apply_snapshot(snapshot.as_ref().unwrap())?;
    
    let chapter_text = loaded_doc.get_text(&chapter_text_key);
    assert_eq!(chapter_text, "This is a test chapter with some text.");
    
    let note_text = loaded_doc.get_text(&note_body_key);
    assert_eq!(note_text, "This is the note body content.");
    
    if let Some(ref body_key) = resource.body_ytext_key {
        let resource_text = loaded_doc.get_text(body_key);
        assert_eq!(resource_text, "This is the character's backstory.");
    }
    
    // Test 5: Update resource fields
    println!("5. Updating resource fields...");
    let mut updated_resource = loaded_resources[0].clone();
    updated_resource.fields.insert("Age".to_string(), "26".to_string());
    updated_resource.fields.insert("Location".to_string(), "New York".to_string());
    storage.update_resource(&updated_resource)?;
    
    let reloaded_resources = storage.list_resources()?;
    assert_eq!(reloaded_resources[0].fields.len(), 3);
    assert_eq!(reloaded_resources[0].fields.get("Age"), Some(&"26".to_string()));
    assert_eq!(reloaded_resources[0].fields.get("Location"), Some(&"New York".to_string()));
    
    println!("\n✅ All Milestone 3 tests passed!");
    println!("   - Notes can be created and stored");
    println!("   - Text references link notes to chapters");
    println!("   - Resources can be created with fields");
    println!("   - Resource fields can be updated");
    println!("   - All data persists correctly");
    
    // Cleanup
    std::fs::remove_file(&db_path)?;
    println!("\nCleaned up test database.");
    
    Ok(())
}

