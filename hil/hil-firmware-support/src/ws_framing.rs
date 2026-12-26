//! Minimal WebSocket framing for embassy-net TCP sockets.
//!
//! Implements the subset of RFC 6455 needed for a single-connection
//! WebSocket server: HTTP upgrade handshake, binary frame read/write,
//! and close/ping handling. All operations use fixed-size buffers.
//!
//! Pure functions (HTTP header parsing, the upgrade response) are always
//! available.
//! TCP socket operations require the `tcp` feature.

#[cfg(feature = "tcp")]
use embassy_net::tcp::TcpSocket;

/// A decoded WebSocket frame.
#[cfg(feature = "tcp")]
pub struct Frame<'a> {
    /// Frame opcode (1=text, 2=binary, 8=close, 9=ping, 10=pong).
    pub opcode: u8,
    /// Unmasked payload data, borrowed from the read buffer.
    pub payload: &'a [u8],
}

/// WebSocket protocol errors.
#[cfg(feature = "tcp")]
pub enum WsError {
    /// TCP read/write failed.
    Io,
    /// Frame too large for buffer.
    FrameTooLarge,
    /// Invalid frame format.
    Protocol,
    /// Connection closed by peer.
    Closed,
}

/// Writes all bytes in `buf` to the TCP socket.
///
/// Loops until every byte has been sent. Returns [`WsError::Io`] on
/// any TCP write error. This is a standalone helper to avoid importing
/// the `embedded_io_async::Write` trait.
#[cfg(feature = "tcp")]
pub async fn write_all_to_socket(socket: &mut TcpSocket<'_>, buf: &[u8]) -> Result<(), WsError> {
    let mut offset = 0;
    while offset < buf.len() {
        let n = socket
            .write(&buf[offset..])
            .await
            .map_err(|_| WsError::Io)?;
        if n == 0 {
            return Err(WsError::Io);
        }
        offset += n;
    }
    Ok(())
}

/// Reads exactly `buf.len()` bytes from the TCP socket.
///
/// Loops until the buffer is completely filled. Returns [`WsError::Closed`]
/// if the peer closes the connection before all bytes arrive, or
/// [`WsError::Io`] on any TCP error.
#[cfg(feature = "tcp")]
async fn read_exact(socket: &mut TcpSocket<'_>, buf: &mut [u8]) -> Result<(), WsError> {
    let mut offset = 0;
    while offset < buf.len() {
        let n = socket
            .read(&mut buf[offset..])
            .await
            .map_err(|_| WsError::Io)?;
        if n == 0 {
            return Err(WsError::Closed);
        }
        offset += n;
    }
    Ok(())
}

/// Scans HTTP upgrade request headers for the `Sec-WebSocket-Key` value.
///
/// Performs a simple byte scan looking for the header name (case-insensitive
/// match on the canonical casing). Returns the 24-byte base64 key value
/// if found, or `None` if the header is absent or malformed.
pub fn parse_upgrade_key(buf: &[u8]) -> Option<[u8; 24]> {
    // Search for "Sec-WebSocket-Key: " (or "sec-websocket-key: ")
    // We scan line by line looking for the header.
    let needle_lower = b"sec-websocket-key: ";
    let needle_len = needle_lower.len();

    let mut pos = 0;
    while pos + needle_len < buf.len() {
        // Check if this position starts a matching header name
        let candidate = &buf[pos..];
        if candidate.len() >= needle_len {
            let mut matches = true;
            let mut j = 0;
            while j < needle_len {
                let c = candidate[j];
                let lo = if c.is_ascii_uppercase() { c + 32 } else { c };
                if lo != needle_lower[j] {
                    matches = false;
                    break;
                }
                j += 1;
            }
            if matches {
                // Found the header, extract the 24-byte key value
                let value_start = pos + needle_len;
                // Skip any leading whitespace after colon+space
                let mut vs = value_start;
                while vs < buf.len() && buf[vs] == b' ' {
                    vs += 1;
                }
                // Read up to \r or end, expecting exactly 24 bytes
                let mut end = vs;
                while end < buf.len() && buf[end] != b'\r' && buf[end] != b'\n' {
                    end += 1;
                }
                // Trim trailing whitespace
                while end > vs && buf[end - 1] == b' ' {
                    end -= 1;
                }
                let key_len = end - vs;
                if key_len == 24 {
                    let mut key = [0u8; 24];
                    key.copy_from_slice(&buf[vs..end]);
                    return Some(key);
                }
                return None;
            }
        }
        // Advance to next line
        while pos < buf.len() && buf[pos] != b'\n' {
            pos += 1;
        }
        if pos < buf.len() {
            pos += 1; // skip \n
        }
    }
    None
}

/// Length of the HTTP 101 response that [`build_upgrade_response`] writes
/// (no sub-protocol is negotiated, so the response has a fixed size).
pub const UPGRADE_RESPONSE_LEN: usize = 129;

/// Builds the HTTP 101 Switching Protocols response for a WebSocket upgrade.
///
/// The `Sec-WebSocket-Accept` value and the response itself come from the
/// `embedded-websocket` crate's RFC 6455 server handshake. Returns the number
/// of bytes written to `buf`, or `None` if the key is not ASCII or `buf` is
/// shorter than [`UPGRADE_RESPONSE_LEN`].
pub fn build_upgrade_response(key: &[u8; 24], buf: &mut [u8]) -> Option<usize> {
    if buf.len() < UPGRADE_RESPONSE_LEN {
        return None;
    }
    let key = core::str::from_utf8(key).ok()?;
    let mut ws_key = embedded_websocket::WebSocketKey::new();
    ws_key.push_str(key).ok()?;
    embedded_websocket::WebSocketServer::new_server()
        .server_accept(&ws_key, None, &mut buf[..UPGRADE_RESPONSE_LEN])
        .ok()
}

/// Reads a single WebSocket frame from the TCP socket.
///
/// Handles FIN bit, opcode extraction, 7-bit and 16-bit extended payload
/// lengths (64-bit extended length is rejected as too large), and the
/// 4-byte masking key required for client-to-server frames. The payload
/// is unmasked in-place within `buf`.
///
/// # Errors
///
/// - [`WsError::Closed`] if the TCP connection is closed.
/// - [`WsError::FrameTooLarge`] if the payload exceeds `buf` capacity.
/// - [`WsError::Protocol`] if the frame uses 64-bit extended length.
/// - [`WsError::Io`] on TCP read failure.
#[cfg(feature = "tcp")]
pub async fn read_frame<'a>(
    socket: &mut TcpSocket<'_>,
    buf: &'a mut [u8],
) -> Result<Frame<'a>, WsError> {
    // Read the 2-byte frame header
    let mut header = [0u8; 2];
    read_exact(socket, &mut header).await?;

    let opcode = header[0] & 0x0F;
    let masked = (header[1] & 0x80) != 0;
    let len_byte = header[1] & 0x7F;

    // Determine payload length
    let payload_len: usize = if len_byte <= 125 {
        len_byte as usize
    } else if len_byte == 126 {
        // 16-bit extended length
        let mut ext = [0u8; 2];
        read_exact(socket, &mut ext).await?;
        u16::from_be_bytes(ext) as usize
    } else {
        // 64-bit extended length is not supported on embedded
        return Err(WsError::Protocol);
    };

    if payload_len > buf.len() {
        return Err(WsError::FrameTooLarge);
    }

    // Read masking key if present
    let mut mask_key = [0u8; 4];
    if masked {
        read_exact(socket, &mut mask_key).await?;
    }

    // Read payload
    if payload_len > 0 {
        read_exact(socket, &mut buf[..payload_len]).await?;
    }

    // Unmask payload in-place
    if masked {
        let mut i = 0;
        while i < payload_len {
            buf[i] ^= mask_key[i & 3];
            i += 1;
        }
    }

    Ok(Frame {
        opcode,
        payload: &buf[..payload_len],
    })
}

/// Parses the HTTP method from a request line.
///
/// Extracts "GET", "POST", etc. from `GET /path HTTP/1.1\r\n...`.
pub fn parse_request_method(buf: &[u8]) -> Option<&str> {
    let end = buf.iter().position(|&b| b == b' ')?;
    core::str::from_utf8(&buf[..end]).ok()
}

/// Parses the URL path from an HTTP request line.
///
/// Extracts the path from `GET /path HTTP/1.1\r\n...` format.
/// Returns `None` if the request line is not valid UTF-8 or does not
/// contain the expected space-delimited structure.
pub fn parse_request_path(buf: &[u8]) -> Option<&str> {
    // Skip method (find first space after GET/POST/etc.)
    let start = buf.iter().position(|&b| b == b' ')? + 1;
    // Find end of path (second space before HTTP/1.1)
    let remaining = &buf[start..];
    let path_len = remaining.iter().position(|&b| b == b' ')?;
    core::str::from_utf8(&buf[start..start + path_len]).ok()
}

/// Writes a single WebSocket frame to the TCP socket.
///
/// Server-to-client frames are never masked per RFC 6455. Writes the
/// FIN bit set, the given opcode, the payload length (7-bit or 16-bit
/// extended), and the payload bytes.
///
/// # Errors
///
/// Returns [`WsError::Io`] if any TCP write fails.
#[cfg(feature = "tcp")]
pub async fn write_frame(
    socket: &mut TcpSocket<'_>,
    opcode: u8,
    payload: &[u8],
) -> Result<(), WsError> {
    // First byte: FIN=1 + opcode
    let b0 = 0x80 | (opcode & 0x0F);

    if payload.len() <= 125 {
        let header = [b0, payload.len() as u8];
        write_all_to_socket(socket, &header).await?;
    } else {
        // 16-bit extended length (payload.len() fits in u16 for our buffers)
        let len_bytes = (payload.len() as u16).to_be_bytes();
        let header = [b0, 126, len_bytes[0], len_bytes[1]];
        write_all_to_socket(socket, &header).await?;
    }

    if !payload.is_empty() {
        write_all_to_socket(socket, payload).await?;
    }

    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_upgrade_key_found() {
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
        let key = parse_upgrade_key(request);
        assert!(key.is_some());
        assert_eq!(&key.unwrap(), b"dGhlIHNhbXBsZSBub25jZQ==");
    }

    #[test]
    fn test_parse_upgrade_key_missing() {
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert!(parse_upgrade_key(request).is_none());
    }

    #[test]
    fn test_parse_upgrade_key_case_insensitive() {
        let request = b"GET / HTTP/1.1\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
        let key = parse_upgrade_key(request);
        assert!(key.is_some());
        assert_eq!(&key.unwrap(), b"dGhlIHNhbXBsZSBub25jZQ==");
    }

    #[test]
    fn test_parse_request_path_get() {
        let request = b"GET /foo HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(parse_request_path(request), Some("/foo"));
    }

    #[test]
    fn test_parse_request_path_root() {
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(parse_request_path(request), Some("/"));
    }

    #[test]
    fn test_parse_request_method_get() {
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(parse_request_method(request), Some("GET"));
    }

    #[test]
    fn test_parse_request_method_post() {
        let request = b"POST /api HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert_eq!(parse_request_method(request), Some("POST"));
    }

    #[test]
    fn test_build_upgrade_response_rfc6455_accept_value() {
        // RFC 6455 section 1.3 example: this key must yield this accept value.
        let key = *b"dGhlIHNhbXBsZSBub25jZQ==";
        let mut buf = [0u8; 256];
        let len = build_upgrade_response(&key, &mut buf).expect("handshake response");
        assert_eq!(len, UPGRADE_RESPONSE_LEN);
        let response = core::str::from_utf8(&buf[..len]).expect("valid utf-8");
        assert!(response.starts_with("HTTP/1.1 101 Switching Protocols\r\n"));
        assert!(response.contains("\r\nUpgrade: websocket\r\n"));
        assert!(response.contains("\r\nConnection: Upgrade\r\n"));
        assert!(response.contains("\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"));
        assert!(response.ends_with("\r\n\r\n"));
    }

    #[test]
    fn test_build_upgrade_response_rejects_non_ascii_key() {
        let mut key = *b"dGhlIHNhbXBsZSBub25jZQ==";
        key[0] = 0xFF;
        let mut buf = [0u8; 256];
        assert_eq!(build_upgrade_response(&key, &mut buf), None);
    }

    #[test]
    fn test_build_upgrade_response_rejects_short_buffer() {
        let key = *b"dGhlIHNhbXBsZSBub25jZQ==";
        let mut buf = [0u8; UPGRADE_RESPONSE_LEN - 1];
        assert_eq!(build_upgrade_response(&key, &mut buf), None);
    }
}
