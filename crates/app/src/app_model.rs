use domain::{Book, BookDoc, BookId, Chapter, Folder, Note, Resource};
use storage::{BookStorage, SqliteBookStorage};
use sync::SyncClient;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use anyhow::Result;
use uuid::Uuid;

/// Application-level state model
pub struct AppModel {
    pub open_books: Vec<OpenBook>,
    pub active_book_index: Option<usize>,
    pub sync_client: Option<SyncClient>,
    pub sync_base_url: String, // Configurable sync server URL
}

/// Sync status for a book
#[derive(Debug, Clone, PartialEq)]
pub enum SyncStatus {
    Idle,
    Syncing,
    Synced,
    Error(String),
}

/// Represents an open book with its storage and CRDT document
pub struct OpenBook {
    pub book: Book,
    pub storage: Arc<dyn BookStorage + Send + Sync>,
    pub doc: BookDoc,
    // Cached structure:
    pub folders: Vec<Folder>,
    pub chapters: Vec<Chapter>,
    pub notes: Vec<Note>,
    pub resources: Vec<Resource>,
    pub text_references: Vec<domain::TextReference>,
    pub active_chapter_id: Option<domain::ChapterId>,
    pub active_note_id: Option<domain::NoteId>,
    pub active_resource_id: Option<domain::ResourceId>,
    pub active_sidebar_tab: Option<String>, // "notes" or "resources"
    // Sync state:
    pub sync_status: SyncStatus,
    pub last_synced_version: Option<u64>,
    pub client_id: String, // Unique ID for this client instance
}

impl AppModel {
    pub fn new() -> Self {
        // Default sync URL (can be configured via environment variable)
        let sync_url = std::env::var("SYNC_URL")
            .unwrap_or_else(|_| "http://localhost:8787".to_string());
        
        Self {
            open_books: Vec::new(),
            active_book_index: None,
            sync_client: Some(SyncClient::new(sync_url.clone())),
            sync_base_url: sync_url,
        }
    }

    /// Get the sync client (creates one if needed)
    pub fn sync_client(&self) -> Option<&SyncClient> {
        self.sync_client.as_ref()
    }

    /// Update the sync URL and recreate the client
    pub fn set_sync_url(&mut self, url: String) {
        self.sync_base_url = url.clone();
        self.sync_client = Some(SyncClient::new(url));
    }

    pub fn active_book(&self) -> Option<&OpenBook> {
        self.active_book_index
            .and_then(|idx| self.open_books.get(idx))
    }

    pub fn active_book_mut(&mut self) -> Option<&mut OpenBook> {
        self.active_book_index
            .and_then(|idx| self.open_books.get_mut(idx))
    }

    /// Get the books directory path
    pub fn books_dir() -> PathBuf {
        // Use a local data directory
        let mut path = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("writer");
        path.push("books");
        path
    }

    /// Discover available books from the filesystem
    pub fn discover_books() -> Result<Vec<(BookId, String, PathBuf)>> {
        let books_dir = Self::books_dir();
        std::fs::create_dir_all(&books_dir)?;

        let mut books = Vec::new();
        for entry in std::fs::read_dir(&books_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("db") {
                // Try to load the book to get its title
                if let Ok(storage) = SqliteBookStorage::open(&path) {
                    if let Ok(book) = storage.load_book() {
                        let book_id = book.id;
                        let title = book.title;
                        books.push((book_id, title, path));
                    }
                }
            }
        }
        Ok(books)
    }

    /// Open a book from a database path
    pub fn open_book(&mut self, db_path: PathBuf) -> Result<usize> {
        let storage = Arc::new(SqliteBookStorage::open(&db_path)?);
        let book = storage.load_book()?;
        
        // Load or create BookDoc
        let mut doc = BookDoc::new();
        if let Some(snapshot) = storage.load_crdt_snapshot()? {
            doc.apply_snapshot(&snapshot)?;
        }

        let mut open_book = OpenBook::new(book, storage, doc);
        open_book.refresh()?;

        let index = self.open_books.len();
        self.open_books.push(open_book);
        self.active_book_index = Some(index);
        Ok(index)
    }

    /// Create a new book
    pub fn create_book(&mut self, title: String) -> Result<usize> {
        let book_id = BookId::new();
        let now = chrono::Utc::now();
        let book = Book {
            id: book_id,
            title,
            created_at: now,
            updated_at: now,
        };

        // Create database path
        let books_dir = Self::books_dir();
        std::fs::create_dir_all(&books_dir)?;
        let db_path = books_dir.join(format!("{}.db", book_id.0));

        let storage = Arc::new(SqliteBookStorage::open(&db_path)?);
        storage.save_book(&book)?;

        let doc = BookDoc::new();
        let mut open_book = OpenBook::new(book, storage, doc);
        open_book.refresh()?;

        let index = self.open_books.len();
        self.open_books.push(open_book);
        self.active_book_index = Some(index);
        Ok(index)
    }

    /// Save CRDT snapshot for the active book
    pub fn save_active_book_snapshot(&mut self) -> Result<()> {
        if let Some(open_book) = self.active_book_mut() {
            let snapshot = open_book.doc.encode_snapshot();
            open_book.storage.save_crdt_snapshot(&snapshot)?;
        }
        Ok(())
    }

    /// Save CRDT snapshots for all open books
    pub fn save_all_book_snapshots(&mut self) -> Result<()> {
        for open_book in &mut self.open_books {
            let snapshot = open_book.doc.encode_snapshot();
            open_book.storage.save_crdt_snapshot(&snapshot)?;
        }
        Ok(())
    }
}

impl OpenBook {
    pub fn new(book: Book, storage: Arc<dyn BookStorage + Send + Sync>, doc: BookDoc) -> Self {
        Self {
            book,
            storage,
            doc,
            folders: Vec::new(),
            chapters: Vec::new(),
            notes: Vec::new(),
            resources: Vec::new(),
            text_references: Vec::new(),
            active_chapter_id: None,
            active_note_id: None,
            active_resource_id: None,
            active_sidebar_tab: Some("notes".to_string()),
            sync_status: SyncStatus::Idle,
            last_synced_version: None,
            client_id: Uuid::new_v4().to_string(),
        }
    }

    /// Refresh cached data from storage
    pub fn refresh(&mut self) -> anyhow::Result<()> {
        self.folders = self.storage.list_folders()?;
        self.chapters = self.storage.list_chapters()?;
        self.notes = self.storage.list_notes()?;
        self.resources = self.storage.list_resources()?;
        // Load all text references for the book (could be optimized to load on demand)
        // We'll collect all references by iterating through chapters
        let mut all_refs = Vec::new();
        for chapter in &self.chapters {
            let refs = self.storage.list_text_references_for_chapter(chapter.id)?;
            all_refs.extend(refs);
        }
        self.text_references = all_refs;
        Ok(())
    }

    /// Save the CRDT snapshot to storage
    pub fn save_snapshot(&self) -> anyhow::Result<()> {
        let snapshot = self.doc.encode_snapshot();
        self.storage.save_crdt_snapshot(&snapshot)?;
        Ok(())
    }

    /// Sync this book with the remote server
    pub async fn sync(&mut self, sync_client: &SyncClient) -> Result<()> {
        self.sync_status = SyncStatus::Syncing;
        
        // Save current snapshot before syncing
        self.save_snapshot()?;
        
        match sync_client.sync_book(
            self.book.id,
            &self.client_id,
            &mut self.doc,
            self.last_synced_version,
        ).await {
            Ok(server_version) => {
                // Save the merged snapshot
                self.save_snapshot()?;
                self.last_synced_version = Some(server_version);
                self.sync_status = SyncStatus::Synced;
                Ok(())
            }
            Err(e) => {
                self.sync_status = SyncStatus::Error(e.to_string());
                Err(e)
            }
        }
    }
}
