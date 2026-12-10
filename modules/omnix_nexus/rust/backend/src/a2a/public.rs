//! Host a stateless, public A2A 1.0 skill over HTTPS.

use std::{future::Future, sync::Arc, time::Duration};

use a2a::{
    methods, AgentCapabilities, AgentCard, AgentInterface, AgentSkill, JsonRpcError, JsonRpcId,
    JsonRpcRequest, JsonRpcResponse, Message, Part, PartContent, Role, SendMessageRequest,
    SendMessageResponse, TRANSPORT_PROTOCOL_JSONRPC,
};
use a2a_server::{agent_card::agent_card_router, StaticAgentCard};
use axum::{
    extract::{rejection::JsonRejection, DefaultBodyLimit, State},
    http::HeaderMap,
    routing::post,
    Json, Router,
};
use tokio::sync::Semaphore;
use url::Host;

use super::node::origin;
pub use super::node::TextAgentInfo;

/// JSON-RPC route advertised by the public Agent Card.
pub const PUBLIC_TEXT_PATH: &str = "/a2a";

const MAX_BODY_BYTES: usize = 16 * 1024;
const MAX_INPUT_BYTES: usize = 2048;
const MAX_OUTPUT_BYTES: usize = 16 * 1024;
const MAX_CONCURRENT_REPLIES: usize = 32;
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);

struct PublicText<F> {
    reply: F,
    skill_id: String,
    replies: Semaphore,
}

/// Builds an anonymous A2A 1.0 router for one public, read-only text skill.
///
/// The router serves the Agent Card at `/.well-known/agent-card.json` and accepts
/// `SendMessage` at [PUBLIC_TEXT_PATH]. Replies are standalone messages. The
/// router retains no conversation history and does not fetch URLs from messages.
/// Use a dedicated handler that can only read data intended for public access.
/// The host is responsible for HTTPS termination and ingress limits.
///
/// `advertised_origin` is the browser-visible HTTPS origin on port 443, or an
/// IPv4 loopback HTTP origin for local development. Handler errors are kept
/// private and returned to the caller as a generic failure.
/// The `agent_version` identifies the published agent independently of A2A 1.0.
pub fn public_text_router<F, Fut>(
    advertised_origin: &str,
    agent_version: &str,
    info: TextAgentInfo,
    reply: F,
) -> Result<Router, String>
where
    F: Fn(String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    let origin = origin(advertised_origin)?;
    if origin.scheme() == "https"
        && (!matches!(origin.host(), Some(Host::Domain(domain)) if domain.contains('.'))
            || origin.port_or_known_default() != Some(443))
    {
        return Err("a public agent requires an HTTPS hostname on port 443".into());
    }
    if agent_version.trim().is_empty() || agent_version.len() > 80 {
        return Err("public Agent Card version must contain 1–80 bytes".into());
    }
    for (value, limit) in [
        (&info.name, 120),
        (&info.description, 500),
        (&info.skill_id, 120),
        (&info.skill_name, 120),
        (&info.skill_description, 500),
    ] {
        if value.trim().is_empty() || value.len() > limit {
            return Err("public Agent Card fields must be present and within size limits".into());
        }
    }

    let state = Arc::new(PublicText {
        reply,
        skill_id: info.skill_id.clone(),
        replies: Semaphore::new(MAX_CONCURRENT_REPLIES),
    });
    let endpoint = origin.join(PUBLIC_TEXT_PATH).map_err(|e| e.to_string())?;
    let card = AgentCard {
        name: info.name,
        description: info.description,
        version: agent_version.into(),
        provider: None,
        capabilities: AgentCapabilities {
            streaming: Some(false),
            push_notifications: Some(false),
            extensions: None,
            extended_agent_card: None,
        },
        default_input_modes: vec!["text/plain".into()],
        default_output_modes: vec!["text/plain".into()],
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
        supported_interfaces: vec![AgentInterface::new(
            endpoint.as_str(),
            TRANSPORT_PROTOCOL_JSONRPC,
        )],
        security_schemes: None,
        security_requirements: None,
        documentation_url: None,
        icon_url: None,
        signatures: None,
    };

    Ok(Router::new()
        .route(PUBLIC_TEXT_PATH, post(send::<F, Fut>))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
        .merge(agent_card_router(Arc::new(StaticAgentCard::new(card)))))
}

async fn send<F, Fut>(
    State(state): State<Arc<PublicText<F>>>,
    headers: HeaderMap,
    request: Result<Json<JsonRpcRequest>, JsonRejection>,
) -> Json<JsonRpcResponse>
where
    F: Fn(String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    let Json(request) = match request {
        Ok(request) => request,
        Err(error) => {
            let (code, message) = match error {
                JsonRejection::JsonSyntaxError(_) => (-32700, "invalid JSON"),
                JsonRejection::BytesRejection(_) => {
                    (-32600, "request body unavailable or too large")
                }
                _ => (-32600, "expected a JSON-RPC request"),
            };
            return Json(rpc_error(JsonRpcId::Null, code, message));
        }
    };
    let id = request.id;
    let (code, reason) = match handle(
        &state,
        &headers,
        request.jsonrpc,
        request.method,
        request.params,
    )
    .await
    {
        Ok(result) => return Json(JsonRpcResponse::success(id, result)),
        Err(error) => error,
    };
    Json(rpc_error(id, code, reason))
}

async fn handle<F, Fut>(
    state: &PublicText<F>,
    headers: &HeaderMap,
    jsonrpc: String,
    method: String,
    params: Option<serde_json::Value>,
) -> Result<serde_json::Value, (i32, &'static str)>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    if jsonrpc != "2.0" {
        return Err((-32600, "unsupported JSON-RPC version"));
    }
    if headers
        .get("a2a-version")
        .is_some_and(|version| version != a2a::VERSION)
    {
        return Err((-32009, "supported A2A version is 1.0"));
    }
    if method != methods::SEND_MESSAGE {
        return Err((-32601, "only SendMessage is available"));
    }
    let request: SendMessageRequest = serde_json::from_value(params.unwrap_or_default())
        .map_err(|_| (-32602, "invalid SendMessage parameters"))?;
    if request.tenant.is_some()
        || request.message.role != Role::User
        || request.message.message_id.trim().is_empty()
        || request.message.task_id.is_some()
        || request.message.context_id.is_some()
        || request
            .message
            .reference_task_ids
            .as_ref()
            .is_some_and(|ids| !ids.is_empty())
        || request
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("skillId"))
            .is_some_and(|skill| skill.as_str() != Some(state.skill_id.as_str()))
    {
        return Err((
            -32602,
            "expected a standalone user message for the advertised skill",
        ));
    }
    let [part] = request.message.parts.as_slice() else {
        return Err((-32602, "expected one text part"));
    };
    let PartContent::Text(question) = &part.content else {
        return Err((-32005, "only text is supported"));
    };
    if question.len() > MAX_INPUT_BYTES || question.trim().is_empty() {
        return Err((-32602, "question must contain 1–2048 bytes of text"));
    }

    let _permit = state
        .replies
        .try_acquire()
        .map_err(|_| (-32000, "agent busy"))?;
    let answer = tokio::time::timeout(REPLY_TIMEOUT, async {
        (state.reply)(question.clone()).await
    })
    .await
    .map_err(|_| (-32000, "agent reply timed out"))?
    .map_err(|_| (-32603, "agent could not answer"))?;
    if answer.trim().is_empty() || answer.len() > MAX_OUTPUT_BYTES {
        return Err((-32603, "agent returned no usable reply"));
    }
    let reply = SendMessageResponse::Message(Message::new(Role::Agent, vec![Part::text(answer)]));
    serde_json::to_value(reply).map_err(|_| (-32603, "agent could not encode the reply"))
}

fn rpc_error(id: JsonRpcId, code: i32, message: &str) -> JsonRpcResponse {
    JsonRpcResponse::error(
        id,
        JsonRpcError {
            code,
            message: message.into(),
            data: None,
        },
    )
}
