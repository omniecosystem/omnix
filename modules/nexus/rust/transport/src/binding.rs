//! Enrollment of a transport key under an existing Nexus pairing.

use std::{
    error::Error,
    time::{Duration, Instant},
};

use iroh::EndpointId;
use omnix_nexus::auth::{PeerProofVerifier, ProofRejected, SigningIdentity};
use rand::{rngs::OsRng, RngCore};

const BINDING_LIFETIME: Duration = Duration::from_secs(60);

/// Issue per paired provisioning session. The host must deliver its value over
/// the existing CA-pinned channel and update the grant only after verification.
pub struct BindingChallenge {
    value: String,
    issued: Instant,
}

impl BindingChallenge {
    pub fn issue() -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        Self {
            value: bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
            issued: Instant::now(),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    /// Consume the challenge and return the transport key bound by the approved caller.
    pub fn verify(
        self,
        approved_nexus_key: &str,
        endpoint: EndpointId,
        proof: &str,
    ) -> Result<EndpointId, ProofRejected> {
        if self.issued.elapsed() >= BINDING_LIFETIME {
            return Err(ProofRejected);
        }
        let verifier = PeerProofVerifier::new(audience(&self.value, endpoint));
        let key = verifier.verify_bearer(proof, false)?;
        if key != approved_nexus_key {
            return Err(ProofRejected);
        }
        Ok(endpoint)
    }
}

pub fn sign_binding(
    identity: &SigningIdentity,
    challenge: &str,
    endpoint: EndpointId,
) -> Result<String, Box<dyn Error>> {
    if challenge.len() != 64 || !challenge.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid Nexus transport challenge".into());
    }
    identity.bearer_for(&audience(challenge, endpoint))
}

fn audience(challenge: &str, endpoint: EndpointId) -> String {
    format!("omnix:nexus:iroh-bind:v1:{challenge}:{endpoint}")
}
