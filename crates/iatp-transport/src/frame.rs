use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const BURST_MAGIC: [u8; 2] = *b"IA";
pub const BURST_VERSION: u8 = 0x01;
pub const BURST_HEADER_LEN: usize = 16;

/// Hard safety cap on a single Burst Frame payload (16 MiB) to prevent memory exhaustion
pub const MAX_BURST_PAYLOAD: u32 = 16 * 1024 * 1024;

pub mod flags {
    pub const STREAM_START: u8 = 0b0000_0001;
    pub const STREAM_CHUNK: u8 = 0b0000_0010;
    pub const STREAM_END: u8   = 0b0000_0100;
    pub const COP_SYNC: u8     = 0b0000_1000;
}

/// Fixed 16-byte Phase 2 length-prefixed Burst Frame header
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurstHeader {
    pub version: u8,
    pub flags: u8,
    pub stream_id: u32,
    pub cycle_hop: u16,
    pub auto_target_len: u16,
    pub payload_len: u32,
}

impl BurstHeader {
    pub fn encode(&self) -> [u8; BURST_HEADER_LEN] {
        let mut buf = [0u8; BURST_HEADER_LEN];
        buf[0..2].copy_from_slice(&BURST_MAGIC);
        buf[2] = self.version;
        buf[3] = self.flags;
        buf[4..8].copy_from_slice(&self.stream_id.to_be_bytes());
        buf[8..10].copy_from_slice(&self.cycle_hop.to_be_bytes());
        buf[10..12].copy_from_slice(&self.auto_target_len.to_be_bytes());
        buf[12..16].copy_from_slice(&self.payload_len.to_be_bytes());
        buf
    }

    pub fn decode(buf: &[u8; BURST_HEADER_LEN]) -> io::Result<Self> {
        if buf[0..2] != BURST_MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid IATP magic bytes"));
        }
        if buf[2] != BURST_VERSION {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Unsupported IATP version"));
        }
        let payload_len = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]);
        if payload_len > MAX_BURST_PAYLOAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Burst payload exceeds cap"));
        }

        Ok(Self {
            version: buf[2],
            flags: buf[3],
            stream_id: u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]),
            cycle_hop: u16::from_be_bytes([buf[8], buf[9]]),
            auto_target_len: u16::from_be_bytes([buf[10], buf[11]]),
            payload_len,
        })
    }

    pub async fn write_frame<W: AsyncWrite + Unpin>(
        &self,
        writer: &mut W,
        payload: &[u8],
    ) -> io::Result<()> {
        let mut hdr = *self;
        hdr.payload_len = payload.len() as u32;
        writer.write_all(&hdr.encode()).await?;
        writer.write_all(payload).await?;
        writer.flush().await
    }

    pub async fn read_header<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Self> {
        let mut raw = [0u8; BURST_HEADER_LEN];
        reader.read_exact(&mut raw).await?;
        Self::decode(&raw)
    }
}