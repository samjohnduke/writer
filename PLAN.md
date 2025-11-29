# Rust Writing App – Full Project Plan

A structured, end-to-end plan for building a cross‑platform writing app in Rust
using:

- `gpui` for the desktop UI
- `y-crdt` for collaborative, conflict‑free text
- SQLite (or similar) for per‑book local storage
- Cloudflare Durable Objects + R2 for sync and backup

---

## 0. Overall Goals and Constraints

- Cross‑platform desktop app: Windows, macOS, Linux.
- Core object: **Book**
  - Each book stored locally as its own DB (one file per book).
  - Syncs with Cloudflare Durable Object + R2.
- Book structure:
  - Folders
  - Chapters (each is text)
- Notes:
  - Each note can reference text selections in chapters.
- Resources:
  - User‑definable *types*, but initially your pre‑defined ones: Characters,
    Places, Objects.
- CRDT:
  - Use `y-crdt` as the core text model for:
    - Chapter content
    - Note bodies
    - (Optionally) long resource descriptions

---

## 1. Project Setup

### 1.1. Create workspace and main crate

- [ ] Create a cargo workspace:

```bash
cargo new writing-app --vcs git
cd writing-app
mkdir crates
```

- [ ] In `Cargo.toml` at the root:

```toml
[workspace]
members = [
    "crates/app",
    "crates/domain",
    "crates/storage",
    "crates/sync",
]
```

- [ ] Create crates:

```bash
cargo new crates/app       # gpui frontend
cargo new crates/domain    # core data model (Book, Chapter, etc.)
cargo new crates/storage   # local storage (sqlite, snapshots)
cargo new crates/sync      # networking + Cloudflare client
```

### 1.2. Dependencies (high level)

In various crates, you’ll eventually use:

- GUI: `gpui`
- CRDT: `y-crdt` (or `yrs` depending on which binding)
- Persistence:
  - `rusqlite` or `sqlx` (sqlite backend)
  - `serde`, `serde_json`, `bincode` for serialization
- Network:
  - `reqwest` or `hyper`/`wasm-bindgen` (for talking to Cloudflare)
  - `tokio` for async
- Misc:
  - `anyhow` or `eyre` for error handling
  - `tracing` for logging

You can add them progressively rather than all at once.

---

## 2. Domain Modeling

Implement in `crates/domain`.

### 2.1. IDs and common types

- [ ] Define strongly typed IDs:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct BookId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct FolderId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ChapterId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NoteId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ResourceId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TextReferenceId(pub uuid::Uuid);
```

- [ ] Decide how you want time stamps:

```rust
pub type Timestamp = chrono::DateTime<chrono::Utc>;
```

### 2.2. Resource model

- [ ] Define resource categories:

```rust
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum ResourceKind {
    Character,
    Place,
    Object,
    // Future: MagicSystem, PlotThread, etc.
}
```

- [ ] Define Resource:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Resource {
    pub id: ResourceId,
    pub book_id: BookId,
    pub kind: ResourceKind,
    pub name: String,
    pub short_description: String,
    /// Flexible key-value attributes, e.g. "Age" -> "26".
    pub fields: std::collections::BTreeMap<String, String>,
    /// Optional long-form body stored in a YText with this key.
    pub body_ytext_key: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
```

### 2.3. Book / Folder / Chapter

- [ ] Folder:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub book_id: BookId,
    pub parent_folder_id: Option<FolderId>,
    pub title: String,
    pub order_index: i32,
}
```

- [ ] Chapter:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Chapter {
    pub id: ChapterId,
    pub book_id: BookId,
    pub folder_id: Option<FolderId>,
    pub title: String,
    pub order_index: i32,
    /// Key into the YDoc's text collection (e.g. "chapter:<uuid>:content").
    pub ytext_key: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
```

- [ ] Book:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Book {
    pub id: BookId,
    pub title: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    /// Optional metadata like author name, etc.
}
```

### 2.4. Notes and Text References

- [ ] Text position representation (initially simple offsets):

```rust
/// Simple position as UTF-16 offset or byte offset (decide and document).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct TextPosition {
    pub offset: u32,
}
```

Later you can upgrade to a CRDT-aware relative position structure.

- [ ] Text reference:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TextReference {
    pub id: TextReferenceId,
    pub book_id: BookId,
    pub note_id: NoteId,
    pub chapter_id: ChapterId,
    pub anchor_start: TextPosition,
    pub anchor_end: TextPosition,
    /// Optional label or description.
    pub label: Option<String>,
}
```

- [ ] Note:

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub book_id: BookId,
    pub title: String,
    /// Key for the YText holding the note body.
    pub body_ytext_key: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
```

---

## 3. Local Storage Design

Implement in `crates/storage`.

### 3.1. Choose storage backend

- [ ] Use SQLite (recommended) with `rusqlite` or `sqlx`.
- [ ] Design: **one SQLite file per Book**.

File paths example:

- `data/books/<book_id>.db`
- Optionally:
  - `data/books/<book_id>.snap` (full CRDT snapshot)
  - `data/books/<book_id>.updates` (journal of incremental updates)

### 3.2. SQLite schema

- [ ] Design the schema:

Tables:

- `book`:
  - `id TEXT PRIMARY KEY`
  - `title TEXT NOT NULL`
  - `created_at TEXT`
  - `updated_at TEXT`

- `folders`:
  - `id TEXT PRIMARY KEY`
  - `parent_folder_id TEXT NULL`
  - `title TEXT NOT NULL`
  - `order_index INTEGER NOT NULL`

- `chapters`:
  - `id TEXT PRIMARY KEY`
  - `folder_id TEXT NULL`
  - `title TEXT NOT NULL`
  - `order_index INTEGER NOT NULL`
  - `ytext_key TEXT NOT NULL`
  - `created_at TEXT`
  - `updated_at TEXT`

- `notes`:
  - `id TEXT PRIMARY KEY`
  - `title TEXT NOT NULL`
  - `body_ytext_key TEXT NOT NULL`
  - `created_at TEXT`
  - `updated_at TEXT`

- `text_references`:
  - `id TEXT PRIMARY KEY`
  - `note_id TEXT NOT NULL`
  - `chapter_id TEXT NOT NULL`
  - `anchor_start_offset INTEGER NOT NULL`
  - `anchor_end_offset INTEGER NOT NULL`
  - `label TEXT NULL`

- `resources`:
  - `id TEXT PRIMARY KEY`
  - `kind TEXT NOT NULL`
  - `name TEXT NOT NULL`
  - `short_description TEXT NOT NULL`
  - `fields_json TEXT NOT NULL` (serialized map)
  - `body_ytext_key TEXT NULL`
  - `created_at TEXT`
  - `updated_at TEXT`

- `metadata` (optional):
  - Key-value settings (e.g. local last sync version).

- [ ] Implement migration function run at DB open.

### 3.3. Storage API

- [ ] Define a `BookStorage` trait:

```rust
pub trait BookStorage {
    fn load_book(&self) -> anyhow::Result<Book>;
    fn save_book(&self, book: &Book) -> anyhow::Result<()>;

    fn list_folders(&self) -> anyhow::Result<Vec<Folder>>;
    fn list_chapters(&self) -> anyhow::Result<Vec<Chapter>>;
    fn list_notes(&self) -> anyhow::Result<Vec<Note>>;
    fn list_resources(&self) -> anyhow::Result<Vec<Resource>>;
    fn list_text_references_for_chapter(
        &self,
        chapter_id: ChapterId,
    ) -> anyhow::Result<Vec<TextReference>>;

    // Insert / update / delete operations...
}
```

- [ ] Implement `SqliteBookStorage` that satisfies this trait.

---

## 4. CRDT Integration

Implement in either `domain` or a new `crdt` module, used by `app` and `sync`.

### 4.1. BookDoc wrapper

- [ ] Create a `BookDoc` struct around `y_crdt::Doc`:

```rust
pub struct BookDoc {
    pub doc: y_crdt::Doc,
}

impl BookDoc {
    pub fn new() -> Self {
        Self { doc: y_crdt::Doc::new() }
    }

    pub fn chapter_text_key(chapter_id: ChapterId) -> String {
        format!("chapter:{}:content", chapter_id.0)
    }

    pub fn note_body_key(note_id: NoteId) -> String {
        format!("note:{}:body", note_id.0)
    }
}
```

### 4.2. Helper methods for YText

- [ ] Provide methods to get text content:

```rust
impl BookDoc {
    pub fn get_text(&self, key: &str) -> String {
        let txn = self.doc.transact();
        let ytext = txn.get_text(key);
        ytext.to_string(&txn)
    }

    pub fn set_text(&self, key: &str, new_text: &str) {
        let mut txn = self.doc.transact_mut();
        let ytext = txn.get_text(key);
        ytext.delete(&mut txn, 0, ytext.len(&txn));
        ytext.push(&mut txn, new_text);
    }
}
```

Later you’ll want a more incremental edit API that maps actual cursor edits to YText ops.

### 4.3. Persistence of YDoc

- [ ] Add methods for binary encoding/decoding:

```rust
impl BookDoc {
    pub fn encode_snapshot(&self) -> Vec<u8> {
        let txn = self.doc.transact();
        y_crdt::updates::encode_state_as_update_v1(&txn)
    }

    pub fn apply_snapshot(&mut self, data: &[u8]) {
        let mut txn = self.doc.transact_mut();
        y_crdt::updates::apply_update_v1(&mut txn, data).unwrap();
    }

    // For incremental updates, later:
    // pub fn encode_update_since(&self, state_vector: &[u8]) -> Vec<u8> { ... }
}
```

- [ ] Decide initial strategy:
  - Phase 1: **Full snapshot only** (simpler).
  - Phase 2: Add incremental updates.

- [ ] Extend `BookStorage` so each book has:
  - A table or file for `crdt_snapshot` (BLOB).
  - Optional `crdt_updates` table (id, data BLOB, timestamp).

---

## 5. Cloud Sync Architecture (Cloudflare DO + R2)

Implement in `crates/sync` and separate Cloudflare project.

### 5.1. Sync model

Goal:

- Each book has a **Durable Object instance** keyed by `book_id`.
- DO keeps:
  - Latest CRDT state (as snapshot and/or updates).
  - A `version` or `last_update_id`.
- Client periodically:
  - Sends local updates since last known `version`.
  - Receives remote updates to apply locally.

### 5.2. Wire protocol (version 1)

Define a simple JSON‑based protocol.

- [ ] Request from client to DO:

```jsonc
{
  "book_id": "uuid",
  "client_id": "uuid",         // Unique per device/installation
  "since_version": 10,         // Last version client has
  "local_snapshot": "base64",  // (initially) full encoded CRDT snapshot
  "local_updates": ["base64"]  // (later) incremental updates
}
```

- [ ] Response from DO:

```jsonc
{
  "book_id": "uuid",
  "server_version": 15,
  "remote_snapshot": null,      // or base64 when sending full snapshot
  "remote_updates": ["base64"]  // incremental updates
}
```

Phase 1:  
- Use **only snapshot**: DO stores a single snapshot per book.
- Client sends:
  - `local_snapshot` on each sync.
- DO:
  - Applies remote snapshot as new state.
  - Returns same snapshot to all devices (plus maybe `updated_at`).

Phase 2 (better, more efficient):  
- Implement incremental updates and versioning.

### 5.3. Durable Object implementation sketch

You’ll write this in TypeScript/JavaScript in a Cloudflare workers project.

- [ ] Data stored in DO:
  - `current_snapshot` (binary, maybe stored in R2 or DO storage).
  - `version` (integer).
  - `last_updated_at`.

- [ ] Endpoints:
  - `POST /sync`:
    - Validate `book_id`.
    - Merge incoming snapshot/updates into stored state.
    - Return new updates and `server_version`.

- [ ] Long‑term snapshots:
  - Periodically upload snapshot to R2:
    - Key: `books/<book_id>/snapshot-<timestamp>.bin`.

### 5.4. Rust sync client

- [ ] In `crates/sync`, implement:

```rust
pub struct SyncClient {
    base_url: String, // DO/worker endpoint
    http_client: reqwest::Client,
    // maybe local device id, etc.
}

pub struct SyncState {
    pub server_version: i64,
}

impl SyncClient {
    pub async fn sync_book(
        &self,
        book_id: BookId,
        local_doc: &BookDoc,
        last_server_version: i64,
    ) -> anyhow::Result<SyncState> {
        // 1) Encode snapshot or updates
        // 2) POST to DO
        // 3) Apply remote snapshot/updates to local_doc
        // 4) Return new SyncState
        Ok(SyncState { server_version: 0 })
    }
}
```

---

## 6. gpui Application Structure

Implement in `crates/app`.

### 6.1. App-level state model

- [ ] Create `AppModel`:

```rust
pub struct AppModel {
    pub open_books: Vec<OpenBook>,
    pub active_book_index: Option<usize>,
}

pub struct OpenBook {
    pub book: Book,
    pub storage: Arc<dyn BookStorage + Send + Sync>,
    pub doc: BookDoc,
    pub last_sync_state: Option<SyncState>,
    // Cached structure:
    pub folders: Vec<Folder>,
    pub chapters: Vec<Chapter>,
    pub notes: Vec<Note>,
    pub resources: Vec<Resource>,
}
```

- [ ] On startup:
  - Load list of available book files from a directory.
  - Automatically open last used book, or show “Open/Create book” screen.

### 6.2. Initial simple UI layout

Goal: get something on screen quickly.

Views:

1. **Book selector** (if multiple books).
2. **Main editor**:
   - Left: tree of folders & chapters.
   - Center: active chapter text editor.
   - Right: list of notes referencing this chapter (or generic notes/resources).

- [ ] Define root view in `main.rs`:

```rust
fn main() {
    gpui::Application::new().run(|cx| {
        let app_model = cx.new_model(|_| AppModel::new());
        cx.open_window(move |cx| root_view(cx, app_model.clone()));
    });
}
```

- [ ] Implement `root_view`:

Pseudo:

```rust
fn root_view(cx: &mut gpui::Context, app: gpui::Model<AppModel>) -> impl gpui::View {
    // Layout with 3 columns:
    // [ Navigation tree ] [ Editor ] [ Sidebar ]
}
```

### 6.3. Navigation tree

- [ ] Left panel shows:
  - Book title.
  - Folders + chapters as tree (folders expandable).
  - Notes section.
  - Resources section.

- [ ] Actions:
  - Click chapter: set active chapter in `OpenBook`.
  - Click note: open note in editor (center or right panel).
  - Click resource: open details in right panel.

### 6.4. Text editor component bound to YText

- [ ] Implement a thin adapter between `gpui` text box/editor and `BookDoc`:

Simplest version: full text binding (replace on change):

```rust
fn chapter_editor_view(
    cx: &mut gpui::Context,
    app: gpui::Model<AppModel>,
    chapter_id: ChapterId,
) -> impl gpui::View {
    // 1. Get current text from YDoc
    // 2. Use gpui text input or custom editor component
    // 3. On change, call BookDoc::set_text
}
```

Later, implement incremental editing:

- On each edit event:
  - Apply corresponding insert/delete to YText.
  - Avoid replacing entire string; improves performance and reduces diff noise.

---

## 7. Notes and Text References UX

### 7.1. Basic note creation

- [ ] When user clicks “New Note”:
  - Create a new `Note` row in DB (with a new `body_ytext_key`).
  - Insert a new YText in `BookDoc` with that key (start empty).
  - Show note editor (center or right panel).

### 7.2. Tying notes to chapter selections

Phase 1 (simple offsets):

- [ ] In the chapter editor:
  - Allow selecting a text range.
  - Provide action “Create note from selection” or “Add reference to note”.

- [ ] On “Create note from selection”:
  - Create new `Note` + associated `TextReference`:
    - `TextReference.chapter_id = current_chapter`
    - `anchor_start.offset` and `anchor_end.offset` from selection.
  - Save both to DB.

- [ ] When user opens a note:
  - Display list of its references.
  - Clicking a reference:
    - Switch to referenced chapter.
    - Scroll to and highlight the range.

- [ ] Right sidebar:
  - Show notes that reference the current chapter.
  - Optionally filter by selection.

Later improvement:  
Switch from simple offsets to CRDT‑relative positions.

---

## 8. Resources UX

### 8.1. Resource definitions (initially hardcoded)

- [ ] For now, assume three categories:
  - Characters
  - Places
  - Objects

- [ ] In the UI:
  - Left panel: groups for each kind.
  - Button to create new resource under each group.

### 8.2. Resource editing

- [ ] Right panel shows:
  - `name`, `kind`, `short_description`
  - A table/list for `fields` (key/value strings).
  - Optional long “body” text area (backed by a YText via `body_ytext_key`).

- [ ] Save changes to both:
  - Local DB (for metadata/fields).
  - YDoc for long body.

---

## 9. Sync Integration in UI

### 9.1. Background sync loop

- [ ] Use an async runtime (`tokio`) integrated with gpui’s event loop.

Simple pattern:

- A dedicated async task per open `Book`:
  - Periodically (e.g. every 30 sec or on demand):
    - Grab encoded snapshot from `BookDoc`.
    - Send to `SyncClient::sync_book`.
    - Apply remote snapshot/updates.

- [ ] Provide manual sync button in UI:
  - “Sync now”.
  - Show sync status text (synced, pending, error).

### 9.2. Conflict-handling

Because of CRDT, main conflicts are handled automatically.

Be aware:

- Structure vs text:
  - Text edits are safe (YDoc).
  - Folder/chapter/note creation/deletion is not CRDT‑managed initially
    (since stored in DB).
- Phase 1 approach:
  - Declare “one writer at a time” for structure:
    - Only current device changes structure.
    - Text is fully collaborative.
- Phase 2 improvement:
  - Move more structure into the YDoc as maps/arrays.

---

## 10. Security / Accounts (minimal version)

Phase 1:

- [ ] No multi-user accounts, treat DO as “per user” keyed by a secret or
  static token you configure.
- [ ] Add basic auth header or API token:
  - Store token locally and in Cloudflare env variables.

Phase 2:

- [ ] Introduce proper user auth (application-level accounts).
- [ ] Each user gets their own namespace of books in R2/DO.

---

## 11. Milestone Breakdown

### Milestone 1 – Core skeleton

- [ ] Workspace created with `app`, `domain`, `storage`, `sync`.
- [ ] Domain types compiled, tests for ID conversions + basic constructors.
- [ ] `SqliteBookStorage` that can:
  - [ ] Create a new empty book file.
  - [ ] Load and list folders/chapters/notes/resources.
- [ ] `BookDoc` with snapshot encode/decode.

**Exit criteria**:  
You can create a book, add one chapter, save and reload it from disk (no UI).

---

### Milestone 2 – Minimal desktop UI

- [ ] Integrate `gpui`:
  - [ ] Main window with a dummy layout.
- [ ] Hook `AppModel` to load one book at startup.
- [ ] Left navigation showing chapters.
- [ ] Center panel shows text editor for a single chapter:
  - [ ] Text synced with `BookDoc`.
  - [ ] Locally persisted on exit (snapshot).

**Exit criteria**:  
You can type in a chapter and on restart see your previous text.

---

### Milestone 3 – Notes and Resources

- [ ] UI to create and edit Notes:
  - [ ] Note list.
  - [ ] Note body editor bound to YText.
- [ ] Basic TextReference creation from chapter selection
  (even if selection UI is primitive at first).
- [ ] Resources panel:
  - [ ] List by kind.
  - [ ] Detail view with editable name, description, fields.

**Exit criteria**:  
You can create notes, link them to chapters, and create/view/edit resources.

---

### Milestone 4 – Cloud Sync (snapshot-based)

- [ ] Cloudflare Worker + Durable Object project created.
- [ ] DO implements `/sync` endpoint with:
  - [ ] Basic snapshot storage in DO state or R2.
  - [ ] Simple version number.
- [ ] `SyncClient::sync_book`:
  - [ ] Sends local snapshot, receives remote snapshot.
  - [ ] Applies snapshot to local `BookDoc`.
- [ ] UI:
  - [ ] Manual “Sync now” button.
  - [ ] Simple sync status indicator.

**Exit criteria**:  
Two devices (or two copies) of the app can share a book and see each other’s
changes after pressing “Sync now”.

---

### Milestone 5 – Polish and Incremental Improvements

- [ ] Better editor behavior:
  - [ ] Incremental CRDT edits instead of full string replace.
- [ ] Improved text references:
  - [ ] Use CRDT-relative positions if feasible.
- [ ] Background auto-sync and conflict handling for structure.
- [ ] UX improvements:
  - [ ] Keyboard shortcuts.
  - [ ] Better navigation.
  - [ ] Search inside book.

---

## 12. Testing and Tooling

### 12.1. Automated tests

- [ ] Unit tests in `domain`:
  - [ ] Creation of books, folders, chapters, resources, notes.
- [ ] Integration tests in `storage`:
  - [ ] Create DB, run migrations, round-trip entities.
- [ ] Integration tests in `sync`:
  - [ ] Mock DO or local HTTP server.
  - [ ] Validate snapshot uploads and merges.

### 12.2. Dev tools

- [ ] Add `cargo fmt` + `cargo clippy` to your workflow.
- [ ] Optionally set up `justfile` or `Makefile` for:
  - `just run`
  - `just test`
  - `just lint`

---

## 13. Future Ideas (Optional Backlog)

- [ ] Multiple views: open two chapters side-by-side.
- [ ] Timeline view for notes/resources.
- [ ] “Story bible” exports: generate markdown/HTML from resources & notes.
- [ ] Advanced resource schemas editable by user (define new resource kinds).
- [ ] Multi-user collaborative editing (true realtime).

---

## 14. Practical Next Steps

1. Implement `domain` crate models fully and compile.
2. Implement `storage` with SQLite and migrations for one book file.
3. Create a simple CLI that:
   - Creates a book.
   - Adds one chapter.
   - Saves and reloads.
4. Then wire in `gpui` in `app` and render that one chapter.

Keep the Cloudflare part for after you have a nice local-only writing
experience working.