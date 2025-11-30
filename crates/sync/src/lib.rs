use domain::{BookDoc, BookId};
use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use base64::{engine::general_purpose, Engine as _};

/// Client for syncing books with a remote server
pub struct SyncClient {
    base_url: String,
    client: reqwest::Client,
}

#[derive(Debug, Serialize, Deserialize)]
struct SyncRequest {
    book_id: String,
    client_id: String,
    since_version: Option<u64>,
    local_snapshot: String, // base64 encoded
}

#[derive(Debug, Serialize, Deserialize)]
struct SyncResponse {
    book_id: String,
    server_version: u64,
    remote_snapshot: Option<String>, // base64 encoded, None if no updates
    remote_updates: Vec<String>, // base64 encoded updates (for future use)
}

impl SyncClient {
    /// Create a new sync client pointing to the given base URL
    pub fn new(base_url: String) -> Self {
        Self {
            base_url,
            client: reqwest::Client::new(),
        }
    }

    /// Sync a book with the remote server
    /// 
    /// This method:
    /// 1. Encodes the local BookDoc as a snapshot
    /// 2. Sends it to the server
    /// 3. Receives the remote snapshot (if any)
    /// 4. Merges the remote snapshot into the local BookDoc
    /// 
    /// Returns the server version after sync
    pub async fn sync_book(
        &self,
        book_id: BookId,
        client_id: &str,
        doc: &mut BookDoc,
        last_synced_version: Option<u64>,
    ) -> Result<u64> {
        // Encode local snapshot
        let local_snapshot = doc.encode_snapshot();
        let local_snapshot_b64 = general_purpose::STANDARD.encode(&local_snapshot);

        // Prepare request
        let request = SyncRequest {
            book_id: book_id.0.to_string(),
            client_id: client_id.to_string(),
            since_version: last_synced_version,
            local_snapshot: local_snapshot_b64,
        };

        // Send sync request
        let url = format!("{}/sync", self.base_url);
        tracing::info!("Syncing book {} to {}", book_id.0, url);
        
        let response = self.client
            .post(&url)
            .json(&request)
            .send()
            .await
            .context("Failed to send sync request")?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("Sync request failed with status {}: {}", status, text);
        }

        let sync_response: SyncResponse = response
            .json()
            .await
            .context("Failed to parse sync response")?;

        // Apply remote snapshot if provided
        if let Some(ref remote_snapshot_b64) = sync_response.remote_snapshot {
            let remote_snapshot = general_purpose::STANDARD.decode(remote_snapshot_b64)
                .context("Failed to decode remote snapshot")?;
            
            tracing::info!("Applying remote snapshot for book {}", book_id.0);
            doc.apply_snapshot(&remote_snapshot)
                .context("Failed to apply remote snapshot")?;
        }

        Ok(sync_response.server_version)
    }

    /// Get the current server version for a book (without syncing)
    pub async fn get_server_version(&self, book_id: BookId) -> Result<Option<u64>> {
        let url = format!("{}/version/{}", self.base_url, book_id.0);
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to get server version")?;

        if response.status() == 404 {
            return Ok(None); // Book doesn't exist on server yet
        }

        if !response.status().is_success() {
            let status = response.status();
            anyhow::bail!("Failed to get server version: status {}", status);
        }

        #[derive(Deserialize)]
        struct VersionResponse {
            version: u64,
        }

        let version_response: VersionResponse = response
            .json()
            .await
            .context("Failed to parse version response")?;

        Ok(Some(version_response.version))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::BookDoc;

    #[tokio::test]
    async fn test_sync_client_creation() {
        let client = SyncClient::new("http://localhost:8787".to_string());
        // Just verify it can be created
        assert_eq!(client.base_url, "http://localhost:8787");
    }

    #[test]
    fn test_base64_encoding() {
        let data = b"test snapshot data";
        let encoded = general_purpose::STANDARD.encode(data);
        let decoded = general_purpose::STANDARD.decode(&encoded).unwrap();
        assert_eq!(data, decoded.as_slice());
    }
}
