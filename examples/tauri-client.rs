//! Example: Using trpc-unix-client in a Tauri application
//!
//! This example demonstrates how to integrate the Rust tRPC client
//! with a Tauri desktop application. The Rust backend can communicate
//! with a Node.js tRPC server via Unix domain sockets.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────┐
//! │           Tauri Application             │
//! │                                         │
//! │  ┌─────────────┐      ┌──────────────┐ │
//! │  │   Frontend  │      │  Rust Backend│ │
//! │  │  (Web UI)   │─────▶│  (this code) │ │
//! │  └─────────────┘      └──────┬───────┘ │
//! │                               │         │
//! └───────────────────────────────┼─────────┘
//!                                 │
//!                                 │ Unix Socket
//!                                 │ /tmp/my-app.sock
//!                                 ▼
//!                   ┌─────────────────────────┐
//!                   │   tRPC Server (Node.js) │
//!                   │   (@enki/trpc-unix)     │
//!                   └─────────────────────────┘
//! ```
//!
//! ## Usage
//!
//! Run the server first (from packages/trpc-unix-transport):
//! ```bash
//! pnpm tsx examples/basic-server.ts
//! ```
//!
//! Then run this example:
//! ```bash
//! cargo run --example tauri-client
//! ```

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::net::UnixStream;
use trpc_unix_client::{LengthPrefixedTransport, TrpcRequest, TrpcResponse};

// Example request/response types matching the tRPC schema
#[derive(Debug, Serialize)]
#[allow(dead_code)]
struct HelloInput {
    name: String,
}

#[derive(Debug, Deserialize)]
struct HelloOutput {
    greeting: String,
}

/// Send a tRPC query request
async fn send_query(
    transport: &mut LengthPrefixedTransport,
    id: u64,
    path: &str,
    input: serde_json::Value,
) -> Result<TrpcResponse, Box<dyn std::error::Error>> {
    // Create tRPC request
    let request = TrpcRequest {
        id,
        jsonrpc: "2.0".to_string(),
        method: "query".to_string(),
        params: json!({
            "path": path,
            "input": input,
        }),
    };

    // Serialize and send
    let request_json = serde_json::to_string(&request)?;
    transport.send(&request_json).await?;

    // Receive and parse response
    let response_json = transport.receive().await?;
    let response: TrpcResponse = serde_json::from_str(&response_json)?;

    Ok(response)
}

/// Example Tauri command that calls the tRPC server
///
/// In a real Tauri app, this would be invoked from the frontend:
/// ```typescript
/// import { invoke } from '@tauri-apps/api/core';
///
/// const greeting = await invoke('greet', { name: 'Alice' });
/// console.log(greeting); // "Hello, Alice!"
/// ```
///
/// NOTE: This function requires the `tauri` dependency. Uncomment #[tauri::command]
/// and add `tauri = "2.0"` to Cargo.toml to use this in a real Tauri app.
// #[tauri::command]
#[allow(dead_code)]
async fn greet(name: String) -> Result<String, String> {
    // Connect to Unix socket
    let socket_path = "/tmp/trpc-demo.sock";
    let stream = UnixStream::connect(socket_path)
        .await
        .map_err(|e| format!("Failed to connect to {}: {}", socket_path, e))?;

    let mut transport = LengthPrefixedTransport::new(stream);

    // Send query to tRPC server
    let input = json!({ "name": name });
    let response = send_query(&mut transport, 1, "hello", input)
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    // Extract greeting from response
    let result = response.result.ok_or("No result in response")?;
    let hello: HelloOutput = serde_json::from_value(result)
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    Ok(hello.greeting)
}

/// Example of a more complex query with error handling
///
/// NOTE: This function requires the `tauri` dependency. Uncomment #[tauri::command]
/// and add `tauri = "2.0"` to Cargo.toml to use this in a real Tauri app.
// #[tauri::command]
#[allow(dead_code)]
async fn get_user(user_id: i32) -> Result<serde_json::Value, String> {
    let socket_path = "/tmp/trpc-demo.sock";
    let stream = UnixStream::connect(socket_path)
        .await
        .map_err(|e| format!("Failed to connect: {}", e))?;

    let mut transport = LengthPrefixedTransport::new(stream);

    let input = json!({ "id": user_id });
    let response = send_query(&mut transport, 2, "getUser", input)
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    // Handle tRPC errors
    if let Some(error) = response.error {
        return Err(format!("tRPC error: {} (code: {})", error.message, error.code));
    }

    response
        .result
        .ok_or_else(|| "No result in response".to_string())
}

/// Standalone example (not using Tauri, just demonstrating the client)
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to tRPC server at /tmp/trpc-demo.sock");

    // Connect to Unix socket
    let stream = UnixStream::connect("/tmp/trpc-demo.sock").await?;
    let mut transport = LengthPrefixedTransport::new(stream);

    // Send a query
    println!("\nSending query: hello.query({{ name: 'World' }})");
    let response = send_query(&mut transport, 1, "hello", json!({ "name": "World" })).await?;

    // Print response
    if let Some(result) = response.result {
        let hello: HelloOutput = serde_json::from_value(result)?;
        println!("Response: {}", hello.greeting);
    } else if let Some(error) = response.error {
        println!("Error: {} (code: {})", error.message, error.code);
    }

    // Close connection
    transport.close().await?;

    println!("\n✓ Example complete");
    println!("\nTo use in a Tauri app:");
    println!("1. Add tauri to Cargo.toml:");
    println!("   [dependencies]");
    println!("   tauri = \"2.0\"");
    println!("\n2. Add the tauri command to your main.rs:");
    println!("   tauri::Builder::default()");
    println!("       .invoke_handler(tauri::generate_handler![greet, get_user])");
    println!("       .run(tauri::generate_context!())");
    println!("\n3. Call from frontend:");
    println!("   import {{{{ invoke }}}} from '@tauri-apps/api/core';");
    println!("   const greeting = await invoke('greet', {{{{ name: 'Alice' }}}});");

    Ok(())
}
