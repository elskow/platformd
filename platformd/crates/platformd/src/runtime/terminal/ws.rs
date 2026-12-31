use aws_lc_rs::digest::{digest, SHA1_FOR_LEGACY_USE_ONLY};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const OPCODE_CONTINUATION: u8 = 0x0;
const OPCODE_TEXT: u8 = 0x1;
const OPCODE_BINARY: u8 = 0x2;
const OPCODE_CLOSE: u8 = 0x8;
const OPCODE_PING: u8 = 0x9;
const OPCODE_PONG: u8 = 0xA;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsFrame {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close,
}

#[derive(Debug, thiserror::Error)]
pub enum WsError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("websocket protocol error: {0}")]
    Protocol(&'static str),
    #[error("websocket frame too large")]
    TooLarge,
    #[error("websocket text frame is not valid UTF-8")]
    InvalidUtf8,
}

pub fn is_valid_client_key(key: &str) -> bool {
    STANDARD
        .decode(key.trim())
        .is_ok_and(|bytes| bytes.len() == 16)
}

pub fn accept_key(client_key: &str) -> String {
    let mut input = Vec::with_capacity(client_key.len() + WS_GUID.len());
    input.extend_from_slice(client_key.trim().as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    let sum = digest(&SHA1_FOR_LEGACY_USE_ONLY, &input);
    STANDARD.encode(sum.as_ref())
}

#[derive(Debug, Default)]
struct FragmentState {
    opcode: Option<u8>,
    payload: Vec<u8>,
}

/// Incremental RFC 6455 reader that keeps partial frame and fragment state
/// across awaits, so dropping a `select!` branch cannot lose bytes.
pub struct WsReader<R> {
    reader: R,
    fragment: FragmentState,
    max_bytes: usize,
    require_mask: bool,
}

impl<R> std::fmt::Debug for WsReader<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WsReader")
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}

impl<R: AsyncRead + Unpin> WsReader<R> {
    pub fn new(reader: R, max_bytes: usize) -> Self {
        WsReader {
            reader,
            fragment: FragmentState::default(),
            max_bytes,
            require_mask: true,
        }
    }

    pub fn new_server(reader: R, max_bytes: usize) -> Self {
        WsReader {
            reader,
            fragment: FragmentState::default(),
            max_bytes,
            require_mask: false,
        }
    }

    /// Reads the next complete frame.
    ///
    /// Control frames (`Ping`/`Pong`/`Close`) may interleave fragmented data frames.
    /// Returns `Ok(None)` on clean EOF at a frame boundary.
    pub async fn next_frame(&mut self) -> Result<Option<WsFrame>, WsError> {
        loop {
            let mut head = [0u8; 2];
            match self.reader.read_exact(&mut head).await {
                Ok(_) => {}
                Err(err)
                    if err.kind() == std::io::ErrorKind::UnexpectedEof
                        && self.fragment.opcode.is_none() =>
                {
                    return Ok(None);
                }
                Err(err) => return Err(WsError::Io(err)),
            }
            let fin = (head[0] & 0x80) != 0;
            let rsv = head[0] & 0x70;
            if rsv != 0 {
                return Err(WsError::Protocol("nonzero reserved bits"));
            }
            let opcode = head[0] & 0x0F;
            let masked = (head[1] & 0x80) != 0;
            if self.require_mask && !masked {
                return Err(WsError::Protocol("client frame must be masked"));
            }
            if !self.require_mask && masked {
                return Err(WsError::Protocol("server frame must not be masked"));
            }
            let len7 = head[1] & 0x7F;
            let payload_len = read_payload_len(&mut self.reader, len7, self.max_bytes).await?;
            let is_control = opcode >= 0x8;
            if is_control && (!fin || payload_len > 125) {
                return Err(WsError::Protocol("invalid control frame"));
            }
            let mask_key = if masked {
                let mut key = [0u8; 4];
                self.reader.read_exact(&mut key).await?;
                Some(key)
            } else {
                None
            };
            let mut payload = vec![0u8; payload_len];
            if payload_len > 0 {
                self.reader.read_exact(&mut payload).await?;
            }
            if let Some(key) = mask_key {
                apply_mask(&mut payload, key);
            }

            match opcode {
                OPCODE_PING => return Ok(Some(WsFrame::Ping(payload))),
                OPCODE_PONG => return Ok(Some(WsFrame::Pong(payload))),
                OPCODE_CLOSE => return Ok(Some(WsFrame::Close)),
                OPCODE_TEXT | OPCODE_BINARY => {
                    if self.fragment.opcode.is_some() {
                        return Err(WsError::Protocol("unexpected new data frame"));
                    }
                    if fin {
                        return decode_data_frame(opcode, payload);
                    }
                    self.fragment.opcode = Some(opcode);
                    self.fragment.payload = payload;
                }
                OPCODE_CONTINUATION => {
                    let Some(initial) = self.fragment.opcode else {
                        return Err(WsError::Protocol("unexpected continuation frame"));
                    };
                    if self.fragment.payload.len().saturating_add(payload.len()) > self.max_bytes {
                        return Err(WsError::TooLarge);
                    }
                    self.fragment.payload.extend_from_slice(&payload);
                    if fin {
                        let full = std::mem::take(&mut self.fragment.payload);
                        self.fragment.opcode = None;
                        return decode_data_frame(initial, full);
                    }
                }
                _ => return Err(WsError::Protocol("unknown opcode")),
            }
        }
    }
}

async fn read_payload_len<R: AsyncRead + Unpin>(
    reader: &mut R,
    len7: u8,
    max_bytes: usize,
) -> Result<usize, WsError> {
    let raw_len: usize = match len7 {
        0..=125 => usize::from(len7),
        126 => {
            let mut buf = [0u8; 2];
            reader.read_exact(&mut buf).await?;
            usize::from(u16::from_be_bytes(buf))
        }
        127 => {
            let mut buf = [0u8; 8];
            reader.read_exact(&mut buf).await?;
            let wide = u64::from_be_bytes(buf);
            if wide >> 63 != 0 {
                return Err(WsError::Protocol("invalid 64-bit length"));
            }
            usize::try_from(wide).map_err(|_| WsError::TooLarge)?
        }
        _ => return Err(WsError::Protocol("invalid length marker")),
    };
    if raw_len > max_bytes {
        return Err(WsError::TooLarge);
    }
    Ok(raw_len)
}

fn decode_data_frame(opcode: u8, payload: Vec<u8>) -> Result<Option<WsFrame>, WsError> {
    match opcode {
        OPCODE_TEXT => String::from_utf8(payload)
            .map(|text| Some(WsFrame::Text(text)))
            .map_err(|_| WsError::InvalidUtf8),
        OPCODE_BINARY => Ok(Some(WsFrame::Binary(payload))),
        _ => Err(WsError::Protocol("invalid data opcode")),
    }
}

fn apply_mask(payload: &mut [u8], key: [u8; 4]) {
    for (idx, byte) in payload.iter_mut().enumerate() {
        *byte ^= key[idx & 3];
    }
}

pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &WsFrame,
) -> std::io::Result<()> {
    let (opcode, payload): (u8, &[u8]) = match frame {
        WsFrame::Text(text) => (OPCODE_TEXT, text.as_bytes()),
        WsFrame::Binary(bytes) => (OPCODE_BINARY, bytes.as_slice()),
        WsFrame::Ping(bytes) => (OPCODE_PING, bytes.as_slice()),
        WsFrame::Pong(bytes) => (OPCODE_PONG, bytes.as_slice()),
        WsFrame::Close => (OPCODE_CLOSE, &[]),
    };
    let mut header = Vec::with_capacity(10);
    header.push(0x80 | opcode);
    if let Ok(short) = u8::try_from(payload.len()) {
        if short <= 125 {
            header.push(short);
        } else {
            header.push(126);
            header.extend_from_slice(&u16::from(short).to_be_bytes());
        }
    } else if let Ok(medium) = u16::try_from(payload.len()) {
        header.push(126);
        header.extend_from_slice(&medium.to_be_bytes());
    } else {
        let wide = u64::try_from(payload.len()).unwrap_or(u64::MAX);
        header.push(127);
        header.extend_from_slice(&wide.to_be_bytes());
    }
    writer.write_all(&header).await?;
    if !payload.is_empty() {
        writer.write_all(payload).await?;
    }
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masked_packet(opcode: u8, payload: &[u8]) -> Vec<u8> {
        let key = [0x37, 0xFA, 0x21, 0x3D];
        let mut out = vec![0x80 | opcode];
        if payload.len() <= 125 {
            out.push(0x80 | u8::try_from(payload.len()).expect("len"));
        } else {
            out.push(0x80 | 0x7E);
            out.extend_from_slice(&u16::try_from(payload.len()).expect("len").to_be_bytes());
        }
        out.extend_from_slice(&key);
        let mut body = payload.to_vec();
        apply_mask(&mut body, key);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn rfc6455_accept_key_and_validation_match_spec() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        assert!(is_valid_client_key(key));
        assert!(!is_valid_client_key("too-short"));
        assert_eq!(accept_key(key), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[tokio::test]
    async fn reads_masked_text_binary_extended_and_rejects_oversized() {
        let mut buf = masked_packet(OPCODE_TEXT, b"hello");
        buf.extend_from_slice(&masked_packet(OPCODE_BINARY, &[b'x'; 200]));
        let mut cursor = std::io::Cursor::new(buf);
        let mut reader = WsReader::new(&mut cursor, 1024);
        assert_eq!(
            reader.next_frame().await.expect("text"),
            Some(WsFrame::Text("hello".into()))
        );
        assert_eq!(
            reader.next_frame().await.expect("binary"),
            Some(WsFrame::Binary(vec![b'x'; 200]))
        );
        assert_eq!(reader.next_frame().await.expect("eof"), None);

        let too_big = masked_packet(OPCODE_BINARY, &[0u8; 32]);
        let mut cursor = std::io::Cursor::new(too_big);
        let mut reader = WsReader::new(&mut cursor, 16);
        assert!(matches!(reader.next_frame().await, Err(WsError::TooLarge)));
    }

    #[tokio::test]
    async fn rejects_unmasked_client_frame() {
        let packet = vec![0x81, 0x02, b'h', b'i'];
        let mut cursor = std::io::Cursor::new(packet);
        let mut reader = WsReader::new(&mut cursor, 1024);
        assert!(matches!(
            reader.next_frame().await,
            Err(WsError::Protocol("client frame must be masked"))
        ));
    }
}
