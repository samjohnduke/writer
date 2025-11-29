use anyhow::Result;
use tracing::info;

/// Create the initial database schema
pub fn create_schema(conn: &rusqlite::Connection) -> Result<()> {
    info!("Creating database schema");

    // Create book table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS book (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
        [],
    )?;

    // Create folders table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS folders (
            id TEXT PRIMARY KEY,
            book_id TEXT NOT NULL,
            parent_folder_id TEXT,
            title TEXT NOT NULL,
            order_index INTEGER NOT NULL,
            FOREIGN KEY (book_id) REFERENCES book(id)
        )",
        [],
    )?;

    // Create chapters table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chapters (
            id TEXT PRIMARY KEY,
            book_id TEXT NOT NULL,
            folder_id TEXT,
            title TEXT NOT NULL,
            order_index INTEGER NOT NULL,
            ytext_key TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (book_id) REFERENCES book(id),
            FOREIGN KEY (folder_id) REFERENCES folders(id)
        )",
        [],
    )?;

    // Create notes table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS notes (
            id TEXT PRIMARY KEY,
            book_id TEXT NOT NULL,
            title TEXT NOT NULL,
            body_ytext_key TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (book_id) REFERENCES book(id)
        )",
        [],
    )?;

    // Create text_references table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS text_references (
            id TEXT PRIMARY KEY,
            book_id TEXT NOT NULL,
            note_id TEXT NOT NULL,
            chapter_id TEXT NOT NULL,
            anchor_start_offset INTEGER NOT NULL,
            anchor_end_offset INTEGER NOT NULL,
            label TEXT,
            FOREIGN KEY (book_id) REFERENCES book(id),
            FOREIGN KEY (note_id) REFERENCES notes(id),
            FOREIGN KEY (chapter_id) REFERENCES chapters(id)
        )",
        [],
    )?;

    // Create resources table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS resources (
            id TEXT PRIMARY KEY,
            book_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            short_description TEXT NOT NULL,
            fields_json TEXT NOT NULL,
            body_ytext_key TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (book_id) REFERENCES book(id)
        )",
        [],
    )?;

    // Create metadata table for sync state and other settings
    conn.execute(
        "CREATE TABLE IF NOT EXISTS metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        [],
    )?;

    // Create crdt_snapshot table for storing CRDT snapshots
    conn.execute(
        "CREATE TABLE IF NOT EXISTS crdt_snapshot (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            data BLOB NOT NULL,
            created_at TEXT NOT NULL
        )",
        [],
    )?;

    info!("Database schema created successfully");
    Ok(())
}
