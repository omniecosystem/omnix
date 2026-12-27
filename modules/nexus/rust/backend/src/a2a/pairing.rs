//! Short-lived, single-peer enrollment. Hosts explicitly approve the verified key.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::auth::PeerProofVerifier;

#[derive(Debug, Serialize, Deserialize)]
pub struct PairingStatus {
    pub code: String,
    pub approved: bool,
}

#[derive(Serialize, Deserialize)]
pub(super) struct PairingRequest {
    pub invite: String,
}

pub struct PairingInvite {
    secret: [u8; 32],
    expires: Instant,
    verifier: PeerProofVerifier,
    peer: Mutex<Option<(String, bool)>>,
    on_pending: Box<dyn Fn(&str) + Send + Sync>,
}

impl PairingInvite {
    pub fn new(
        audience: String,
        invite: &str,
        on_pending: impl Fn(&str) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let mut secret = [0; 32];
        hex::decode_to_slice(invite, &mut secret).map_err(|_| "invalid pairing invitation")?;
        Ok(Self {
            secret,
            expires: Instant::now() + Duration::from_secs(300),
            verifier: PeerProofVerifier::new(audience),
            peer: Mutex::new(None),
            on_pending: Box::new(on_pending),
        })
    }

    pub fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route("/nexus/pair", post(receive))
            .layer(DefaultBodyLimit::max(256))
            .with_state(self)
    }

    pub fn approve(&self, key: &str) -> bool {
        self.approve_with(key, || true)
    }

    /// Records a grant before it becomes visible to the enrolling peer.
    pub fn approve_with(&self, key: &str, record: impl FnOnce() -> bool) -> bool {
        let Ok(mut peer) = self.peer.lock() else {
            return false;
        };
        if let Some((pending, approved)) = peer.as_mut() {
            if pending == key && Instant::now() < self.expires && !*approved && record() {
                *approved = true;
                return true;
            }
        }
        false
    }

    pub fn permits(&self, key: &str) -> bool {
        matches!(self.peer.lock().as_deref(), Ok(Some((approved_key, true))) if approved_key == key)
    }
}

async fn receive(
    State(state): State<Arc<PairingInvite>>,
    headers: HeaderMap,
    Json(request): Json<PairingRequest>,
) -> Result<Json<PairingStatus>, StatusCode> {
    let mut secret = [0; 32];
    if hex::decode_to_slice(request.invite, &mut secret).is_err()
        || !bool::from(secret.ct_eq(&state.secret))
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let bearer = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let key = state
        .verifier
        .verify_bearer(bearer, true)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let mut peer = state
        .peer
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let approved = match peer.as_ref() {
        Some((current, true)) if current == &key => true,
        _ if Instant::now() >= state.expires => return Err(StatusCode::GONE),
        Some((current, _)) if current != &key => return Err(StatusCode::CONFLICT),
        Some(_) => false,
        None => {
            *peer = Some((key.clone(), false));
            (state.on_pending)(&key);
            false
        }
    };
    let code = key[key.len() - 6..].to_ascii_uppercase();
    Ok(Json(PairingStatus { code, approved }))
}
