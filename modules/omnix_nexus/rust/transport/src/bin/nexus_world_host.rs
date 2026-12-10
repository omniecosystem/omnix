//! Windows host entry point. The parent owns the TLS listeners and lifetime.

use std::{
    error::Error,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use iroh::{endpoint::presets, Endpoint, RelayMode, RelayUrl, SecretKey};
use omnix_nexus_transport::{
    enrollment::{WorldEnrollment, WorldOffer, WorldPath},
    IrohTransport,
};
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let [grant, binding, target, relay, lan_address] = std::env::args_os()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| {
            "usage: nexus_world_host <nexus-grant> <endpoint-binding> <loopback-target> <relay-url> <lan-address>"
        })?;
    let target: SocketAddrV4 = target.to_str().ok_or("invalid loopback target")?.parse()?;
    if !target.ip().is_loopback() || target.port() == 0 {
        return Err("invalid loopback target".into());
    }
    let relay_text = relay
        .to_str()
        .filter(|value| value.starts_with("https://") && value.len() <= 512)
        .ok_or("expected an HTTPS relay URL")?;
    let relay: RelayUrl = relay_text.parse()?;
    let mode = match std::env::var("OMNIASK_NEXUS_WORLD_PATH").as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("auto") => WorldPath::Auto,
        Ok("direct-only") => WorldPath::DirectOnly,
        Ok("relay-only") => WorldPath::RelayOnly,
        _ => return Err("World path must be auto, direct-only or relay-only".into()),
    };
    let grant = PathBuf::from(grant);
    if !grant.is_file() {
        return Err("World requires an existing Nexus approval".into());
    }

    let mut bytes = [0; 32];
    io::stdin().read_exact(&mut bytes)?;
    let key = SecretKey::from_bytes(&bytes);
    bytes.fill(0);
    let builder = Endpoint::builder(presets::N0)
        .secret_key(key)
        .clear_address_lookup()
        .alpns(vec![IrohTransport::ALPN.to_vec()]);
    let endpoint = match mode {
        WorldPath::Auto => builder.relay_mode(RelayMode::custom([relay])),
        WorldPath::RelayOnly => builder
            .relay_mode(RelayMode::custom([relay]))
            .clear_ip_transports(),
        WorldPath::DirectOnly => {
            let address: Ipv4Addr = lan_address.to_str().ok_or("invalid LAN address")?.parse()?;
            if !address.is_private() {
                return Err("Direct test requires a private LAN address".into());
            }
            builder
                .relay_mode(RelayMode::Disabled)
                .clear_ip_transports()
                .bind_addr(SocketAddrV4::new(address, 0))?
        }
    }
    .bind()
    .await?;
    let direct = if matches!(mode, WorldPath::DirectOnly) {
        let sockets = endpoint.bound_sockets();
        let [SocketAddr::V4(address)] = sockets.as_slice() else {
            return Err("Could not determine the direct test address".into());
        };
        Some(*address)
    } else {
        tokio::time::timeout(Duration::from_secs(10), endpoint.online()).await?;
        None
    };
    let offer = WorldOffer {
        endpoint: endpoint.id(),
        relay: if direct.is_some() {
            String::new()
        } else {
            relay_text.into()
        },
        mode,
        direct,
    };
    let enrollment = Arc::new(WorldEnrollment::new(grant, PathBuf::from(binding), offer));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    println!("WORLD_READY {}", listener.local_addr()?.port());
    io::stdout().flush()?;

    let enrollment_router = Arc::clone(&enrollment).router();
    let transport = IrohTransport::new(endpoint.clone());
    // Windows closes stdin to stop the sidecar. A dedicated thread can block
    // on that pipe without keeping the Tokio runtime alive at shutdown.
    let (stopped, stop) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = io::stdin().read(&mut [0; 1]);
        let _ = stopped.send(());
    });
    tokio::select! {
        result = axum::serve(listener, enrollment_router) => result?,
        result = transport.serve_local(target, move |id| enrollment.permits(id)) => result?,
        _ = stop => {},
    }
    endpoint.close().await;
    Ok(())
}
