use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use futures::future::BoxFuture;
use iroh::{endpoint::presets, tls::CaTlsConfig, Endpoint, RelayMode};
use omnix_nexus::a2a::{
    node::{paired_text_router_async_with_access, stream_text_via_local_tunnel, TextAgentInfo},
    paired_auth::SigningIdentity,
    AsyncTextSource,
};
use omnix_nexus_transport::{
    binding::{sign_binding, BindingChallenge},
    IrohTransport,
};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::{
    rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig},
    TlsAcceptor,
};

struct SyntheticReply;

impl AsyncTextSource for SyntheticReply {
    fn supports_streaming(&self) -> bool {
        true
    }

    fn respond(&self, _: String, _: String) -> BoxFuture<'static, Result<String, String>> {
        Box::pin(async { Err("expected a streamed request".into()) })
    }

    fn respond_with_updates(
        &self,
        _: String,
        question: String,
        update: Arc<dyn Fn(String) + Send + Sync>,
    ) -> BoxFuture<'static, Result<String, String>> {
        Box::pin(async move {
            assert_eq!(question, "World transport check");
            update("Hello ".into());
            update("World".into());
            Ok("Hello World".into())
        })
    }
}

#[tokio::test]
async fn streams_paired_a2a_over_forced_relay() {
    timeout(Duration::from_secs(45), async {
        let (relay_map, _, _relay) = iroh::test_utils::run_relay_server().await.unwrap();
        let endpoint = || {
            Endpoint::builder(presets::N0)
                .clear_address_lookup()
                .clear_ip_transports()
                // The isolated loopback test relay uses a disposable certificate.
                .ca_tls_config(CaTlsConfig::insecure_skip_verify())
                .relay_mode(RelayMode::Custom(relay_map.clone()))
                .alpns(vec![IrohTransport::ALPN.to_vec()])
                .bind()
        };
        let (server, caller) = tokio::join!(endpoint(), endpoint());
        let (server, caller) = (server.unwrap(), caller.unwrap());
        tokio::join!(server.online(), caller.online());
        exercise(server, caller).await;
    })
    .await
    .expect("relay fixture timed out");
}

#[tokio::test]
async fn streams_paired_a2a_with_relays_disabled() {
    timeout(Duration::from_secs(30), async {
        let endpoint = || {
            Endpoint::builder(presets::N0)
                .clear_address_lookup()
                .relay_mode(RelayMode::Disabled)
                .alpns(vec![IrohTransport::ALPN.to_vec()])
                .bind()
        };
        let (server, caller) = tokio::join!(endpoint(), endpoint());
        exercise(server.unwrap(), caller.unwrap()).await;
    })
    .await
    .expect("direct fixture timed out");
}

async fn exercise(server: Endpoint, caller: Endpoint) {
    let server_dir = tempfile::tempdir().unwrap();
    let caller_dir = tempfile::tempdir().unwrap();
    let unknown_dir = tempfile::tempdir().unwrap();
    SigningIdentity::create_in(server_dir.path()).unwrap();
    let caller_identity = SigningIdentity::create_in(caller_dir.path()).unwrap();
    let approved_key = caller_identity.public_key_hex();
    let unknown = SigningIdentity::create_in(unknown_dir.path()).unwrap();

    let challenge = BindingChallenge::issue();
    let proof = sign_binding(&unknown, challenge.value(), caller.id()).unwrap();
    assert!(challenge
        .verify(&approved_key, caller.id(), &proof)
        .is_err());
    let challenge = BindingChallenge::issue();
    let proof = sign_binding(&caller_identity, challenge.value(), caller.id()).unwrap();
    assert!(challenge
        .verify(&approved_key, server.id(), &proof)
        .is_err());
    let challenge = BindingChallenge::issue();
    let proof = sign_binding(&caller_identity, challenge.value(), caller.id()).unwrap();
    let approved_endpoint = challenge
        .verify(&approved_key, caller.id(), &proof)
        .unwrap();

    let backend = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let backend_addr = backend.local_addr().unwrap();
    let origin = "https://windows.nexus.invalid";
    let cert = rcgen::generate_simple_self_signed(vec!["windows.nexus.invalid".into()]).unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(
        ServerConfig::builder_with_provider(Arc::new(
            tokio_rustls::rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.cert.der().clone()],
            PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()).into(),
        )
        .unwrap(),
    ));
    let revoked = Arc::new(AtomicBool::new(false));
    let grant = Arc::clone(&revoked);
    let blocked_transport = Arc::new(AtomicBool::new(false));
    let transport_grant = Arc::clone(&blocked_transport);
    let router = paired_text_router_async_with_access(
        server_dir.path(),
        origin,
        TextAgentInfo {
            name: "World fixture".into(),
            description: "Model-free transport check".into(),
            skill_id: "world-fixture".into(),
            skill_name: "World fixture".into(),
            skill_description: "Streams a synthetic reply".into(),
        },
        SyntheticReply,
        move |key| key == approved_key && !grant.load(Ordering::SeqCst),
    )
    .unwrap();

    let mut tasks = JoinSet::new();
    tasks.spawn(async move { axum::serve(backend, router).await.unwrap() });
    let tls_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let SocketAddr::V4(tls_address) = tls_listener.local_addr().unwrap() else {
        unreachable!()
    };
    let route = server.addr();
    let receiver = IrohTransport::new(server);
    tasks.spawn(async move {
        receiver
            .serve_local(tls_address, move |id| {
                id == approved_endpoint && !transport_grant.load(Ordering::SeqCst)
            })
            .await
            .unwrap();
    });
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((incoming, _)) = tls_listener.accept().await {
            let acceptor = acceptor.clone();
            while connections.try_join_next().is_some() {}
            connections.spawn(async move {
                if let Ok(mut tls) = acceptor.accept(incoming).await {
                    let mut socket = TcpStream::connect(backend_addr).await.unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut tls, &mut socket).await;
                }
            });
        }
    });
    let transport = IrohTransport::new(caller);
    let tunnel = transport.local_tunnel(route).await.unwrap();

    let ca = cert.cert.pem();
    let mut deltas = Vec::new();
    let reply = stream_text_via_local_tunnel(
        caller_dir.path(),
        origin,
        tunnel.address(),
        "World transport check",
        ca.as_bytes(),
        |delta| {
            println!("Received delta: {delta:?}");
            deltas.push(delta.to_owned());
            true
        },
    )
    .await
    .unwrap();
    assert_eq!(deltas, ["Hello ", "World"]);
    assert_eq!(reply.texts, ["Hello World"]);
    println!("Receiver reply: {}", reply.texts.join("\n"));
    let wrong_name = stream_text_via_local_tunnel(
        caller_dir.path(),
        "https://another.nexus.invalid",
        tunnel.address(),
        "World transport check",
        ca.as_bytes(),
        |_| true,
    )
    .await;
    assert!(wrong_name.unwrap_err().contains("remote Agent Card"));
    let denial = stream_text_via_local_tunnel(
        unknown_dir.path(),
        origin,
        tunnel.address(),
        "World transport check",
        ca.as_bytes(),
        |_| true,
    )
    .await;
    assert!(denial.unwrap_err().contains("authorized"));
    revoked.store(true, Ordering::SeqCst);
    let denial = stream_text_via_local_tunnel(
        caller_dir.path(),
        origin,
        tunnel.address(),
        "World transport check",
        ca.as_bytes(),
        |_| true,
    )
    .await;
    assert!(denial.unwrap_err().contains("authorized"));
    blocked_transport.store(true, Ordering::SeqCst);
    let denial = stream_text_via_local_tunnel(
        caller_dir.path(),
        origin,
        tunnel.address(),
        "World transport check",
        ca.as_bytes(),
        |_| true,
    )
    .await;
    assert!(denial.unwrap_err().contains("remote Agent Card"));
}
