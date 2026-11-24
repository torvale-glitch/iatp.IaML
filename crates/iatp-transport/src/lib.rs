pub mod cop_sync;
pub mod dodo_guard;
pub mod frame;
pub mod router;

pub use cop_sync::CopClock;
pub use dodo_guard::{fnv1a_route_hash, DodoGuard, GuardError};
pub use frame::{flags, BurstHeader, BURST_HEADER_LEN, BURST_VERSION};
pub use router::{AutoHandler, AutoRouter, BoxFuture};

use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

/// Target User Port requested in draft-barker-iatp-transport (IANA Considerations)
pub const IATP_IANA_REQUESTED_PORT: u16 = 7027;

/// Default experimental/development port in the IANA Dynamic/Private range (49152-65535)
pub const IATP_DEFAULT_DEV_PORT: u16 = 57027;

/// Resolves the active bind port from `IATP_PORT`, falling back to `57027`
pub fn resolve_bind_port() -> u16 {
    std::env::var("IATP_PORT")
        .ok()
        .and_then(|val| val.parse::<u16>().ok())
        .unwrap_or(IATP_DEFAULT_DEV_PORT)
}

/// Binds a TCP listener with `SO_REUSEADDR` enabled (prevents Windows WSAEADDRINUSE on rapid restarts)
pub fn bind_iatp_listener(port: u16) -> io::Result<TcpListener> {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_reuse_address(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&addr.into())?;
    socket.listen(1024)?;
    TcpListener::from_std(socket.into())
}

/// Serves incoming Phase 2 Burst Frame connections with Dodo Guard loop protection
pub async fn serve_connection(mut stream: TcpStream, router: Arc<AutoRouter>) -> io::Result<()> {
    let mut guard = DodoGuard::new(32, 4);
    let mut payload_buf = Vec::with_capacity(4096);

    loop {
        let header = match BurstHeader::read_header(&mut stream).await {
            Ok(h) => h,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        };

        payload_buf.resize(header.payload_len as usize, 0);
        stream.read_exact(&mut payload_buf).await?;

        // Extract route slice for Dodo Guard cycle detection
        let route_slice = if payload_buf.len() >= 6 {
            let tag_len = u16::from_be_bytes([payload_buf[0], payload_buf[1]]) as usize;
            payload_buf.get(6..6 + tag_len).unwrap_or(&[])
        } else {
            &[]
        };

        if let Err(err) = guard.inspect(&header, fnv1a_route_hash(route_slice)) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                format!("DodoGuard terminated stream: {:?}", err),
            ));
        }

        let response_bytes = router
            .dispatch(&payload_buf)
            .await
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        let reply_hdr = BurstHeader {
            version: BURST_VERSION,
            flags: flags::STREAM_END,
            stream_id: header.stream_id,
            cycle_hop: header.cycle_hop + 1,
            auto_target_len: 0,
            payload_len: response_bytes.len() as u32,
        };
        reply_hdr.write_frame(&mut stream, &response_bytes).await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EchoAutoHandler;

    impl AutoHandler for EchoAutoHandler {
        fn handle<'a>(&'a self, spans: &'a [iaml_core::LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>> {
            Box::pin(async move {
                Ok(spans[0].payload.to_vec())
            })
        }
    }

    #[tokio::test]
    async fn burst_frame_roundtrip_and_dodo_guard() {
        let mut router = AutoRouter::new();
        router.register(b"mcp.ping", EchoAutoHandler);
        let router = Arc::new(router);

        // Bind to ephemeral OS test port (0) to avoid colliding with a running dev server
        let listener = bind_iatp_listener(0).unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let _ = serve_connection(sock, router).await;
        });

        let mut client = TcpStream::connect(addr).await.unwrap();

        // Build IaML wire segment: :Ia.auto.mcp.ping -> "pong"
        let tag = b":Ia.auto.mcp.ping";
        let pay = b"pong";
        let mut wire = Vec::new();
        wire.extend_from_slice(&(tag.len() as u16).to_be_bytes());
        wire.extend_from_slice(&(pay.len() as u32).to_be_bytes());
        wire.extend_from_slice(tag);
        wire.extend_from_slice(pay);

        let req = BurstHeader {
            version: BURST_VERSION,
            flags: flags::STREAM_START | flags::STREAM_END,
            stream_id: 1,
            cycle_hop: 1,
            auto_target_len: tag.len() as u16,
            payload_len: wire.len() as u32,
        };

        // 3 consecutive identical calls succeed; 4th triggers Dodo Guard loop cutoff
        for attempt in 1..=3 {
            req.write_frame(&mut client, &wire).await.unwrap();
            let resp_hdr = BurstHeader::read_header(&mut client).await.unwrap();
            assert_eq!(resp_hdr.cycle_hop, 2);
            let mut body = vec![0u8; resp_hdr.payload_len as usize];
            client.read_exact(&mut body).await.unwrap();
            assert_eq!(&body, b"pong", "Attempt {} failed", attempt);
        }

        // 4th identical recursive cycle must be killed by Dodo Guard
        req.write_frame(&mut client, &wire).await.unwrap();
        let err = BurstHeader::read_header(&mut client).await;
        assert!(err.is_err(), "Dodo Guard should have terminated recursive cycle");
    }
}