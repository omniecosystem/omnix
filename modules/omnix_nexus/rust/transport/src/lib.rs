//! Encrypted byte streams to already-approved Nexus peers.

pub mod binding;
pub mod client;
pub mod enrollment;

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::Arc,
    time::Duration,
};

use iroh::{Endpoint, EndpointAddr, EndpointId};
use tokio::io::{self as tokio_io, AsyncRead, AsyncWrite};
use tokio::{
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};

const PROTOCOL: &[u8] = b"omnix/nexus/a2a-tunnel/1";
const MAX_STREAMS: usize = 8;
const STREAM_TIMEOUT: Duration = Duration::from_secs(120);

/// Iroh routes connections. The host associates Endpoint IDs with its own
/// pairing records, and the application endpoint authorizes individual requests.
pub struct IrohTransport {
    endpoint: Endpoint,
}

impl IrohTransport {
    pub const ALPN: &'static [u8] = PROTOCOL;

    pub fn new(endpoint: Endpoint) -> Self {
        Self { endpoint }
    }

    /// Bridge a native HTTPS client to this peer for the lifetime of the handle.
    pub async fn local_tunnel(&self, route: EndpointAddr) -> io::Result<LocalTunnel> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let SocketAddr::V4(address) = listener.local_addr()? else {
            return Err(io::Error::other("expected IPv4 loopback listener"));
        };
        let transport = Self::new(self.endpoint.clone());
        let task = tokio::spawn(async move {
            let mut streams = JoinSet::new();
            while let Ok((mut socket, _)) = listener.accept().await {
                while streams.try_join_next().is_some() {}
                if streams.len() >= MAX_STREAMS {
                    continue;
                }
                let (transport, route) = (Self::new(transport.endpoint.clone()), route.clone());
                streams.spawn(async move {
                    let _ =
                        tokio::time::timeout(STREAM_TIMEOUT, transport.forward(route, &mut socket))
                            .await;
                });
            }
        });
        Ok(LocalTunnel { address, task })
    }

    /// Forward approved incoming streams to the host's loopback TLS listener.
    /// The host supplies a live approval check and owns TLS and model execution.
    pub async fn serve_local(
        &self,
        target: SocketAddrV4,
        permits: impl Fn(EndpointId) -> bool + Send + Sync + 'static,
    ) -> io::Result<()> {
        if !target.ip().is_loopback() || target.port() == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Nexus target must be a loopback listener",
            ));
        }
        let permits = Arc::new(permits);
        let mut streams = JoinSet::new();
        while let Some(incoming) = self.endpoint.accept().await {
            while streams.try_join_next().is_some() {}
            if streams.len() >= MAX_STREAMS {
                incoming.refuse();
                continue;
            }
            let permits = Arc::clone(&permits);
            streams.spawn(async move {
                let _ = tokio::time::timeout(STREAM_TIMEOUT, async {
                    let connection =
                        authorize(incoming.await.map_err(io::Error::other)?, |id| permits(id))?;
                    let (send, recv) = connection.accept_bi().await.map_err(io::Error::other)?;
                    let mut stream = tokio_io::join(recv, send);
                    let mut socket = TcpStream::connect(target).await?;
                    tokio_io::copy_bidirectional(&mut stream, &mut socket).await
                })
                .await;
            });
        }
        Ok(())
    }

    /// Carry a local byte stream to the paired remote endpoint.
    async fn forward(
        &self,
        route: EndpointAddr,
        local: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ) -> io::Result<()> {
        let connection = self
            .endpoint
            .connect(route, PROTOCOL)
            .await
            .map_err(io::Error::other)?;
        let (send, recv) = connection.open_bi().await.map_err(io::Error::other)?;
        let result = tokio_io::copy_bidirectional(local, &mut tokio_io::join(recv, send)).await;
        connection.close(0u32.into(), b"stream closed");
        result.map(|_| ())
    }
}

fn authorize(
    connection: iroh::endpoint::Connection,
    permits: impl FnOnce(EndpointId) -> bool,
) -> io::Result<iroh::endpoint::Connection> {
    if connection.alpn() != PROTOCOL || !permits(connection.remote_id()) {
        connection.close(1u32.into(), b"Nexus access denied");
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(connection)
}

/// Bound to loopback. Dropping the handle closes the listener and active streams.
pub struct LocalTunnel {
    address: SocketAddrV4,
    task: JoinHandle<()>,
}

impl LocalTunnel {
    pub fn address(&self) -> SocketAddrV4 {
        self.address
    }
}

impl Drop for LocalTunnel {
    fn drop(&mut self) {
        self.task.abort();
    }
}
