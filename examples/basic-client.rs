//! Basic example: Simple tRPC client usage
//!
//! This example demonstrates the core functionality of the trpc-unix-client:
//! - Connecting to a Unix socket
//! - Sending tRPC queries
//! - Handling responses
//! - Error handling
//!
//! ## Running the Example
//!
//! Start the server first (from packages/trpc-unix-transport):
//! ```bash
//! pnpm tsx examples/basic-server.ts
//! ```
//!
//! Then run this client:
//! ```bash
//! cargo run --example basic-client
//! ```

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::net::UnixStream;
use trpc_unix_client::{LengthPrefixedTransport, TrpcRequest, TrpcResponse};

#[derive(Debug, Serialize)]
#[allow(dead_code)]
struct HelloInput {
    name: String,
}

#[derive(Debug, Deserialize)]
struct HelloOutput {
    greeting: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("tRPC Unix Client Example\n");

    // Connect to the Unix socket
    let socket_path = "/tmp/trpc-demo.sock";
    println!("Connecting to {}...", socket_path);

    let stream = UnixStream::connect(socket_path).await?;
    let mut transport = LengthPrefixedTransport::new(stream);

    println!("✓ Connected\n");

    // Create a tRPC request
    let request = TrpcRequest {
        id: 1,
        jsonrpc: "2.0".to_string(),
        method: "query".to_string(),
        params: json!({
            "path": "hello",
            "input": {
                "name": "World"
            }
        }),
    };

    // Serialize and send the request
    println!("Sending request:");
    println!("  Procedure: hello");
    println!("  Input: {{ name: \"World\" }}\n");

    let request_json = serde_json::to_string(&request)?;
    transport.send(&request_json).await?;

    // Receive and parse the response
    let response_json = transport.receive().await?;
    let response: TrpcResponse = serde_json::from_str(&response_json)?;

    println!("Received response:");
    if let Some(result) = response.result {
        let hello: HelloOutput = serde_json::from_value(result)?;
        println!("  ✓ Success: {}", hello.greeting);
    } else if let Some(error) = response.error {
        println!("  ✗ Error: {} (code: {})", error.message, error.code);
    }

    // Close the connection
    transport.close().await?;

    println!("\n✓ Example complete");

    Ok(())
}
