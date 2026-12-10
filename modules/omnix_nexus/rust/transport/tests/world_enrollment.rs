use std::{fs, sync::Arc};

use iroh::SecretKey;
use omnix_nexus::auth::SigningIdentity;
use omnix_nexus_transport::{
    binding::sign_binding,
    enrollment::{
        WorldBinding, WorldChallenge, WorldEnrollment, WorldOffer, BIND_PATH, CHALLENGE_PATH,
        ENROLLMENT_AUDIENCE,
    },
};
use reqwest::StatusCode;
use tokio::net::TcpListener;

#[tokio::test]
async fn existing_pairing_can_bind_and_revoke_world_endpoint() {
    let home = tempfile::tempdir().unwrap();
    let approved = SigningIdentity::create_in(&home.path().join("approved")).unwrap();
    let unknown = SigningIdentity::create_in(&home.path().join("unknown")).unwrap();
    let endpoint = SecretKey::from_bytes(&[4; 32]).public();
    let approved_transport = SecretKey::from_bytes(&[5; 32]).public();
    let grant = home.path().join("grant");
    let binding = home.path().join("binding.json");
    fs::write(&grant, approved.public_key_hex()).unwrap();
    let offer = WorldOffer {
        endpoint,
        relay: "https://relay.example.invalid/".into(),
        mode: Default::default(),
        direct: None,
    };
    let enrollment = Arc::new(WorldEnrollment::new(
        grant.clone(),
        binding.clone(),
        offer.clone(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = Arc::clone(&enrollment).router();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap();
    let challenge = |peer: &SigningIdentity| {
        client
            .post(format!("{base}{CHALLENGE_PATH}"))
            .bearer_auth(peer.bearer_for(ENROLLMENT_AUDIENCE).unwrap())
            .send()
    };
    let submit = |endpoint, proof| {
        client
            .post(format!("{base}{BIND_PATH}"))
            .bearer_auth(approved.bearer_for(ENROLLMENT_AUDIENCE).unwrap())
            .json(&WorldBinding { endpoint, proof })
            .send()
    };

    assert_eq!(
        challenge(&unknown).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let issued: WorldChallenge = challenge(&approved).await.unwrap().json().await.unwrap();
    let proof = sign_binding(&approved, &issued.challenge, approved_transport).unwrap();
    assert_eq!(
        submit(endpoint, proof).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert!(!enrollment.permits(endpoint));

    let issued: WorldChallenge = challenge(&approved).await.unwrap().json().await.unwrap();
    let proof = sign_binding(&approved, &issued.challenge, approved_transport).unwrap();
    let reply: WorldOffer = submit(approved_transport, proof.clone())
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reply.endpoint, offer.endpoint);
    assert_eq!(reply.relay, offer.relay);
    assert_eq!(
        submit(approved_transport, proof).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    let restarted = WorldEnrollment::new(grant.clone(), binding, offer);
    assert!(restarted.permits(approved_transport));
    fs::remove_file(grant).unwrap();
    assert!(!restarted.permits(approved_transport));
    assert_eq!(
        challenge(&approved).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    server.abort();
}
