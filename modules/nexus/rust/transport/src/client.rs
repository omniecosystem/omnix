//! Enroll locally with the paired CA, then send A2A over an authenticated Iroh stream.

use std::{
    fs,
    io::{self, Write},
    net::Ipv4Addr,
    path::Path,
    time::Duration,
};

use iroh::{endpoint::presets, Endpoint, EndpointAddr, RelayMode, RelayUrl, SecretKey};
use omnix_nexus::{
    a2a::node::{stream_text_via_local_tunnel, TextReply},
    auth::SigningIdentity,
};
use rand::{rngs::OsRng, RngCore};
use reqwest::{Certificate, Url};

use crate::{
    binding::sign_binding,
    enrollment::{
        WorldBinding, WorldChallenge, WorldOffer, WorldPath, BIND_PATH, CHALLENGE_PATH,
        ENROLLMENT_AUDIENCE, WORLD_ORIGIN,
    },
    IrohTransport,
};

#[cfg(target_os = "android")]
pub use iroh::dns::install_android_jni_context;

pub async fn enroll(
    directory: &Path,
    lan_origin: &str,
    ca_pem: &[u8],
) -> Result<WorldOffer, String> {
    let origin = Url::parse(lan_origin).map_err(|_| "Invalid local Nexus address")?;
    let is_private = origin
        .host_str()
        .and_then(|host| host.parse::<Ipv4Addr>().ok())
        .is_some_and(|ip| ip.is_private());
    if origin.scheme() != "https"
        || !is_private
        || origin.port() != Some(46138)
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
        || !origin.username().is_empty()
        || origin.password().is_some()
    {
        return Err("World enrollment requires the paired PC’s local address".into());
    }
    let [ca]: [Certificate; 1] = Certificate::from_pem_bundle(ca_pem)
        .map_err(|_| "Invalid paired certificate")?
        .try_into()
        .map_err(|_| "Expected one paired authority")?;
    let http = reqwest::Client::builder()
        .no_proxy()
        .tls_certs_only([ca])
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| "World enrollment unavailable")?;
    let identity =
        SigningIdentity::load_from(directory).map_err(|_| "Nexus identity unavailable")?;
    let endpoint = load_key(directory)
        .map_err(|_| "World endpoint key unavailable")?
        .public();
    let auth = || {
        identity
            .bearer_for(ENROLLMENT_AUDIENCE)
            .map_err(|_| "Could not sign World enrollment")
    };
    let start = origin
        .join(CHALLENGE_PATH)
        .map_err(|_| "Invalid World challenge address")?;
    let result = http
        .post(start)
        .bearer_auth(auth()?)
        .send()
        .await
        .map_err(|_| "Could not reach World setup on the paired PC")?;
    let challenge: WorldChallenge = result
        .error_for_status()
        .map_err(|_| "Start World on the paired PC first")?
        .json()
        .await
        .map_err(|_| "Invalid World setup challenge")?;
    let proof = sign_binding(&identity, &challenge.challenge, endpoint)
        .map_err(|_| "Could not sign the World endpoint binding")?;
    let bind = origin
        .join(BIND_PATH)
        .map_err(|_| "Invalid World binding address")?;
    let result = http
        .post(bind)
        .bearer_auth(auth()?)
        .json(&WorldBinding { endpoint, proof })
        .send()
        .await
        .map_err(|_| "Could not reach the World receiver")?;
    let offer: WorldOffer = result
        .error_for_status()
        .map_err(|_| "The PC refused the World endpoint binding")?
        .json()
        .await
        .map_err(|_| "Invalid World endpoint offer")?;
    offer_route(&offer)?;
    if let Some(direct) = offer.direct {
        if origin
            .host_str()
            .and_then(|host| host.parse::<Ipv4Addr>().ok())
            != Some(*direct.ip())
        {
            return Err("Direct World test address does not match the paired PC".into());
        }
    }
    Ok(offer)
}

pub async fn stream(
    directory: &Path,
    offer: WorldOffer,
    question: &str,
    ca_pem: &[u8],
    update: impl FnMut(&str) -> bool,
) -> Result<TextReply, String> {
    let (route, relay_mode) = offer_route(&offer)?;
    let builder = Endpoint::builder(presets::N0)
        .clear_address_lookup()
        .secret_key(load_key(directory).map_err(|_| "World endpoint key unavailable")?)
        .relay_mode(relay_mode);
    let builder = if matches!(offer.mode, WorldPath::RelayOnly) {
        builder.clear_ip_transports()
    } else {
        builder
    };
    let endpoint = builder
        .bind()
        .await
        .map_err(|_| "World transport unavailable")?;
    let transport = IrohTransport::new(endpoint.clone());
    let result = async {
        if !matches!(offer.mode, WorldPath::DirectOnly) {
            tokio::time::timeout(Duration::from_secs(10), endpoint.online())
                .await
                .map_err(|_| "The World relay is unreachable")?;
        }
        let tunnel = transport
            .local_tunnel(route)
            .await
            .map_err(|_| "Could not start the World tunnel")?;
        stream_text_via_local_tunnel(
            directory,
            WORLD_ORIGIN,
            tunnel.address(),
            question,
            ca_pem,
            update,
        )
        .await
    }
    .await;
    endpoint.close().await;
    result
}

fn offer_route(offer: &WorldOffer) -> Result<(EndpointAddr, RelayMode), String> {
    let route = EndpointAddr::new(offer.endpoint);
    match (offer.mode, offer.direct) {
        (WorldPath::DirectOnly, Some(address))
            if address.ip().is_private() && address.port() != 0 && offer.relay.is_empty() =>
        {
            Ok((route.with_ip_addr(address.into()), RelayMode::Disabled))
        }
        (WorldPath::Auto | WorldPath::RelayOnly, None) => {
            let relay = relay_url(&offer.relay)?;
            Ok((
                route.with_relay_url(relay.clone()),
                RelayMode::custom([relay]),
            ))
        }
        _ => Err("Invalid World test route".into()),
    }
}

fn relay_url(value: &str) -> Result<RelayUrl, String> {
    let parsed = Url::parse(value).map_err(|_| "Invalid World relay URL")?;
    if parsed.scheme() != "https"
        || parsed.host().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || value.len() > 512
    {
        return Err("World requires a configured HTTPS relay".into());
    }
    value.parse().map_err(|_| "Invalid World relay URL".into())
}

fn load_key(directory: &Path) -> io::Result<SecretKey> {
    let path = directory.join("world.key");
    match fs::read(&path) {
        Ok(bytes) => return parse_key(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut bytes = [0; 32];
    OsRng.fill_bytes(&mut bytes);
    let mut pending = tempfile::NamedTempFile::new_in(directory)?;
    pending.write_all(&bytes)?;
    pending.as_file().sync_all()?;
    match pending.persist_noclobber(&path) {
        Ok(_) => parse_key(bytes.to_vec()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            parse_key(fs::read(path)?)
        }
        Err(error) => Err(error.error),
    }
}

fn parse_key(mut bytes: Vec<u8>) -> io::Result<SecretKey> {
    let result = <&[u8; 32]>::try_from(bytes.as_slice())
        .map(SecretKey::from_bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid World key file"));
    bytes.fill(0);
    result
}
