use domain::{Book, BookDoc, Chapter, Folder, Note, Resource};
use storage::BookStorage;
use std::sync::Arc;

/// Application-level state model
pub struct AppModel {
    pub open_books: Vec<OpenBook>,
    pub active_book_index: Option<usize>,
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
    pub active_chapter_id: Option<domain::ChapterId>,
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
            active_chapter_id: None,
        }
    }

    /// Refresh cached data from storage
    pub fn refresh(&mut self) -> anyhow::Result<()> {
        self.folders = self.storage.list_folders()?;
        self.chapters = self.storage.list_chapters()?;
        self.notes = self.storage.list_notes()?;
        self.resources = self.storage.list_resources()?;
        Ok(())
    }
}
