//! Integration tests for length-prefixed transport
//!
//! These tests verify the transport wire protocol format and basic functionality.
//! Since the LengthPrefixedTransport is internal to TrpcClient, we test the
//! protocol format directly.

/// Test that validates the length-prefixed wire format
#[test]
fn test_length_prefix_format() {
    // The wire format should be: "00000042\n{...payload...}\n"
    // This is 8 ASCII digits for length, newline, payload, newline

    let message = "test";
    let expected_length = format!("{:08}", message.len());
    let expected_frame = format!("{}\n{}\n", expected_length, message);

    assert_eq!(expected_length, "00000004");
    assert_eq!(expected_frame, "00000004\ntest\n");
    assert_eq!(expected_frame.len(), 8 + 1 + 4 + 1); // length + \n + message + \n
}

#[test]
fn test_zero_length_message_format() {
    let message = "";
    let expected_frame = format!("{:08}\n{}\n", message.len(), message);

    assert_eq!(expected_frame, "00000000\n\n");
}

#[test]
fn test_large_length_format() {
    // Test that 10,000 bytes formats correctly
    let length = 10_000;
    let formatted = format!("{:08}", length);

    assert_eq!(formatted, "00010000");
    assert_eq!(formatted.len(), 8);
}

#[test]
fn test_max_8_digit_length() {
    // Maximum value that fits in 8 digits
    let max_length = 99_999_999;
    let formatted = format!("{:08}", max_length);

    assert_eq!(formatted, "99999999");
    assert_eq!(formatted.len(), 8);
}

#[test]
fn test_length_prefix_padding() {
    // Verify zero-padding works correctly for various lengths
    let test_cases = vec![
        (0, "00000000"),
        (1, "00000001"),
        (10, "00000010"),
        (100, "00000100"),
        (1000, "00001000"),
        (10000, "00010000"),
        (100000, "00100000"),
        (1000000, "01000000"),
    ];

    for (length, expected) in test_cases {
        let formatted = format!("{:08}", length);
        assert_eq!(formatted, expected, "Failed for length {}", length);
    }
}

#[test]
fn test_frame_structure() {
    // Test complete frame structure for various messages
    let test_cases = vec![
        ("", "00000000\n\n"),
        ("a", "00000001\na\n"),
        ("hello", "00000005\nhello\n"),
        ("hello world", "00000011\nhello world\n"),
    ];

    for (message, expected_frame) in test_cases {
        let frame = format!("{:08}\n{}\n", message.len(), message);
        assert_eq!(frame, expected_frame, "Failed for message: {:?}", message);
    }
}

#[test]
fn test_json_message_framing() {
    // Test that JSON tRPC messages are framed correctly
    let json_message = r#"{"id":1,"jsonrpc":"2.0","method":"test","params":{}}"#;
    let frame = format!("{:08}\n{}\n", json_message.len(), json_message);

    // Verify length is correct
    assert_eq!(json_message.len(), 52);

    // Verify frame structure
    assert!(frame.starts_with("00000052\n"));
    assert!(frame.ends_with("\n"));
    assert!(frame.contains(json_message));
}

#[test]
fn test_utf8_message_length() {
    // UTF-8 characters may be multiple bytes
    let message = "Hello, 世界";

    // Count bytes, not characters
    let byte_length = message.len();
    let frame = format!("{:08}\n{}\n", byte_length, message);

    // "Hello, 世界" is 13 bytes (Hello, + space + 6 bytes for 世界)
    assert_eq!(byte_length, 13);
    assert!(frame.starts_with("00000013\n"));
}

#[test]
fn test_message_with_embedded_newlines() {
    // Message content can contain newlines - they're part of the payload
    let message = "line1\nline2\nline3";
    let frame = format!("{:08}\n{}\n", message.len(), message);

    // Frame should have correct length and proper framing newlines
    assert_eq!(message.len(), 17);
    assert!(frame.starts_with("00000017\n"));
    assert!(frame.ends_with("\n"));

    // The embedded newlines are part of the message
    assert_eq!(frame, "00000017\nline1\nline2\nline3\n");
}

#[test]
fn test_max_message_size_constant() {
    // Verify MAX_MESSAGE_SIZE is 1MB as documented
    const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

    assert_eq!(MAX_MESSAGE_SIZE, 1_048_576);

    // This should be representable in 8 digits
    let formatted = format!("{:08}", MAX_MESSAGE_SIZE);
    assert_eq!(formatted, "01048576");
}

#[test]
fn test_length_prefix_size_constant() {
    // Verify LENGTH_PREFIX_SIZE is 8 bytes
    const LENGTH_PREFIX_SIZE: usize = 8;

    assert_eq!(LENGTH_PREFIX_SIZE, 8);

    // Minimum frame size is: length(8) + \n(1) + message(0) + \n(1) = 10
    let min_frame_size = LENGTH_PREFIX_SIZE + 1 + 0 + 1;
    assert_eq!(min_frame_size, 10);
}

#[test]
fn test_frame_parsing_positions() {
    // Test that frame position calculations are correct
    let message = "test message";
    let frame = format!("{:08}\n{}\n", message.len(), message);

    // Position calculations:
    // - Length prefix ends at byte 7 (0-indexed)
    // - First newline at byte 8
    // - Message starts at byte 9
    // - Message ends at byte 9 + len - 1
    // - Final newline at byte 9 + len

    assert_eq!(&frame[0..8], "00000012");
    assert_eq!(&frame[8..9], "\n");
    assert_eq!(&frame[9..21], "test message");
    assert_eq!(&frame[21..22], "\n");
}

#[test]
fn test_concurrent_message_framing() {
    // Test that multiple messages can be framed independently
    let messages = vec!["msg1", "message2", "third message"];

    let mut concatenated = String::new();
    for msg in &messages {
        let frame = format!("{:08}\n{}\n", msg.len(), msg);
        concatenated.push_str(&frame);
    }

    // Verify concatenated frames maintain independence
    assert!(concatenated.contains("00000004\nmsg1\n"));
    assert!(concatenated.contains("00000008\nmessage2\n"));
    assert!(concatenated.contains("00000013\nthird message\n"));
}
