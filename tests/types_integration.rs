//! Integration tests for tRPC types
//!
//! These tests verify that the public API types work correctly for
//! serialization, deserialization, and error handling.

use serde_json::json;
use trpc_unix_client::{TrpcRequest, TrpcResponse, TrpcResponseError, TrpcError};

#[test]
fn test_request_roundtrip() {
    let request = TrpcRequest {
        id: 42,
        jsonrpc: "2.0".to_string(),
        method: "user.getById".to_string(),
        params: json!({"id": 123, "includeProfile": true}),
    };

    // Serialize to JSON
    let json_str = serde_json::to_string(&request).unwrap();

    // Verify JSON contains expected fields
    assert!(json_str.contains("\"id\":42"));
    assert!(json_str.contains("\"jsonrpc\":\"2.0\""));
    assert!(json_str.contains("\"method\":\"user.getById\""));
    assert!(json_str.contains("\"includeProfile\":true"));

    // Deserialize back
    let deserialized: TrpcRequest = serde_json::from_str(&json_str).unwrap();
    assert_eq!(deserialized.id, 42);
    assert_eq!(deserialized.jsonrpc, "2.0");
    assert_eq!(deserialized.method, "user.getById");
    assert_eq!(deserialized.params["id"], 123);
    assert_eq!(deserialized.params["includeProfile"], true);
}

#[test]
fn test_successful_response_roundtrip() {
    let response = TrpcResponse {
        id: 42,
        jsonrpc: "2.0".to_string(),
        result: Some(json!({
            "user": {
                "id": 123,
                "name": "Alice",
                "email": "alice@example.com"
            }
        })),
        error: None,
    };

    // Serialize to JSON
    let json_str = serde_json::to_string(&response).unwrap();

    // Verify JSON structure
    assert!(json_str.contains("\"id\":42"));
    assert!(json_str.contains("\"result\""));
    assert!(json_str.contains("\"Alice\""));
    assert!(!json_str.contains("\"error\""));

    // Deserialize back
    let deserialized: TrpcResponse = serde_json::from_str(&json_str).unwrap();
    assert_eq!(deserialized.id, 42);
    assert!(deserialized.result.is_some());
    assert!(deserialized.error.is_none());

    let result = deserialized.result.unwrap();
    assert_eq!(result["user"]["name"], "Alice");
    assert_eq!(result["user"]["id"], 123);
}

#[test]
fn test_error_response_roundtrip() {
    let response = TrpcResponse {
        id: 42,
        jsonrpc: "2.0".to_string(),
        result: None,
        error: Some(TrpcResponseError {
            code: -32600,
            message: "Invalid request".to_string(),
            data: Some(json!({"details": "Missing required field 'params'"})),
        }),
    };

    // Serialize to JSON
    let json_str = serde_json::to_string(&response).unwrap();

    // Verify JSON structure
    assert!(json_str.contains("\"id\":42"));
    assert!(json_str.contains("\"error\""));
    assert!(json_str.contains("-32600"));
    assert!(json_str.contains("Invalid request"));
    assert!(!json_str.contains("\"result\""));

    // Deserialize back
    let deserialized: TrpcResponse = serde_json::from_str(&json_str).unwrap();
    assert_eq!(deserialized.id, 42);
    assert!(deserialized.result.is_none());
    assert!(deserialized.error.is_some());

    let error = deserialized.error.unwrap();
    assert_eq!(error.code, -32600);
    assert_eq!(error.message, "Invalid request");
    assert!(error.data.is_some());
    assert_eq!(error.data.unwrap()["details"], "Missing required field 'params'");
}

#[test]
fn test_request_with_empty_params() {
    let request = TrpcRequest {
        id: 1,
        jsonrpc: "2.0".to_string(),
        method: "health.check".to_string(),
        params: json!({}),
    };

    let json_str = serde_json::to_string(&request).unwrap();
    let deserialized: TrpcRequest = serde_json::from_str(&json_str).unwrap();

    assert_eq!(deserialized.method, "health.check");
    assert!(deserialized.params.is_object());
    assert_eq!(deserialized.params.as_object().unwrap().len(), 0);
}

#[test]
fn test_request_with_null_params() {
    let request = TrpcRequest {
        id: 1,
        jsonrpc: "2.0".to_string(),
        method: "ping".to_string(),
        params: json!(null),
    };

    let json_str = serde_json::to_string(&request).unwrap();
    let deserialized: TrpcRequest = serde_json::from_str(&json_str).unwrap();

    assert!(deserialized.params.is_null());
}

#[test]
fn test_error_without_data() {
    let response = TrpcResponse {
        id: 1,
        jsonrpc: "2.0".to_string(),
        result: None,
        error: Some(TrpcResponseError {
            code: -32700,
            message: "Parse error".to_string(),
            data: None,
        }),
    };

    let json_str = serde_json::to_string(&response).unwrap();
    assert!(!json_str.contains("\"data\""));

    let deserialized: TrpcResponse = serde_json::from_str(&json_str).unwrap();
    let error = deserialized.error.unwrap();
    assert!(error.data.is_none());
}

#[test]
fn test_error_conversion_from_io() {
    let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "Socket not found");
    let trpc_error: TrpcError = io_error.into();

    match trpc_error {
        TrpcError::Io(e) => {
            assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
            assert!(e.to_string().contains("Socket not found"));
        }
        _ => panic!("Expected TrpcError::Io variant"),
    }
}

#[test]
fn test_error_conversion_from_json() {
    let json_result = serde_json::from_str::<TrpcRequest>("invalid json");
    assert!(json_result.is_err());

    let json_error = json_result.unwrap_err();
    let trpc_error: TrpcError = json_error.into();

    match trpc_error {
        TrpcError::Json(_) => {}
        _ => panic!("Expected TrpcError::Json variant"),
    }
}

#[test]
fn test_error_display_messages() {
    // IO error
    let io_err = TrpcError::Io(std::io::Error::new(
        std::io::ErrorKind::ConnectionRefused,
        "Connection refused"
    ));
    let display = format!("{}", io_err);
    assert!(display.contains("IO error"));
    assert!(display.contains("Connection refused"));

    // JSON error
    let json_err = TrpcError::Json(serde_json::from_str::<i32>("invalid").unwrap_err());
    let display = format!("{}", json_err);
    assert!(display.contains("JSON error"));

    // Protocol error
    let protocol_err = TrpcError::Protocol("Invalid frame format".to_string());
    let display = format!("{}", protocol_err);
    assert_eq!(display, "Protocol error: Invalid frame format");
}

#[test]
fn test_complex_nested_params() {
    let request = TrpcRequest {
        id: 1,
        jsonrpc: "2.0".to_string(),
        method: "data.query".to_string(),
        params: json!({
            "filters": {
                "status": ["active", "pending"],
                "created_after": "2024-01-01"
            },
            "pagination": {
                "page": 1,
                "limit": 50
            },
            "include": ["user", "metadata"]
        }),
    };

    let json_str = serde_json::to_string(&request).unwrap();
    let deserialized: TrpcRequest = serde_json::from_str(&json_str).unwrap();

    assert_eq!(deserialized.params["filters"]["status"][0], "active");
    assert_eq!(deserialized.params["pagination"]["limit"], 50);
    assert_eq!(deserialized.params["include"][1], "metadata");
}

#[test]
fn test_large_response_payload() {
    // Create a response with a large result
    let large_data: Vec<_> = (0..1000)
        .map(|i| json!({"id": i, "name": format!("User {}", i)}))
        .collect();

    let response = TrpcResponse {
        id: 1,
        jsonrpc: "2.0".to_string(),
        result: Some(json!(large_data)),
        error: None,
    };

    let json_str = serde_json::to_string(&response).unwrap();
    assert!(json_str.len() > 10_000); // Verify it's actually large

    let deserialized: TrpcResponse = serde_json::from_str(&json_str).unwrap();
    assert!(deserialized.result.is_some());

    let result = deserialized.result.unwrap();
    assert!(result.is_array());
    assert_eq!(result.as_array().unwrap().len(), 1000);
}

#[test]
fn test_jsonrpc_version_validation() {
    // While we don't enforce this at the type level, verify the convention
    let request = TrpcRequest {
        id: 1,
        jsonrpc: "2.0".to_string(),
        method: "test".to_string(),
        params: json!({}),
    };

    assert_eq!(request.jsonrpc, "2.0");

    let json_str = serde_json::to_string(&request).unwrap();
    assert!(json_str.contains("\"jsonrpc\":\"2.0\""));
}
