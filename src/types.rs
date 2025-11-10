//! tRPC request and response types
//!
//! This module defines the data structures used for communication with tRPC servers
//! over Unix domain sockets. The types mirror the JSON-RPC 2.0 specification with
//! tRPC-specific extensions.

use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt;

/// Error types for tRPC Unix client operations
#[derive(Debug)]
pub enum TrpcError {
    /// IO error during socket operations
    Io(std::io::Error),
    /// JSON serialization/deserialization error
    Json(serde_json::Error),
    /// Protocol error (invalid message format)
    Protocol(String),
}

impl fmt::Display for TrpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrpcError::Io(e) => write!(f, "IO error: {}", e),
            TrpcError::Json(e) => write!(f, "JSON error: {}", e),
            TrpcError::Protocol(msg) => write!(f, "Protocol error: {}", msg),
        }
    }
}

impl Error for TrpcError {}

impl From<std::io::Error> for TrpcError {
    fn from(err: std::io::Error) -> Self {
        TrpcError::Io(err)
    }
}

impl From<serde_json::Error> for TrpcError {
    fn from(err: serde_json::Error) -> Self {
        TrpcError::Json(err)
    }
}

/// Result type for tRPC operations
pub type Result<T> = std::result::Result<T, TrpcError>;

/// tRPC request structure
///
/// This structure represents a tRPC query or mutation request following the
/// JSON-RPC 2.0 specification.
///
/// # Fields
///
/// - `id`: Unique request identifier for correlating responses
/// - `jsonrpc`: JSON-RPC version (always "2.0")
/// - `method`: tRPC procedure path (e.g., "user.getById")
/// - `params`: Request parameters as arbitrary JSON
///
/// # Example
///
/// ```
/// use trpc_unix_client::TrpcRequest;
/// use serde_json::json;
///
/// let request = TrpcRequest {
///     id: 1,
///     jsonrpc: "2.0".to_string(),
///     method: "user.getById".to_string(),
///     params: json!({"id": 123}),
/// };
/// ```
#[derive(Debug, Serialize, Deserialize)]
pub struct TrpcRequest {
    /// Request ID for correlating responses
    pub id: u64,
    /// JSON-RPC version (always "2.0")
    pub jsonrpc: String,
    /// tRPC procedure path
    pub method: String,
    /// Request parameters
    pub params: serde_json::Value,
}

/// tRPC response structure
///
/// This structure represents a tRPC response following the JSON-RPC 2.0 specification.
/// Either `result` or `error` will be present, but not both.
///
/// # Fields
///
/// - `id`: Request ID this response corresponds to
/// - `jsonrpc`: JSON-RPC version (always "2.0")
/// - `result`: Response result (if successful)
/// - `error`: Response error (if failed)
///
/// # Example
///
/// ```
/// use trpc_unix_client::TrpcResponse;
/// use serde_json::json;
///
/// let response = TrpcResponse {
///     id: 1,
///     jsonrpc: "2.0".to_string(),
///     result: Some(json!({"name": "Alice"})),
///     error: None,
/// };
/// ```
#[derive(Debug, Serialize, Deserialize)]
pub struct TrpcResponse {
    /// Request ID this response corresponds to
    pub id: u64,
    /// JSON-RPC version (always "2.0")
    pub jsonrpc: String,
    /// Response result (if successful)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    /// Response error (if failed)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<TrpcResponseError>,
}

/// tRPC error response structure
///
/// This structure represents an error in a tRPC response following the
/// JSON-RPC 2.0 error object specification.
///
/// # Fields
///
/// - `code`: Error code (e.g., -32600 for invalid request)
/// - `message`: Human-readable error message
/// - `data`: Additional error data (optional)
///
/// # Example
///
/// ```
/// use trpc_unix_client::TrpcResponseError;
/// use serde_json::json;
///
/// let error = TrpcResponseError {
///     code: -32600,
///     message: "Invalid request".to_string(),
///     data: Some(json!({"details": "Missing required field"})),
/// };
/// ```
#[derive(Debug, Serialize, Deserialize)]
pub struct TrpcResponseError {
    /// Error code
    pub code: i32,
    /// Error message
    pub message: String,
    /// Additional error data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_serialization() {
        let request = TrpcRequest {
            id: 1,
            jsonrpc: "2.0".to_string(),
            method: "test.procedure".to_string(),
            params: serde_json::json!({"key": "value"}),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test.procedure"));
        assert!(json.contains("\"id\":1"));
    }

    #[test]
    fn test_response_deserialization() {
        let json = r#"{"id":1,"jsonrpc":"2.0","result":{"success":true}}"#;
        let response: TrpcResponse = serde_json::from_str(json).unwrap();

        assert_eq!(response.id, 1);
        assert_eq!(response.jsonrpc, "2.0");
        assert!(response.result.is_some());
        assert!(response.error.is_none());
    }

    #[test]
    fn test_error_response_deserialization() {
        let json = r#"{"id":1,"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid request"}}"#;
        let response: TrpcResponse = serde_json::from_str(json).unwrap();

        assert_eq!(response.id, 1);
        assert!(response.result.is_none());
        assert!(response.error.is_some());

        let error = response.error.unwrap();
        assert_eq!(error.code, -32600);
        assert_eq!(error.message, "Invalid request");
    }

    #[test]
    fn test_error_display() {
        let io_error = TrpcError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "file not found",
        ));
        assert!(io_error.to_string().contains("IO error"));

        let json_error = TrpcError::Json(serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid json",
        )));
        assert!(json_error.to_string().contains("JSON error"));

        let protocol_error = TrpcError::Protocol("Invalid frame".to_string());
        assert_eq!(protocol_error.to_string(), "Protocol error: Invalid frame");
    }

    #[test]
    fn test_error_from_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "test");
        let trpc_err: TrpcError = io_err.into();
        assert!(matches!(trpc_err, TrpcError::Io(_)));
    }

    #[test]
    fn test_error_from_json() {
        let json_err = serde_json::from_str::<TrpcRequest>("invalid json").unwrap_err();
        let trpc_err: TrpcError = json_err.into();
        assert!(matches!(trpc_err, TrpcError::Json(_)));
    }
}
