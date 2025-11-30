# Writer Sync Cloudflare Worker

This Cloudflare Worker provides sync functionality for the writing app using Durable Objects.

## Setup

1. Install dependencies:
```bash
npm install
```

2. Configure Wrangler (if not already configured):
```bash
npx wrangler login
```

3. Deploy:
```bash
npm run deploy
```

## Development

Run locally:
```bash
npm run dev
```

## API Endpoints

### POST /sync
Sync a book with the server.

Request body:
```json
{
  "book_id": "uuid",
  "client_id": "uuid",
  "since_version": 10,
  "local_snapshot": "base64-encoded-snapshot"
}
```

Response:
```json
{
  "book_id": "uuid",
  "server_version": 15,
  "remote_snapshot": "base64-encoded-snapshot-or-null",
  "remote_updates": []
}
```

### GET /version/{book_id}
Get the current server version for a book.

Response:
```json
{
  "version": 15
}
```

## Architecture

- Each book has its own Durable Object instance (keyed by `book_id`)
- The Durable Object stores:
  - Latest CRDT snapshot
  - Version number
- Clients send their local snapshot and receive the remote snapshot if they're behind

