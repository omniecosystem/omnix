//! Paired A2A text endpoints with public-knowledge compatibility helpers.
//!
//! Hosts provide handlers, listener lifecycle and access policy. Client requests
//! discover the remote Agent Card; this module does not discover nearby peers
//! or infer remote action authority from incoming text.

use std::{collections::HashMap, net::SocketAddrV4, path::Path, sync::Arc, time::Duration};

use a2a::event::StreamResponse;
use a2a::{
    AgentCapabilities, AgentCard, AgentInterface, AgentSkill, HttpAuthSecurityScheme, Message,
    Part, PartContent, Role, SecurityScheme, SendMessageRequest, SendMessageResponse, TaskState,
    TRANSPORT_PROTOCOL_JSONRPC,
};
use a2a_client::{
    agent_card::AgentCardResolver, auth::AuthInterceptor, jsonrpc::JsonRpcTransportFactory,
    A2AClientFactory,
};
use a2a_server::{DefaultRequestHandler, InMemoryTaskStore, StaticAgentCard};
use futures::StreamExt;
use url::Url;

use super::{
    paired_auth::{PairedNodeAuthorizer, PeerRegistry, SigningIdentity},
    pairing::{PairingRequest, PairingStatus},
    AsyncKnowledgeSource, AsyncTextAgent, AsyncTextSource, KnowledgeAgent, KnowledgeSource,
};

/// The text artifacts returned by a completed A2A task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextReply {
    pub task_id: Option<String>,
    pub texts: Vec<String>,
}

/// Compatibility name for the public Knowledge demo.
pub type KnowledgeReply = TextReply;

pub(super) fn origin(input: &str) -> Result<Url, String> {
    let url = Url::parse(input).map_err(|_| "invalid A2A origin")?;
    let local = url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
    if (url.scheme() != "https" && !local)
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("A2A endpoint must be an HTTPS origin (or IPv4 loopback for tests)".into());
    }
    Ok(url)
}

/// Host-provided presentation of one text-capable A2A endpoint.
pub struct TextAgentInfo {
    pub name: String,
    pub description: String,
    pub skill_id: String,
    pub skill_name: String,
    pub skill_description: String,
}

fn public_knowledge_info() -> TextAgentInfo {
    TextAgentInfo {
        name: "Omnixus public knowledge node".into(),
        description: "Answers authorized public Knowledge requests through A2A.".into(),
        skill_id: "public_knowledge".into(),
        skill_name: "Public knowledge".into(),
        skill_description: "Requests public Knowledge from this node.".into(),
    }
}

fn paired_card(endpoint: &Url, info: TextAgentInfo, streaming: bool) -> AgentCard {
    AgentCard {
        name: info.name,
        description: info.description,
        version: a2a::VERSION.into(),
        provider: None,
        capabilities: AgentCapabilities {
            streaming: Some(streaming),
            push_notifications: Some(false),
            extensions: None,
            extended_agent_card: None,
        },
        skills: vec![AgentSkill {
            id: info.skill_id,
            name: info.skill_name,
            description: info.skill_description,
            tags: vec!["text".into()],
            examples: None,
            input_modes: None,
            output_modes: None,
            security_requirements: None,
        }],
        default_input_modes: vec!["text/plain".into()],
        default_output_modes: vec!["text/plain".into()],
        supported_interfaces: vec![AgentInterface::new(
            format!("{}/jsonrpc", endpoint.as_str().trim_end_matches('/')),
            TRANSPORT_PROTOCOL_JSONRPC,
        )],
        security_schemes: Some(HashMap::from([(
            "pairedProof".into(),
            SecurityScheme::HttpAuth(HttpAuthSecurityScheme {
                scheme: "bearer".into(),
                description: Some("Short-lived proof from an allowed peer key".into()),
                bearer_format: None,
            }),
        )])),
        security_requirements: Some(vec![HashMap::from([("pairedProof".into(), vec![])])]),
        documentation_url: None,
        icon_url: None,
        signatures: None,
    }
}

/// Constructs an A2A router for a host-provided public Knowledge source.
///
/// The host owns the listener and must advertise the origin clients actually
/// reach. HTTPS is required off-device. Peer grants are loaded at creation;
/// restart/rebuild the router after changing them. The in-memory task store
/// does not expose task history to remote peers.
pub fn paired_public_router<S: KnowledgeSource>(
    node_dir: &Path,
    advertised_origin: &str,
    source: S,
) -> Result<axum::Router, String> {
    let endpoint = origin(advertised_origin)?;
    SigningIdentity::load_from(node_dir).map_err(|_| "node identity unavailable")?;
    let grants = PeerRegistry::load_from(node_dir).map_err(|_| "peer grants unavailable")?;
    let auth = PairedNodeAuthorizer::new(endpoint.as_str().trim_end_matches('/').into(), grants);
    let handler = Arc::new(
        DefaultRequestHandler::new(
            KnowledgeAgent::new(source, auth.clone()),
            InMemoryTaskStore::new(),
        )
        .with_authorizer(auth),
    );
    Ok(axum::Router::new()
        .nest("/jsonrpc", a2a_server::jsonrpc::jsonrpc_router(handler))
        .merge(a2a_server::agent_card::agent_card_router(Arc::new(
            StaticAgentCard::new(paired_card(&endpoint, public_knowledge_info(), false)),
        ))))
}

/// Constructs the same paired A2A router for an asynchronous host lookup.
///
/// A Flutter host can supply a bridge to its Knowledge service. The transport
/// still verifies the peer before the callback is invoked. Grants are loaded
/// when the router is created and require a listener restart to change.
pub fn paired_public_router_async<S: AsyncKnowledgeSource>(
    node_dir: &Path,
    advertised_origin: &str,
    source: S,
) -> Result<axum::Router, String> {
    let grants = PeerRegistry::load_from(node_dir).map_err(|_| "peer grants unavailable")?;
    let allowed = grants
        .peers
        .into_iter()
        .filter(|peer| peer.public_knowledge)
        .map(|peer| peer.public_key)
        .collect::<std::collections::HashSet<_>>();
    paired_public_router_async_with_access(node_dir, advertised_origin, source, move |key| {
        allowed.contains(key)
    })
}

/// Builds the demo A2A Knowledge endpoint with access decided by the host.
///
/// Omnixus authenticates the signed peer key; the host-supplied predicate
/// decides whether that key may reach this particular endpoint. This does not
/// give the caller access to any other host resource or action.
pub fn paired_public_router_async_with_access<S: AsyncKnowledgeSource>(
    node_dir: &Path,
    advertised_origin: &str,
    source: S,
    permits: impl Fn(&str) -> bool + Send + Sync + 'static,
) -> Result<axum::Router, String> {
    paired_text_router_async_with_access(
        node_dir,
        advertised_origin,
        public_knowledge_info(),
        source,
        permits,
    )
}

/// Hosts one paired A2A text task with host-owned policy and presentation.
///
/// The authenticated public key is passed to the host; the host must decide
/// which data and effects, if any, are permitted. No action semantics are
/// inferred from the incoming text by this transport adapter.
pub fn paired_text_router_async_with_access<S: AsyncTextSource>(
    node_dir: &Path,
    advertised_origin: &str,
    info: TextAgentInfo,
    source: S,
    permits: impl Fn(&str) -> bool + Send + Sync + 'static,
) -> Result<axum::Router, String> {
    let endpoint = origin(advertised_origin)?;
    SigningIdentity::load_from(node_dir).map_err(|_| "node identity unavailable")?;
    let auth =
        PairedNodeAuthorizer::with_access(endpoint.as_str().trim_end_matches('/').into(), permits);
    let streaming = source.supports_streaming();
    let handler = Arc::new(
        DefaultRequestHandler::new(
            AsyncTextAgent::new(source, auth.clone()),
            InMemoryTaskStore::new(),
        )
        .with_authorizer(auth),
    );
    Ok(axum::Router::new()
        .nest("/jsonrpc", a2a_server::jsonrpc::jsonrpc_router(handler))
        .merge(a2a_server::agent_card::agent_card_router(Arc::new(
            StaticAgentCard::new(paired_card(&endpoint, info, streaming)),
        ))))
}

/// Sends one signed text request through the official A2A client.
///
/// The private key remains local. The Agent Card must advertise JSON-RPC only
/// on the contacted origin; redirects are disabled to avoid leaking a
/// signed proof to another endpoint. Each call signs a fresh request.
pub async fn send_text(
    node_dir: &Path,
    remote_origin: &str,
    text: &str,
) -> Result<TextReply, String> {
    send_text_with_http(
        node_dir,
        origin(remote_origin)?,
        text,
        None,
        None::<fn(&str) -> bool>,
    )
    .await
}

/// Sends a signed request directly to a paired HTTPS endpoint. Trusts only
/// the supplied certificate authority and still verifies the endpoint name.
/// The host must authenticate the certificate through its pairing channel
/// before calling this function. No system trust store changes are needed.
pub async fn send_text_with_trusted_ca(
    node_dir: &Path,
    remote_origin: &str,
    text: &str,
    ca_pem: &[u8],
) -> Result<TextReply, String> {
    let (endpoint, ca) = paired_endpoint(remote_origin, ca_pem)?;
    send_text_with_http(node_dir, endpoint, text, Some(ca), None::<fn(&str) -> bool>).await
}

/// Streams text updates from a compatible paired receiver, returning its final reply.
pub async fn stream_text_with_trusted_ca(
    node_dir: &Path,
    remote_origin: &str,
    text: &str,
    ca_pem: &[u8],
    update: impl FnMut(&str) -> bool,
) -> Result<TextReply, String> {
    let (endpoint, ca) = paired_endpoint(remote_origin, ca_pem)?;
    send_text_with_http(node_dir, endpoint, text, Some(ca), Some(update)).await
}

/// Sends a paired A2A request through a host-owned loopback tunnel.
/// The URL, TLS server name and signed audience remain the paired HTTPS origin.
/// The tunnel only supplies a socket address, and receives encrypted TLS bytes.
pub async fn stream_text_via_local_tunnel(
    node_dir: &Path,
    remote_origin: &str,
    tunnel: SocketAddrV4,
    text: &str,
    ca_pem: &[u8],
    update: impl FnMut(&str) -> bool,
) -> Result<TextReply, String> {
    let (endpoint, ca) = paired_endpoint(remote_origin, ca_pem)?;
    let Some(url::Host::Domain(name)) = endpoint.host() else {
        return Err("Nexus tunnel requires a DNS name for the paired HTTPS origin".into());
    };
    if !tunnel.ip().is_loopback() || tunnel.port() == 0 || endpoint.port().is_some() {
        return Err("Nexus tunnel requires loopback and a default-port HTTPS origin".into());
    }
    let http = http_builder(Some(ca), Duration::from_secs(110))
        .resolve(name, tunnel.into())
        .build()
        .map_err(|_| "A2A tunnel client unavailable")?;
    send_text_on_client(node_dir, endpoint, text, http, Some(update)).await
}

fn paired_endpoint(
    remote_origin: &str,
    ca_pem: &[u8],
) -> Result<(Url, reqwest::Certificate), String> {
    let endpoint = origin(remote_origin)?;
    if endpoint.scheme() != "https" {
        return Err("a paired certificate requires HTTPS".into());
    }
    let certificates = reqwest::Certificate::from_pem_bundle(ca_pem)
        .map_err(|_| "invalid paired certificate authority")?;
    let [ca] = certificates
        .try_into()
        .map_err(|_| "invalid paired certificate authority")?;
    Ok((endpoint, ca))
}

fn http_client(
    trusted_ca: Option<reqwest::Certificate>,
    timeout: Duration,
) -> Result<reqwest::Client, String> {
    http_builder(trusted_ca, timeout)
        .build()
        .map_err(|_| "A2A HTTP client unavailable".into())
}

fn http_builder(
    trusted_ca: Option<reqwest::Certificate>,
    timeout: Duration,
) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(timeout);
    match trusted_ca {
        Some(ca) => builder.no_proxy().tls_certs_only([ca]),
        None => builder,
    }
}

/// Requests or checks enrollment for this identity over the QR-authenticated HTTPS route.
pub async fn request_pairing(
    node_dir: &Path,
    remote_origin: &str,
    invite: &str,
    ca_pem: &[u8],
) -> Result<PairingStatus, String> {
    if invite.len() != 64 || !invite.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid pairing invitation".into());
    }
    let (endpoint, ca) = paired_endpoint(remote_origin, ca_pem)?;
    let identity = SigningIdentity::load_from(node_dir).map_err(|_| "node identity unavailable")?;
    let proof = identity
        .bearer_for(endpoint.as_str().trim_end_matches('/'))
        .map_err(|_| "could not sign pairing request")?;
    let response = http_client(Some(ca), Duration::from_secs(5))?
        .post(
            endpoint
                .join("/nexus/pair")
                .map_err(|_| "invalid pairing endpoint")?,
        )
        .bearer_auth(proof)
        .json(&PairingRequest {
            invite: invite.into(),
        })
        .send()
        .await
        .map_err(|_| "Could not reach the PC. Check that both devices are on the same network.")?;
    match response.status() {
        reqwest::StatusCode::OK => {
            let reply = response
                .json::<PairingStatus>()
                .await
                .map_err(|_| "Invalid pairing response")?;
            let key = identity.public_key_hex();
            if !reply.code.eq_ignore_ascii_case(&key[key.len() - 6..]) {
                return Err("Invalid pairing code from the PC".into());
            }
            Ok(reply)
        }
        reqwest::StatusCode::GONE => Err("This invite expired. Show a new QR on the PC.".into()),
        reqwest::StatusCode::CONFLICT => {
            Err("This invite is already in use. Show a new QR on the PC.".into())
        }
        _ => Err("The PC refused this pairing request. Show a new QR and try again.".into()),
    }
}

async fn send_text_with_http(
    node_dir: &Path,
    endpoint: Url,
    text: &str,
    trusted_ca: Option<reqwest::Certificate>,
    update: Option<impl FnMut(&str) -> bool>,
) -> Result<TextReply, String> {
    let timeout = Duration::from_secs(if trusted_ca.is_some() { 110 } else { 20 });
    let http = http_client(trusted_ca, timeout)?;
    send_text_on_client(node_dir, endpoint, text, http, update).await
}

async fn send_text_on_client(
    node_dir: &Path,
    endpoint: Url,
    text: &str,
    http: reqwest::Client,
    update: Option<impl FnMut(&str) -> bool>,
) -> Result<TextReply, String> {
    if text.trim().is_empty() || text.len() > 512 {
        return Err("text must contain 1 to 512 UTF-8 bytes".into());
    }
    let card = AgentCardResolver::new(Some(http.clone()))
        .resolve(endpoint.as_str())
        .await
        .map_err(|_| "could not discover the remote Agent Card")?;
    let same_origin = card.supported_interfaces.iter().all(|interface| {
        Url::parse(&interface.url).is_ok_and(|url| url.origin() == endpoint.origin())
    });
    let has_jsonrpc = card.supported_interfaces.iter().any(|interface| {
        interface.protocol_binding == TRANSPORT_PROTOCOL_JSONRPC
            && Url::parse(&interface.url).is_ok_and(|url| url.origin() == endpoint.origin())
    });
    if !same_origin || !has_jsonrpc {
        return Err("Agent Card points to an unexpected origin".into());
    }
    let identity = SigningIdentity::load_from(node_dir).map_err(|_| "node identity unavailable")?;
    let proof = identity
        .bearer_for(endpoint.as_str().trim_end_matches('/'))
        .map_err(|_| "could not sign A2A request")?;
    let client = A2AClientFactory::builder()
        .no_defaults()
        .register(Arc::new(JsonRpcTransportFactory::new(Some(http))))
        .with_interceptor(Arc::new(AuthInterceptor::bearer(proof)))
        .build()
        .create_from_card(&card)
        .await
        .map_err(|_| "could not connect to the A2A node")?;
    let request = SendMessageRequest {
        message: Message::new(Role::User, vec![Part::text(text.to_owned())]),
        configuration: None,
        metadata: None,
        tenant: None,
    };
    let failure = |error: a2a::A2AError| format!("A2A request failed: {}", error.message);
    let response = if let Some(mut update) =
        update.filter(|_| card.capabilities.streaming == Some(true))
    {
        let mut events = client
            .send_streaming_message(&request)
            .await
            .map_err(failure)?;
        loop {
            match events
                .next()
                .await
                .ok_or("The PC disconnected before the reply finished.")?
                .map_err(failure)?
            {
                StreamResponse::Task(task) if task.status.state.is_terminal() => {
                    break SendMessageResponse::Task(task)
                }
                StreamResponse::Message(message) => break SendMessageResponse::Message(message),
                StreamResponse::ArtifactUpdate(event) => {
                    for part in event.artifact.parts {
                        if let PartContent::Text(delta) = part.content {
                            if !update(&delta) {
                                return Err("Nexus request cancelled".into());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    } else {
        client.send_message(&request).await.map_err(failure)?
    };
    let (task_id, parts) = match response {
        SendMessageResponse::Task(task) if task.status.state == TaskState::Completed => (
            Some(task.id),
            task.artifacts
                .unwrap_or_default()
                .into_iter()
                .flat_map(|artifact| artifact.parts)
                .collect::<Vec<_>>(),
        ),
        SendMessageResponse::Message(message) => (None, message.parts),
        SendMessageResponse::Task(_) => return Err("A2A task did not complete".into()),
    };
    let texts = parts
        .into_iter()
        .filter_map(|part| match part.content {
            PartContent::Text(text) if !text.trim().is_empty() => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>();
    if texts.is_empty() {
        return Err("A2A response contains no text".into());
    }
    Ok(TextReply { task_id, texts })
}

/// Compatibility entry point for the public Knowledge demo.
pub async fn query_public_knowledge(
    node_dir: &Path,
    remote_origin: &str,
    question: &str,
) -> Result<KnowledgeReply, String> {
    send_text(node_dir, remote_origin, question).await
}
