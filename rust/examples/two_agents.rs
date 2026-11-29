//! Two-process A2A demonstration using the official Rust client and server.
//!
//! Intentionally bound to loopback. The default mode uses a copied demo token;
//! the opt-in paired-key mode pins peer keys for public Knowledge only. Neither
//! mode implements production pairing or transport. Answers are public demo
//! data. The native Flutter example demonstrates actual Knowledge integration.

use std::{
    collections::HashMap,
    io::BufRead,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use a2a::{
    AgentCapabilities, AgentCard, AgentInterface, AgentSkill, HttpAuthSecurityScheme, Message,
    Part, PartContent, Role, SecurityScheme, SendMessageRequest, SendMessageResponse,
    TRANSPORT_PROTOCOL_JSONRPC,
};
use a2a_client::{
    agent_card::AgentCardResolver, auth::AuthInterceptor, jsonrpc::JsonRpcTransportFactory,
    A2AClientFactory,
};
use a2a_server::{
    DefaultRequestHandler, InMemoryTaskStore, RequestAuthorizer, ServiceParams, StaticAgentCard,
};
use futures::future::BoxFuture;
use omnix::nexus::a2a::{
    demo_auth::DemoBearerAuthorizer,
    node::{
        paired_text_router_async_with_access, request_pairing, send_text_with_trusted_ca,
        stream_text_with_trusted_ca, TextAgentInfo,
    },
    paired_auth::{PairedNodeAuthorizer, PeerRegistry, SigningIdentity},
    pairing::PairingInvite,
    AsyncTextSource, CallerVerifier, KnowledgeAgent, KnowledgeSource, VerifiedCaller,
};
use omnix_system as omnix;
use url::Url;

const BASE_URL: &str = "http://127.0.0.1:46137";

struct PublicKnowledge;

type HostReply = Result<String, String>;
type TextUpdates = Arc<dyn Fn(String) + Send + Sync>;
struct HostRequest {
    id: uuid::Uuid,
    reply: tokio::sync::oneshot::Sender<HostReply>,
    updates: TextUpdates,
}
type PendingHostReply = Mutex<Option<HostRequest>>;

#[derive(Default)]
struct LiveSample {
    count: AtomicUsize,
    host: Option<Arc<PendingHostReply>>,
}

impl AsyncTextSource for LiveSample {
    fn supports_streaming(&self) -> bool {
        self.host.is_some()
    }

    fn respond(
        &self,
        caller: String,
        question: String,
    ) -> BoxFuture<'static, Result<String, String>> {
        self.respond_with_updates(caller, question, Arc::new(|_| {}))
    }

    fn respond_with_updates(
        &self,
        caller: String,
        question: String,
        updates: TextUpdates,
    ) -> BoxFuture<'static, Result<String, String>> {
        let count = self.count.fetch_add(1, Ordering::Relaxed) + 1;
        let host = self.host.clone();
        Box::pin(async move {
            if let Some(host) = host {
                if !question
                    .trim()
                    .eq_ignore_ascii_case("Nexus connection check")
                {
                    let id = uuid::Uuid::new_v4();
                    let (send, receive) = tokio::sync::oneshot::channel();
                    {
                        let mut pending = host.lock().map_err(|_| "Host unavailable")?;
                        if pending
                            .as_ref()
                            .is_some_and(|entry| !entry.reply.is_closed())
                        {
                            return Err(
                                "The PC is already generating a reply. Try again when it finishes."
                                    .into(),
                            );
                        }
                        *pending = Some(HostRequest {
                            id,
                            reply: send,
                            updates,
                        });
                    }
                    println!(
                        "NEXUS_TEXT {}",
                        serde_json::json!({ "id": id.to_string(), "peer": caller, "text": question })
                    );
                    let result = tokio::time::timeout(Duration::from_secs(95), receive).await;
                    if let Ok(mut pending) = host.lock() {
                        if pending.as_ref().is_some_and(|entry| entry.id == id) {
                            pending.take();
                        }
                    }
                    return result
                        .map_err(|_| "The PC took too long to finish this request.")?
                        .map_err(|_| "The PC model is unavailable.")?;
                }
            }
            let question = question.trim().trim_end_matches('?').to_ascii_lowercase();
            let reply = if question.contains("northstar") && question.contains("deadline") {
                "The deadline is 18 December 2026 (Northstar handover, line 4; sample data).".into()
            } else if question.contains("time") || question.contains("connection") {
                let seconds = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|_| "PC clock unavailable")?
                    .as_secs()
                    % 86400;
                format!("Your PC answered over Nexus Local at {:02}:{:02}:{:02} UTC. This is request {} in this session.", seconds / 3600, seconds / 60 % 60, seconds % 60, count)
            } else if question.contains("requests") {
                format!(
                    "Your PC has answered {count} request{} in this session, including this one.",
                    if count == 1 { "" } else { "s" }
                )
            } else {
                "This preview can read the PC clock, count requests in this session, or look up the sample Northstar deadline.".into()
            };
            Ok(reply)
        })
    }
}

#[derive(Clone)]
enum ExampleAuth {
    Demo(DemoBearerAuthorizer),
    Paired(PairedNodeAuthorizer),
}

impl RequestAuthorizer for ExampleAuth {
    fn authorize(
        &self,
        params: &ServiceParams,
        task_id: Option<&str>,
    ) -> Result<(), a2a::A2AError> {
        match self {
            Self::Demo(auth) => auth.authorize(params, task_id),
            Self::Paired(auth) => auth.authorize(params, task_id),
        }
    }
}

impl CallerVerifier for ExampleAuth {
    fn verify(&self, params: &ServiceParams) -> Result<String, a2a::A2AError> {
        match self {
            Self::Demo(auth) => auth.verify(params),
            Self::Paired(auth) => auth.verify(params),
        }
    }
}

impl KnowledgeSource for PublicKnowledge {
    fn answer(&self, caller: &VerifiedCaller, question: &str) -> Result<String, String> {
        println!(
            "Received A2A knowledge request from {}: {question}",
            caller.id()
        );
        // The A2A verifier has already established this caller. This source
        // only serves the same small public facts in either auth mode.
        let answer = match question.trim().to_ascii_lowercase().as_str() {
            "what is omnixus?" => {
                "Omnixus explores collaboration between independently controlled AI nodes.".into()
            }
            "what is a2a?" => {
                "Agent2Agent (A2A) defines how agents exchange messages, tasks, and results.".into()
            }
            "what is the deadline in the northstar handover?" => {
                "The deadline is 18 December 2026 (Northstar handover, line 4; sample data).".into()
            }
            _ => return Err("resource not available to this caller".into()),
        };
        Ok(answer)
    }
}

fn validated_base_url(input: &str) -> Result<Url, Box<dyn std::error::Error>> {
    let url = Url::parse(input)?;
    if url.as_str().trim_end_matches('/') != BASE_URL && url.scheme() != "https" {
        return Err("remote A2A URL must use HTTPS".into());
    }
    if url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("A2A URL must be an origin without path, query, or credentials".into());
    }
    Ok(url)
}

fn agent_card(public_url: &Url, paired: bool) -> AgentCard {
    let scheme_name = if paired { "pairedProof" } else { "demoBearer" };
    let scheme_description = if paired {
        "Short-lived signed proof from an explicitly allowed peer key."
    } else {
        "Local demo credential only; not durable node identity."
    };
    AgentCard {
        name: "Omnixus public knowledge demo".into(),
        description: "Answers public demo questions through A2A.".into(),
        version: a2a::VERSION.into(),
        provider: None,
        capabilities: AgentCapabilities {
            streaming: Some(false),
            push_notifications: Some(false),
            extensions: None,
            extended_agent_card: None,
        },
        skills: vec![AgentSkill {
            id: "public_knowledge".into(),
            name: "Public knowledge".into(),
            description: "Answers public demo questions about Omnixus and A2A.".into(),
            tags: vec!["knowledge".into()],
            examples: Some(vec!["What is Omnixus?".into()]),
            input_modes: None,
            output_modes: None,
            security_requirements: None,
        }],
        default_input_modes: vec!["text/plain".into()],
        default_output_modes: vec!["text/plain".into()],
        supported_interfaces: vec![AgentInterface::new(
            format!("{}/jsonrpc", public_url.as_str().trim_end_matches('/')),
            TRANSPORT_PROTOCOL_JSONRPC,
        )],
        security_schemes: Some(HashMap::from([(
            scheme_name.into(),
            SecurityScheme::HttpAuth(HttpAuthSecurityScheme {
                scheme: "bearer".into(),
                description: Some(scheme_description.into()),
                bearer_format: None,
            }),
        )])),
        security_requirements: Some(vec![HashMap::from([(scheme_name.into(), vec![])])]),
        documentation_url: None,
        icon_url: None,
        signatures: None,
    }
}

fn validate_card_origin(card: &AgentCard, base_url: &Url) -> Result<(), &'static str> {
    let has_jsonrpc = card.supported_interfaces.iter().any(|interface| {
        interface.protocol_binding == TRANSPORT_PROTOCOL_JSONRPC
            && Url::parse(&interface.url).is_ok_and(|url| url.origin() == base_url.origin())
    });
    let all_same_origin = card.supported_interfaces.iter().all(|interface| {
        Url::parse(&interface.url).is_ok_and(|url| url.origin() == base_url.origin())
    });
    if has_jsonrpc && all_same_origin {
        Ok(())
    } else {
        Err("Agent Card points to an unexpected origin; refusing to send token")
    }
}

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let public_url = validated_base_url(
        &std::env::var("OMNIXUS_DEMO_PUBLIC_URL").unwrap_or_else(|_| BASE_URL.into()),
    )?;
    let port = std::env::var("OMNIXUS_DEMO_LOOPBACK_PORT")
        .map(|value| value.parse::<u16>())
        .unwrap_or(Ok(46137))?;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    let listener_address = listener.local_addr()?;
    if let Ok(invite) = std::env::var("OMNIXUS_DEMO_PAIR_INVITE") {
        let directory =
            PathBuf::from(std::env::var_os("OMNIXUS_NODE_DIR").ok_or("missing node directory")?);
        let pairing_endpoint = public_url.as_str().trim_end_matches('/').to_owned();
        let pairing = Arc::new(PairingInvite::new(
            pairing_endpoint.clone(),
            &invite,
            |key| println!("NEXUS_PENDING {key}"),
        )?);
        let grant_file = std::env::var_os("OMNIXUS_DEMO_TEXT_GRANT").map(PathBuf::from);
        let saved_key = match grant_file.as_ref().map(std::fs::read_to_string).transpose() {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if saved_key
            .as_ref()
            .is_some_and(|key| key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return Err("invalid saved peer key".into());
        }
        let enrolling = saved_key.is_none();
        let access = Arc::clone(&pairing);
        let host = std::env::var_os("OMNIXUS_DEMO_TEXT_HOST")
            .map(|_| Arc::new(PendingHostReply::default()));
        let mut info = TextAgentInfo {
            name: "OmniAsk PC sample".into(),
            description:
                "Answers live connection checks and public sample questions after approval.".into(),
            skill_id: "connection-check".into(),
            skill_name: "Connection check".into(),
            skill_description: "Reads the receiver clock and counts requests in this session."
                .into(),
        };
        if host.is_some() {
            info.name = "OmniAsk on Windows".into();
            info.description =
                "Answers independent text requests with the local model after approval.".into();
            info.skill_id = "local-model-text".into();
            info.skill_name = "Local model text".into();
            info.skill_description =
                "Generates one text reply without access to documents or tools.".into();
        }
        let mut router = paired_text_router_async_with_access(
            &directory,
            &pairing_endpoint,
            info,
            LiveSample {
                host: host.clone(),
                ..Default::default()
            },
            move |key| saved_key.as_deref() == Some(key) || access.permits(key),
        )?;
        if enrolling {
            router = router.merge(Arc::clone(&pairing).router());
        }
        let ca_path = directory.join("receiver-ca.der");
        if let Ok(ca) = std::fs::read(ca_path) {
            router = router.route(
                "/nexus/ca",
                axum::routing::get(move || async move {
                    (
                        [(axum::http::header::CONTENT_TYPE, "application/pkix-cert")],
                        ca,
                    )
                }),
            );
        }
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if let Some(key) = line.strip_prefix("APPROVE ") {
                    if pairing.approve_with(key, || {
                        let Some(path) = &grant_file else { return true };
                        let temporary = path.with_extension("pending");
                        std::fs::write(&temporary, key)
                            .and_then(|_| std::fs::rename(temporary, path))
                            .is_ok()
                    }) {
                        println!("NEXUS_APPROVED {key}");
                    }
                } else if let (Some(host), Some((kind, json))) = (&host, line.split_once(' ')) {
                    if kind != "TEXT_REPLY" && kind != "TEXT_DELTA" {
                        continue;
                    }
                    let Ok(packet) = serde_json::from_str::<serde_json::Value>(json) else {
                        continue;
                    };
                    let Some(id) = packet["id"]
                        .as_str()
                        .and_then(|id| uuid::Uuid::parse_str(id).ok())
                    else {
                        continue;
                    };
                    let Ok(mut pending) = host.lock() else {
                        continue;
                    };
                    if pending.as_ref().is_some_and(|entry| entry.id == id) {
                        if kind == "TEXT_DELTA" {
                            if let (Some(entry), Some(text)) =
                                (pending.as_ref(), packet["text"].as_str())
                            {
                                (entry.updates)(text.to_owned());
                            }
                            continue;
                        }
                        let sender = pending.take().unwrap().reply;
                        let reply = match (packet["text"].as_str(), packet["error"].as_str()) {
                            (Some(text), None) => Ok(text.to_owned()),
                            (None, Some(error)) => Err(error.to_owned()),
                            _ => Err("Invalid reply from the PC model.".into()),
                        };
                        let _ = sender.send(reply);
                    }
                }
            }
            std::process::exit(0);
        });
        println!("A2A agent listening at http://{listener_address}");
        axum::serve(listener, router).await?;
        return Ok(());
    }
    if std::env::var_os("OMNIXUS_DEMO_EXIT_ON_STDIN_EOF").is_some() {
        std::thread::spawn(|| {
            let _ = std::io::Read::read(&mut std::io::stdin(), &mut [0]);
            std::process::exit(0);
        });
    }
    let node_dir = std::env::var_os("OMNIXUS_NODE_DIR");
    let paired = node_dir.is_some();
    let (auth, demo_token) = if let Some(node_dir) = node_dir {
        let node_dir = PathBuf::from(node_dir);
        let identity = SigningIdentity::load_from(&node_dir)?;
        let peers = PeerRegistry::load_from(&node_dir)?;
        println!("Paired node public key: {}", identity.public_key_hex());
        (
            ExampleAuth::Paired(PairedNodeAuthorizer::new(
                public_url.as_str().trim_end_matches('/').to_owned(),
                peers,
            )),
            None,
        )
    } else {
        let token = format!("{}{}", uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        (
            ExampleAuth::Demo(DemoBearerAuthorizer::new(
                token.clone(),
                "paired-demo-client".into(),
                true,
            )),
            Some(token),
        )
    };
    println!("Using static public demonstration answers");
    let source: Box<dyn KnowledgeSource> = Box::new(PublicKnowledge);
    let handler = Arc::new(
        DefaultRequestHandler::new(
            KnowledgeAgent::new(source, auth.clone()),
            InMemoryTaskStore::new(),
        )
        .with_authorizer(auth),
    );
    let app = axum::Router::new()
        .nest("/jsonrpc", a2a_server::jsonrpc::jsonrpc_router(handler))
        .merge(a2a_server::agent_card::agent_card_router(Arc::new(
            StaticAgentCard::new(agent_card(&public_url, paired)),
        )));
    println!("A2A agent listening at http://{listener_address}");
    println!("Advertised Agent Card: {public_url}.well-known/agent-card.json");
    if let Some(token) = demo_token {
        println!("Local demo token (copy to second terminal): {token}");
    } else {
        println!("Paired-key mode: only explicitly allowed public keys may query.");
    }
    println!("Public demo data only. Press Ctrl+C to stop.");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn ask(question: String) -> Result<(), Box<dyn std::error::Error>> {
    let base_url =
        validated_base_url(&std::env::var("OMNIXUS_DEMO_URL").unwrap_or_else(|_| BASE_URL.into()))?;
    if let Some(ca_file) = std::env::var_os("OMNIXUS_DEMO_CA_PEM") {
        let node_dir = PathBuf::from(
            std::env::var_os("OMNIXUS_NODE_DIR").ok_or("paired client identity required")?,
        );
        let ca = std::fs::read(ca_file)?;
        let reply = if std::env::var_os("OMNIXUS_DEMO_STREAM").is_some() {
            stream_text_with_trusted_ca(&node_dir, base_url.as_str(), &question, &ca, |delta| {
                println!("DELTA {}", serde_json::json!(delta));
                true
            })
            .await?
        } else {
            send_text_with_trusted_ca(&node_dir, base_url.as_str(), &question, &ca).await?
        };
        for text in reply.texts {
            println!("{text}");
        }
        return Ok(());
    }
    // No automatic redirects: neither card discovery nor the authenticated
    // request may silently move to a different endpoint.
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    let card = AgentCardResolver::new(Some(http.clone()))
        .resolve(base_url.as_str())
        .await?;
    validate_card_origin(&card, &base_url)?;
    println!("Discovered agent: {}", card.name);
    let token = if let Some(node_dir) = std::env::var_os("OMNIXUS_NODE_DIR") {
        let identity = SigningIdentity::load_from(&PathBuf::from(node_dir))?;
        identity.bearer_for(base_url.as_str().trim_end_matches('/'))?
    } else {
        let token = std::env::var("OMNIXUS_DEMO_TOKEN")
            .map_err(|_| "set OMNIXUS_DEMO_TOKEN to the token printed by the server")?;
        if token.trim().is_empty() {
            return Err("OMNIXUS_DEMO_TOKEN must not be empty".into());
        }
        token
    };
    let client = A2AClientFactory::builder()
        .no_defaults()
        .register(Arc::new(JsonRpcTransportFactory::new(Some(http))))
        .with_interceptor(Arc::new(AuthInterceptor::bearer(token)))
        .build()
        .create_from_card(&card)
        .await?;
    let response = match client
        .send_message(&SendMessageRequest {
            message: Message::new(Role::User, vec![Part::text(question)]),
            configuration: None,
            metadata: None,
            tenant: None,
        })
        .await
    {
        Ok(response) => response,
        Err(error) if error.message == "resource not available to this caller" => {
            println!("Access refused: {}", error.message);
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    match response {
        SendMessageResponse::Task(task) => {
            println!("A2A task: {} ({:?})", task.id, task.status.state);
            for artifact in task.artifacts.unwrap_or_default() {
                for part in artifact.parts {
                    if let PartContent::Text(text) = part.content {
                        println!("Answer artifact: {text}");
                    }
                }
            }
        }
        SendMessageResponse::Message(message) => {
            for part in message.parts {
                if let PartContent::Text(text) = part.content {
                    println!("A2A message: {text}");
                }
            }
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("identity") => {
            let dir = std::env::var_os("OMNIXUS_NODE_DIR")
                .ok_or("set OMNIXUS_NODE_DIR to a private directory outside the repository")?;
            let dir = PathBuf::from(dir);
            match (args.next().as_deref(), args.next(), args.next()) {
                (Some("init"), None, None) => {
                    let identity = SigningIdentity::create_in(&dir)?;
                    println!("Node public key: {}", identity.public_key_hex());
                    Ok(())
                }
                (Some("show"), None, None) => {
                    let identity = SigningIdentity::load_from(&dir)?;
                    println!("Node public key: {}", identity.public_key_hex());
                    Ok(())
                }
                (Some("allow"), Some(public_key), None) => {
                    PeerRegistry::allow_public(&dir, &public_key)?;
                    println!("Granted public Knowledge to {public_key}");
                    Ok(())
                }
                (Some("deny"), Some(public_key), None) => {
                    PeerRegistry::deny_public(&dir, &public_key)?;
                    println!("Revoked public Knowledge from {public_key}; restart serve to apply");
                    Ok(())
                }
                _ => Err("usage: two_agents identity init | show | allow <peer-public-key> | deny <peer-public-key>".into()),
            }
        }
        Some("serve") if args.next().is_none() => serve().await,
        Some("pair") if args.next().is_none() => {
            let directory = PathBuf::from(
                std::env::var_os("OMNIXUS_NODE_DIR").ok_or("missing node directory")?,
            );
            let origin = std::env::var("OMNIXUS_DEMO_URL")?;
            let invite = std::env::var("OMNIXUS_DEMO_PAIR_INVITE")?;
            let ca = std::fs::read(
                std::env::var_os("OMNIXUS_DEMO_CA_PEM").ok_or("missing receiver certificate")?,
            )?;
            let status = request_pairing(&directory, &origin, &invite, &ca).await?;
            println!(
                "{} {}",
                status.code,
                if status.approved {
                    "approved"
                } else {
                    "pending"
                }
            );
            Ok(())
        }
        Some("ask") => {
            let question = args.collect::<Vec<_>>().join(" ");
            if question.trim().is_empty() {
                return Err("provide a question after ask".into());
            }
            ask(question).await
        }
        _ => Err("usage: two_agents identity <command> | serve | pair | ask <question>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_demo_requires_https_and_simple_origin() {
        assert!(validated_base_url(BASE_URL).is_ok());
        assert!(validated_base_url("https://node.example.ts.net").is_ok());
        assert!(validated_base_url("http://node.example.ts.net").is_err());
        assert!(validated_base_url("https://node.example.ts.net/path").is_err());
        assert!(validated_base_url("https://user@node.example.ts.net").is_err());
    }

    #[test]
    fn agent_card_cannot_redirect_credential_to_another_origin() {
        let base = validated_base_url("https://node.example.ts.net").expect("valid base URL");
        let mut card = agent_card(&base, false);
        assert!(validate_card_origin(&card, &base).is_ok());
        card.supported_interfaces[0].url = "https://other.example.ts.net/jsonrpc".into();
        assert!(validate_card_origin(&card, &base).is_err());
    }
}
