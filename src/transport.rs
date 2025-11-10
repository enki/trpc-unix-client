//! Generic length-prefixed message transport for Unix sockets
//!
//! Wire format: "00000042\n{...payload...}\n"
//! - 8-digit zero-padded length prefix
//! - Newline delimiter after length
//! - Payload (any string, not necessarily JSON)
//! - Trailing newline after payload
//!
//! This mirrors the TypeScript LengthPrefixedTransport implementation.

use crate::{Result, TrpcError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

/// Maximum message size (1MB)
const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

/// Length prefix size in bytes (8 ASCII digits)
const LENGTH_PREFIX_SIZE: usize = 8;

/// Generic length-prefixed message transport
///
/// Handles framing and buffering for message-based communication over
/// Unix domain sockets.
pub struct LengthPrefixedTransport {
    stream: UnixStream,
    buffer: Vec<u8>,
}

impl LengthPrefixedTransport {
    /// Create a new transport from an existing Unix stream
    pub fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            buffer: Vec::new(),
        }
    }

    /// Send a message with length prefix
    ///
    /// Format: "00000042\n{...payload...}\n"
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - Message exceeds MAX_MESSAGE_SIZE
    /// - Write to socket fails
    pub async fn send(&mut self, message: &str) -> Result<()> {
        if message.len() > MAX_MESSAGE_SIZE {
            return Err(TrpcError::Protocol(format!(
                "Message too large: {} bytes (max {})",
                message.len(),
                MAX_MESSAGE_SIZE
            )));
        }

        // Format: "00000042\n{...payload...}\n"
        let length = format!("{:08}", message.len());
        let frame = format!("{}\n{}\n", length, message);

        self.stream.write_all(frame.as_bytes()).await?;
        self.stream.flush().await?;

        Ok(())
    }

    /// Receive the next complete message
    ///
    /// Reads from socket and buffers data until a complete message is available.
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - Socket read fails
    /// - Invalid length prefix encountered
    /// - Message exceeds MAX_MESSAGE_SIZE
    /// - Missing trailing newline
    pub async fn receive(&mut self) -> Result<String> {
        loop {
            // Try to extract a message from the existing buffer
            if let Some(message) = self.extract_message()? {
                return Ok(message);
            }

            // Need more data - read from socket
            let mut read_buffer = vec![0u8; 4096];
            let n = self.stream.read(&mut read_buffer).await?;

            if n == 0 {
                // EOF - connection closed
                if self.buffer.is_empty() {
                    return Err(TrpcError::Protocol("Connection closed".to_string()));
                } else {
                    return Err(TrpcError::Protocol(
                        "Connection closed with incomplete message".to_string(),
                    ));
                }
            }

            self.buffer.extend_from_slice(&read_buffer[..n]);

            // Prevent buffer overflow
            if self.buffer.len() > MAX_MESSAGE_SIZE {
                return Err(TrpcError::Protocol(format!(
                    "Buffer overflow - message too large (buffer size: {})",
                    self.buffer.len()
                )));
            }
        }
    }

    /// Extract one complete message from buffer
    ///
    /// Returns None if buffer doesn't contain a complete message yet.
    fn extract_message(&mut self) -> Result<Option<String>> {
        // Need at least: 8 digits + '\n' = 9 bytes to parse length prefix
        if self.buffer.len() < LENGTH_PREFIX_SIZE + 1 {
            return Ok(None);
        }

        // Check that byte at position 8 is newline
        if self.buffer[LENGTH_PREFIX_SIZE] != b'\n' {
            // Look for next newline to skip invalid data
            if let Some(pos) = self.buffer.iter().position(|&b| b == b'\n') {
                // Skip to after the newline
                self.buffer.drain(..pos + 1);
                return Err(TrpcError::Protocol(
                    "Invalid length prefix: newline not at position 8".to_string(),
                ));
            }
            // No newline found yet, need more data
            return Ok(None);
        }

        // Parse length prefix (8 ASCII digits)
        let length_bytes = &self.buffer[..LENGTH_PREFIX_SIZE];
        let length_str = match std::str::from_utf8(length_bytes) {
            Ok(s) => s.to_string(),
            Err(_) => {
                // Skip the invalid length prefix
                self.buffer.drain(..LENGTH_PREFIX_SIZE + 1);
                return Err(TrpcError::Protocol(
                    "Invalid length prefix: not valid UTF-8".to_string(),
                ));
            }
        };

        let length = match length_str.parse::<usize>() {
            Ok(len) => len,
            Err(_) => {
                // Skip the invalid length prefix
                self.buffer.drain(..LENGTH_PREFIX_SIZE + 1);
                return Err(TrpcError::Protocol(format!(
                    "Invalid length prefix: not a valid number: {}",
                    length_str
                )));
            }
        };

        // Check if message would exceed size limit
        if length > MAX_MESSAGE_SIZE {
            self.buffer.clear();
            return Err(TrpcError::Protocol(format!(
                "Message too large: {} bytes (max {})",
                length, MAX_MESSAGE_SIZE
            )));
        }

        // Calculate positions
        let message_start = LENGTH_PREFIX_SIZE + 1; // After "00000042\n"
        let message_end = message_start + length;
        let frame_end = message_end + 1; // Include trailing '\n'

        // Check if we have the complete message
        if self.buffer.len() < frame_end {
            return Ok(None); // Need more data
        }

        // Verify trailing newline
        if self.buffer[message_end] != b'\n' {
            // Skip to after the expected message end
            self.buffer.drain(..message_end);
            return Err(TrpcError::Protocol(
                "Missing trailing newline after message".to_string(),
            ));
        }

        // Extract message
        let message_bytes = &self.buffer[message_start..message_end];
        let message = match std::str::from_utf8(message_bytes) {
            Ok(s) => s.to_string(),
            Err(_) => {
                self.buffer.drain(..frame_end);
                return Err(TrpcError::Protocol(
                    "Message payload is not valid UTF-8".to_string(),
                ));
            }
        };

        // Remove processed frame from buffer
        self.buffer.drain(..frame_end);

        Ok(Some(message))
    }

    /// Close the transport
    pub async fn close(mut self) -> Result<()> {
        self.stream.shutdown().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Helper struct for testing that exposes buffer manipulation
    struct TestTransport {
        buffer: Vec<u8>,
    }

    impl TestTransport {
        fn with_data(data: &[u8]) -> Self {
            Self {
                buffer: data.to_vec(),
            }
        }

        // Mirror the extract_message logic for testing
        fn extract_message(&mut self) -> Result<Option<String>> {
            // Need at least: 8 digits + '\n' = 9 bytes to parse length
            if self.buffer.len() < LENGTH_PREFIX_SIZE + 1 {
                return Ok(None);
            }

            if self.buffer[LENGTH_PREFIX_SIZE] != b'\n' {
                if let Some(pos) = self.buffer.iter().position(|&b| b == b'\n') {
                    self.buffer.drain(..pos + 1);
                    return Err(TrpcError::Protocol(
                        "Invalid length prefix: newline not at position 8".to_string(),
                    ));
                }
                return Ok(None);
            }

            let length_bytes = &self.buffer[..LENGTH_PREFIX_SIZE];
            let length_str = match std::str::from_utf8(length_bytes) {
                Ok(s) => s.to_string(),
                Err(_) => {
                    self.buffer.drain(..LENGTH_PREFIX_SIZE + 1);
                    return Err(TrpcError::Protocol(
                        "Invalid length prefix: not valid UTF-8".to_string(),
                    ));
                }
            };

            let length = match length_str.parse::<usize>() {
                Ok(len) => len,
                Err(_) => {
                    self.buffer.drain(..LENGTH_PREFIX_SIZE + 1);
                    return Err(TrpcError::Protocol(format!(
                        "Invalid length prefix: not a valid number: {}",
                        length_str
                    )));
                }
            };

            // Check if message would exceed size limit (do this BEFORE checking buffer length)
            if length > MAX_MESSAGE_SIZE {
                self.buffer.clear();
                return Err(TrpcError::Protocol(format!(
                    "Message too large: {} bytes (max {})",
                    length, MAX_MESSAGE_SIZE
                )));
            }

            let message_start = LENGTH_PREFIX_SIZE + 1;
            let message_end = message_start + length;
            let frame_end = message_end + 1;

            // Now check if we have enough data in buffer
            if self.buffer.len() < frame_end {
                return Ok(None);
            }

            if self.buffer[message_end] != b'\n' {
                self.buffer.drain(..message_end);
                return Err(TrpcError::Protocol(
                    "Missing trailing newline after message".to_string(),
                ));
            }

            let message_bytes = &self.buffer[message_start..message_end];
            let message = match std::str::from_utf8(message_bytes) {
                Ok(s) => s.to_string(),
                Err(_) => {
                    self.buffer.drain(..frame_end);
                    return Err(TrpcError::Protocol(
                        "Message payload is not valid UTF-8".to_string(),
                    ));
                }
            };

            self.buffer.drain(..frame_end);
            Ok(Some(message))
        }
    }

    #[test]
    fn test_extract_message_complete() {
        let mut transport = TestTransport::with_data(b"00000005\nhello\n");

        let result = transport.extract_message().unwrap();
        assert_eq!(result, Some("hello".to_string()));
        assert_eq!(transport.buffer.len(), 0);
    }

    #[test]
    fn test_extract_message_incomplete() {
        let mut transport = TestTransport::with_data(b"00000005\nhel");

        let result = transport.extract_message().unwrap();
        assert_eq!(result, None);
        assert_eq!(transport.buffer.len(), 12); // Data still in buffer
    }

    #[test]
    fn test_extract_message_multiple() {
        let mut transport = TestTransport::with_data(b"00000005\nhello\n00000005\nworld\n");

        // Extract first message
        let result1 = transport.extract_message().unwrap();
        assert_eq!(result1, Some("hello".to_string()));

        // Extract second message
        let result2 = transport.extract_message().unwrap();
        assert_eq!(result2, Some("world".to_string()));

        assert_eq!(transport.buffer.len(), 0);
    }

    #[test]
    fn test_invalid_length_prefix() {
        let mut transport = TestTransport::with_data(b"abcdefgh\nhello\n");

        let result = transport.extract_message();
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), TrpcError::Protocol(_)));
    }

    #[test]
    fn test_missing_trailing_newline() {
        let mut transport = TestTransport::with_data(b"00000005\nhelloX");

        let result = transport.extract_message();
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), TrpcError::Protocol(_)));
    }

    #[test]
    fn test_message_too_large() {
        // Length exceeds MAX_MESSAGE_SIZE
        // When we see a length that's too large, we should immediately reject it
        let large_size = MAX_MESSAGE_SIZE + 1;
        let length_prefix = format!("{:08}\n", large_size);
        let mut transport = TestTransport::with_data(length_prefix.as_bytes());

        let result = transport.extract_message();
        assert!(result.is_err(), "Expected error for message too large");
        let err = result.unwrap_err();
        assert!(matches!(err, TrpcError::Protocol(_)));
        // Verify error message contains size information
        if let TrpcError::Protocol(msg) = err {
            assert!(msg.contains("too large"), "Error message should mention size: {}", msg);
        }
    }

    #[test]
    fn test_length_prefix_parsing() {
        // Test with exact 16-byte payload
        let payload = "0123456789ABCDEF"; // 16 bytes
        let frame = format!("{:08}\n{}\n", payload.len(), payload);
        let mut transport = TestTransport::with_data(frame.as_bytes());
        let result = transport.extract_message().unwrap();
        assert_eq!(result, Some(payload.to_string()));

        // Test with JSON payload
        let json = r#"{"test":true}"#;
        let frame = format!("{:08}\n{}\n", json.len(), json);
        let mut transport = TestTransport::with_data(frame.as_bytes());
        let result = transport.extract_message().unwrap();
        assert_eq!(result, Some(json.to_string()));
    }
}
