/**
 * Cloudflare Worker for syncing writing app books
 * 
 * This worker provides a /sync endpoint that:
 * - Accepts book snapshots from clients
 * - Stores them in Durable Objects
 * - Returns remote snapshots to clients
 */

export interface Env {
  BOOK_SYNC: DurableObjectNamespace<BookSyncDO>;
}

/**
 * Durable Object for managing book sync state
 */
export class BookSyncDO implements DurableObject {
  private state: DurableObjectState;
  private env: Env;
  private snapshot: Uint8Array | null = null;
  private version: number = 0;

  constructor(state: DurableObjectState, env: Env) {
    this.state = state;
    this.env = env;
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === "POST" && url.pathname === "/sync") {
      return this.handleSync(request);
    } else if (request.method === "GET" && url.pathname === "/version") {
      return this.handleGetVersion();
    } else {
      return new Response("Not Found", { status: 404 });
    }
  }

  private async handleSync(request: Request): Promise<Response> {
    try {
      const body = await request.json<{
        book_id: string;
        client_id: string;
        since_version?: number;
        local_snapshot: string; // base64
      }>();

      // Decode the incoming snapshot
      const localSnapshot = this.base64ToUint8Array(body.local_snapshot);

      // For now, we use a simple merge strategy:
      // - If we have no snapshot, store the incoming one
      // - If we have a snapshot, merge it with the incoming one
      //   (In a real implementation, we'd use CRDT merge logic)
      
      if (this.snapshot === null) {
        // First sync: store the incoming snapshot
        this.snapshot = localSnapshot;
        this.version = 1;
      } else {
        // Merge snapshots (simplified: just use the newer one for now)
        // In a real implementation, we'd properly merge CRDTs
        // For milestone 4, we'll use a simple "last write wins" approach
        // but store both and let the client merge
        this.snapshot = localSnapshot;
        this.version += 1;
      }

      // Prepare response
      const response: {
        book_id: string;
        server_version: number;
        remote_snapshot: string | null; // base64
        remote_updates: string[];
      } = {
        book_id: body.book_id,
        server_version: this.version,
        remote_snapshot: this.snapshot ? this.uint8ArrayToBase64(this.snapshot) : null,
        remote_updates: [],
      };

      // If client is behind, send them the remote snapshot
      if (body.since_version === undefined || body.since_version < this.version) {
        // Client needs the remote snapshot
        response.remote_snapshot = this.snapshot
          ? this.uint8ArrayToBase64(this.snapshot)
          : null;
      } else {
        // Client is up to date
        response.remote_snapshot = null;
      }

      return new Response(JSON.stringify(response), {
        headers: { "Content-Type": "application/json" },
      });
    } catch (error) {
      console.error("Sync error:", error);
      return new Response(
        JSON.stringify({ error: "Failed to process sync request" }),
        { status: 500, headers: { "Content-Type": "application/json" } }
      );
    }
  }

  private async handleGetVersion(): Promise<Response> {
    return new Response(
      JSON.stringify({ version: this.version }),
      { headers: { "Content-Type": "application/json" } }
    );
  }

  private base64ToUint8Array(base64: string): Uint8Array {
    const binaryString = atob(base64);
    const bytes = new Uint8Array(binaryString.length);
    for (let i = 0; i < binaryString.length; i++) {
      bytes[i] = binaryString.charCodeAt(i);
    }
    return bytes;
  }

  private uint8ArrayToBase64(bytes: Uint8Array): string {
    let binary = "";
    for (let i = 0; i < bytes.length; i++) {
      binary += String.fromCharCode(bytes[i]);
    }
    return btoa(binary);
  }
}

/**
 * Main worker entry point
 */
export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    // Route to Durable Object based on book_id
    if (url.pathname.startsWith("/sync")) {
      // Extract book_id from query parameter or request body
      let bookId: string;
      
      if (request.method === "POST") {
        // For POST, we'll get book_id from the body
        // But we need to peek at it first to route to the right DO
        const body = await request.clone().json<{ book_id: string }>();
        bookId = body.book_id;
      } else {
        // For GET, use query parameter
        bookId = url.searchParams.get("book_id") || "default";
      }

      // Get or create the Durable Object for this book
      const id = env.BOOK_SYNC.idFromName(bookId);
      const stub = env.BOOK_SYNC.get(id);
      
      // Forward the request to the Durable Object
      return stub.fetch(request);
    } else if (url.pathname.startsWith("/version/")) {
      // GET /version/{book_id}
      const bookId = url.pathname.split("/version/")[1] || "default";
      const id = env.BOOK_SYNC.idFromName(bookId);
      const stub = env.BOOK_SYNC.get(id);
      
      // Create a new request to the DO
      const doUrl = new URL(request.url);
      doUrl.pathname = "/version";
      return stub.fetch(new Request(doUrl, request));
    } else {
      return new Response("Not Found", { status: 404 });
    }
  },
};

