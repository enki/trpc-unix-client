//! Rust client for tRPC over Unix domain sockets
//!
//! This crate provides a client implementation for communicating with tRPC servers
//! via Unix domain sockets. It mirrors the functionality of the TypeScript
//! `@enki/trpc-unix-transport` package.
//!
//! # Overview
//!
//! The crate provides:
//! - Unix socket connection handling
//! - Length-prefixed message framing
//! - tRPC request/response serialization
//! - Async API using tokio
//!
//! # Example
//!
//! ```ignore
//! use trpc_unix_client::TrpcUnixClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let client = TrpcUnixClient::connect("/tmp/trpc.sock").await?;
//!     let response = client.query("procedure.name", serde_json::json!({})).await?;
//!     println!("Response: {:?}", response);
//!     Ok(())
//! }
//! ```

mod client;
mod transport;
mod types;

// Re-export types for convenient access
pub use client::TrpcUnixClient;
pub use transport::LengthPrefixedTransport;
pub use types::{Result, TrpcError, TrpcRequest, TrpcResponse, TrpcResponseError};
