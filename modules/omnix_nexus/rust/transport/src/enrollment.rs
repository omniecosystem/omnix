//! Host-owned provisioning for an already-paired Nexus caller.

use std::{
    fs,
    io::{self, Write},
    net::SocketAddrV4,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use iroh::EndpointId;
use omnix_nexus::auth::PeerProofVerifier;
use serde::{Deserialize, Serialize};

use crate::binding::BindingChallenge;

pub const WORLD_ORIGIN: &str = "https://windows.nexus.invalid";
pub const ENROLLMENT_AUDIENCE: &str = "omnix:nexus:world-enrollment:v1";
pub const CHALLENGE_PATH: &str = "/nexus/world/challenge";
pub const BIND_PATH: &str = "/nexus/world/bind";

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldPath {
    #[default]
    Auto,
    DirectOnly,
    RelayOnly,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct WorldOffer {
    pub endpoint: EndpointId,
    pub relay: String,
    #[serde(default)]
    pub mode: WorldPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<SocketAddrV4>,
}

#[derive(Deserialize, Serialize)]
pub struct WorldChallenge {
    pub challenge: String,
}

#[derive(Deserialize, Serialize)]
pub struct WorldBinding {
    pub endpoint: EndpointId,
    pub proof: String,
}

#[derive(Deserialize, Serialize)]
struct BoundPeer {
    nexus_key: String,
    endpoint: EndpointId,
}

pub struct WorldEnrollment {
    grant: PathBuf,
    binding: PathBuf,
    offer: WorldOffer,
    verifier: PeerProofVerifier,
    challenge: Mutex<Option<(String, BindingChallenge)>>,
}

impl WorldEnrollment {
    pub fn new(grant: PathBuf, binding: PathBuf, offer: WorldOffer) -> Self {
        Self {
            grant,
            binding,
            offer,
            verifier: PeerProofVerifier::new(ENROLLMENT_AUDIENCE.into()),
            challenge: Mutex::new(None),
        }
    }

    /// Recheck the live Nexus grant before allowing new tunnel connections.
    pub fn permits(&self, endpoint: EndpointId) -> bool {
        let Ok(bytes) = fs::read(&self.binding) else {
            return false;
        };
        let Ok(bound) = serde_json::from_slice::<BoundPeer>(&bytes) else {
            return false;
        };
        bound.endpoint == endpoint && self.paired_key().as_deref() == Some(&bound.nexus_key)
    }

    pub fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route(CHALLENGE_PATH, post(challenge))
            .route(BIND_PATH, post(bind))
            .layer(DefaultBodyLimit::max(4096))
            .with_state(self)
    }

    fn paired_key(&self) -> Option<String> {
        fs::read_to_string(&self.grant)
            .ok()
            .filter(|key| key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|header| header.to_str().ok())
            .and_then(|text| text.strip_prefix("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let key = self
            .verifier
            .verify_bearer(bearer, true)
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        if self.paired_key().as_deref() != Some(&key) {
            return Err(StatusCode::FORBIDDEN);
        }
        Ok(key)
    }
}

async fn challenge(
    State(state): State<Arc<WorldEnrollment>>,
    headers: HeaderMap,
) -> Result<Json<WorldChallenge>, StatusCode> {
    let key = state.authorize(&headers)?;
    let challenge = BindingChallenge::issue();
    let response = WorldChallenge {
        challenge: challenge.value().into(),
    };
    *state
        .challenge
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? = Some((key, challenge));
    Ok(Json(response))
}

async fn bind(
    State(state): State<Arc<WorldEnrollment>>,
    headers: HeaderMap,
    Json(binding): Json<WorldBinding>,
) -> Result<Json<WorldOffer>, StatusCode> {
    let key = state.authorize(&headers)?;
    let mut pending = state
        .challenge
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((requester, challenge)) = pending.take() else {
        return Err(StatusCode::CONFLICT);
    };
    if requester != key {
        return Err(StatusCode::FORBIDDEN);
    }
    let endpoint = challenge
        .verify(&key, binding.endpoint, &binding.proof)
        .map_err(|_| StatusCode::FORBIDDEN)?;
    if state.paired_key().as_deref() != Some(&key) {
        return Err(StatusCode::FORBIDDEN);
    }
    store(
        &state.binding,
        &BoundPeer {
            nexus_key: key,
            endpoint,
        },
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(state.offer.clone()))
}

fn store(path: &Path, peer: &BoundPeer) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut pending, peer)?;
    pending.flush()?;
    pending.as_file().sync_all()?;
    pending.persist(path)?;
    Ok(())
}
