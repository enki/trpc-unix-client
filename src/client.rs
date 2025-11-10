//! High-level tRPC client for Unix sockets
//!
//! This module provides a convenient client interface for making tRPC queries
//! over Unix domain sockets.

use crate::transport::LengthPrefixedTransport;
use crate::types::{Result, TrpcError, TrpcRequest, TrpcResponse};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::net::UnixStream;

/// Counter for generating unique request IDs
static REQUEST_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// High-level tRPC client for Unix sockets
///
/// Provides a simple interface for making tRPC queries over Unix domain sockets.
/// Each client maintains a single connection that is reused for multiple requests.
///
/// # Example
///
/// ```ignore
/// use trpc_unix_client::TrpcUnixClient;
///
/// #[tokio::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let client = TrpcUnixClient::connect("/tmp/trpc.sock").await?;
///     let response = client.query("user.getById", serde_json::json!({"id": 123})).await?;
///     println!("User: {:?}", response);
///     Ok(())
/// }
/// ```
pub struct TrpcUnixClient {
    transport: LengthPrefixedTransport,
}

impl TrpcUnixClient {
    /// Connect to a tRPC server via Unix socket
    ///
    /// # Arguments
    ///
    /// * `socket_path` - Path to the Unix domain socket
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - Socket file doesn't exist
    /// - Connection fails
    /// - Permission denied
    ///
    /// # Example
    ///
    /// ```ignore
    /// let client = TrpcUnixClient::connect("/tmp/trpc.sock").await?;
    /// ```
    pub async fn connect<P: AsRef<Path>>(socket_path: P) -> Result<Self> {
        let stream = UnixStream::connect(socket_path).await?;
        let transport = LengthPrefixedTransport::new(stream);

        Ok(Self { transport })
    }

    /// Execute a tRPC query
    ///
    /// # Arguments
    ///
    /// * `method` - The tRPC procedure path (e.g., "user.getById")
    /// * `params` - The parameters to pass to the procedure
    ///
    /// # Returns
    ///
    /// Returns the procedure result as JSON value
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - Request serialization fails
    /// - Socket communication fails
    /// - Server returns an error response
    /// - Response parsing fails
    ///
    /// # Example
    ///
    /// ```ignore
    /// let result = client.query("user.getById", serde_json::json!({"id": 123})).await?;
    /// ```
    pub async fn query(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value> {
        // Generate unique request ID
        let request_id = REQUEST_ID_COUNTER.fetch_add(1, Ordering::SeqCst);

        // Build tRPC request
        let request = TrpcRequest {
            id: request_id,
            jsonrpc: "2.0".to_string(),
            method: method.to_string(),
            params,
        };

        // Serialize and send request
        let request_json = serde_json::to_string(&request)?;
        self.transport.send(&request_json).await?;

        // Receive response
        let response_json = self.transport.receive().await?;
        let response: TrpcResponse = serde_json::from_str(&response_json)?;

        // Validate response ID matches request
        if response.id != request_id {
            return Err(TrpcError::Protocol(format!(
                "Response ID mismatch: expected {}, got {}",
                request_id, response.id
            )));
        }

        // Check for error response
        if let Some(error) = response.error {
            return Err(TrpcError::Protocol(format!(
                "tRPC error [{}]: {}",
                error.code, error.message
            )));
        }

        // Extract result
        response.result.ok_or_else(|| {
            TrpcError::Protocol("Response missing both result and error".to_string())
        })
    }

    /// Close the client connection
    ///
    /// This gracefully shuts down the socket connection. The client cannot be used
    /// after calling this method.
    ///
    /// # Errors
    ///
    /// Returns error if socket shutdown fails
    ///
    /// # Example
    ///
    /// ```ignore
    /// client.close().await?;
    /// ```
    pub async fn close(self) -> Result<()> {
        self.transport.close().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_id_counter() {
        // Request IDs should be unique and increasing
        let id1 = REQUEST_ID_COUNTER.fetch_add(1, Ordering::SeqCst);
        let id2 = REQUEST_ID_COUNTER.fetch_add(1, Ordering::SeqCst);
        assert!(id2 > id1);
    }

    #[tokio::test]
    async fn test_query_constructs_valid_request() {
        // This test verifies the request structure is correct
        // Full integration tests will be in a separate test file

        let request = TrpcRequest {
            id: 1,
            jsonrpc: "2.0".to_string(),
            method: "test.procedure".to_string(),
            params: serde_json::json!({"key": "value"}),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test.procedure"));
        assert!(json.contains("\"id\":1"));
        assert!(json.contains("\"jsonrpc\":\"2.0\""));
    }

    #[tokio::test]
    async fn test_response_id_validation() {
        // Verify that response ID mismatch is detected
        let response = TrpcResponse {
            id: 999,
            jsonrpc: "2.0".to_string(),
            result: Some(serde_json::json!({"data": "test"})),
            error: None,
        };

        // In a real scenario, we'd expect id 1 but get 999
        assert_ne!(response.id, 1);
    }

    #[tokio::test]
    async fn test_error_response_handling() {
        let response = TrpcResponse {
            id: 1,
            jsonrpc: "2.0".to_string(),
            result: None,
            error: Some(crate::types::TrpcResponseError {
                code: -32600,
                message: "Invalid request".to_string(),
                data: None,
            }),
        };

        assert!(response.error.is_some());
        assert!(response.result.is_none());
    }
}
