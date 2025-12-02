use domain::{Book, BookDoc, BookId, Chapter, Folder, Resource};
use std::path::PathBuf;
use anyhow::Result;

/// Application-level state model
pub struct AppModel {
    pub open_books: Vec<OpenBook>,
    pub active_book_index: Option<usize>,
}

/// Represents an open book with its CRDT document
pub struct OpenBook {
    pub book: Book,
    pub doc: BookDoc,
    // Cached structure (loaded from YDoc):
    pub folders: Vec<Folder>,
    pub chapters: Vec<Chapter>,
    pub resources: Vec<Resource>,
    pub active_chapter_id: Option<domain::ChapterId>,
    pub active_resource_id: Option<domain::ResourceId>,
    pub active_sidebar_tab: Option<String>, // "resources"
    pub expanded_folders: std::collections::HashSet<domain::FolderId>,
    /// Track which chapters have open editors (tabs)
    pub open_chapter_ids: std::collections::HashSet<domain::ChapterId>,
}

impl AppModel {
    pub fn new() -> Self {
        Self {
            open_books: Vec::new(),
            active_book_index: None,
        }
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
    /// Looks for .ydoc files and loads book metadata from YDoc
    pub fn discover_books() -> Result<Vec<(BookId, String, PathBuf)>> {
        let books_dir = Self::books_dir();
        std::fs::create_dir_all(&books_dir)?;

        let mut books = Vec::new();
        for entry in std::fs::read_dir(&books_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("ydoc") {
                // Extract book_id from filename
                if let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if let Ok(uuid) = uuid::Uuid::parse_str(file_stem) {
                        let book_id = BookId(uuid);
                        // Try to load the book metadata from YDoc
                        if let Ok(doc) = BookDoc::load_from_file(&path) {
                            if let Ok(Some(book)) = doc.get_book() {
                                books.push((book_id, book.title, path));
                            }
                        }
                    }
                }
            }
        }
        Ok(books)
    }

    /// Set the active chapter (opens it if not already open)
    pub fn set_active_chapter(&mut self, chapter_id: domain::ChapterId) -> Result<()> {
        if let Some(open_book) = self.active_book_mut() {
            open_book.open_chapter(chapter_id);
        }
        Ok(())
    }

    /// Close a chapter
    pub fn close_chapter(&mut self, chapter_id: domain::ChapterId) -> Result<()> {
        if let Some(open_book) = self.active_book_mut() {
            open_book.close_chapter(chapter_id);
        }
        Ok(())
    }

    /// Open a book from a YDoc file path
    pub fn open_book(&mut self, ydoc_path: PathBuf) -> Result<usize> {
        // Load BookDoc from file
        let mut doc = BookDoc::load_from_file(&ydoc_path)?;
        
        // Load or create book metadata
        let book = if let Ok(Some(loaded_book)) = doc.get_book() {
            loaded_book
        } else {
            // Extract book_id from filename if metadata doesn't exist
            let book_id = if let Some(file_stem) = ydoc_path.file_stem().and_then(|s| s.to_str()) {
                if let Ok(uuid) = uuid::Uuid::parse_str(file_stem) {
                    BookId(uuid)
                } else {
                    BookId::new()
                }
            } else {
                BookId::new()
            };
            
            // Create default book metadata
            let now = chrono::Utc::now();
            let book = Book {
                id: book_id,
                title: "Untitled Book".to_string(),
                created_at: now,
                updated_at: now,
            };
            
            // Save book metadata to YDoc
            doc.set_book(&book)?;
            doc.save_to_file(&ydoc_path)?;
            
            book
        };

        let mut open_book = OpenBook::new(book, doc);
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
            title: title.clone(),
            created_at: now,
            updated_at: now,
        };

        // Create YDoc file path
        let books_dir = Self::books_dir();
        std::fs::create_dir_all(&books_dir)?;
        let ydoc_path = BookDoc::default_file_path(book_id);

        // Create new BookDoc and save book metadata
        let mut doc = BookDoc::new();
        doc.set_book(&book)?;
        doc.save_to_file(&ydoc_path)?;

        let mut open_book = OpenBook::new(book, doc);
        open_book.refresh()?;

        let index = self.open_books.len();
        self.open_books.push(open_book);
        self.active_book_index = Some(index);
        Ok(index)
    }

    /// Save CRDT snapshot for the active book
    pub fn save_active_book_snapshot(&mut self) -> Result<()> {
        if let Some(open_book) = self.active_book_mut() {
            open_book.doc.save_to_default_path(open_book.book.id)?;
        }
        Ok(())
    }

    /// Save CRDT snapshots for all open books
    pub fn save_all_book_snapshots(&mut self) -> Result<()> {
        for open_book in &mut self.open_books {
            open_book.doc.save_to_default_path(open_book.book.id)?;
        }
        Ok(())
    }
}

impl OpenBook {
    pub fn new(book: Book, doc: BookDoc) -> Self {
        Self {
            book,
            doc,
            folders: Vec::new(),
            chapters: Vec::new(),
            resources: Vec::new(),
            active_chapter_id: None,
            active_resource_id: None,
            active_sidebar_tab: Some("resources".to_string()),
            expanded_folders: std::collections::HashSet::new(),
            open_chapter_ids: std::collections::HashSet::new(),
        }
    }

    /// Open a chapter (add to open chapters and set as active)
    pub fn open_chapter(&mut self, chapter_id: domain::ChapterId) {
        self.open_chapter_ids.insert(chapter_id);
        self.active_chapter_id = Some(chapter_id);
    }

    /// Close a chapter (remove from open chapters)
    /// If it was active, switch to another open chapter or clear active
    pub fn close_chapter(&mut self, chapter_id: domain::ChapterId) {
        self.open_chapter_ids.remove(&chapter_id);
        
        // If we closed the active chapter, switch to another one
        if self.active_chapter_id == Some(chapter_id) {
            // Find another open chapter
            if let Some(&other_id) = self.open_chapter_ids.iter().next() {
                self.active_chapter_id = Some(other_id);
            } else {
                self.active_chapter_id = None;
            }
        }
    }

    /// Get list of open chapter IDs
    pub fn open_chapters(&self) -> &std::collections::HashSet<domain::ChapterId> {
        &self.open_chapter_ids
    }

    /// Refresh cached data from YDoc
    pub fn refresh(&mut self) -> anyhow::Result<()> {
        self.folders = self.doc.list_folders()?;
        self.chapters = self.doc.list_chapters()?;
        self.resources = self.doc.list_resources()?;
        Ok(())
    }

    /// Save the CRDT snapshot to disk
    pub fn save_snapshot(&self) -> anyhow::Result<()> {
        self.doc.save_to_default_path(self.book.id)?;
        Ok(())
    }
}
