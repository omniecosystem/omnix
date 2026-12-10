#![cfg(feature = "a2a")]

use std::time::Duration;

use omnix_nexus::a2a::{node::TextAgentInfo, public::public_text_router};
use serde_json::{json, Value};

#[tokio::test]
async fn public_agent_card_and_message_work_over_http() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let info = TextAgentInfo {
        name: "Store information".into(),
        description: "Public store policies".into(),
        skill_id: "policies".into(),
        skill_name: "Store policies".into(),
        skill_description: "Read the store's public policies".into(),
    };
    let router = public_text_router(&origin, "2.3.4", info, |question| async move {
        if question == "fail" {
            return Err("internal credential or diagnostic".into());
        }
        Ok(format!("Policy answer for: {question}"))
    })
    .unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let card: Value = http
        .get(format!("{origin}/.well-known/agent-card.json"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let interface = &card["supportedInterfaces"][0];
    let endpoint = interface["url"].as_str().unwrap();
    assert_eq!(endpoint, format!("{origin}/a2a"));
    assert_eq!(interface["protocolBinding"], "JSONRPC");
    assert_eq!(interface["protocolVersion"], "1.0");
    assert_eq!(card["skills"][0]["id"], "policies");
    assert_eq!(card["version"], "2.3.4");
    assert!(card.get("securityRequirements").is_none());

    let send = |method, text: String| {
        http.post(endpoint).header("A2A-Version", "1.0").json(&json!({
            "jsonrpc": "2.0", "id": "test", "method": method,
            "params": {
                "metadata": { "skillId": "policies" },
                "message": { "messageId": "m", "role": "ROLE_USER", "parts": [{ "text": text }] }
            }
        }))
    };
    let response: Value = send("SendMessage", "shipping".into())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(response["id"], "test");
    assert_eq!(response["result"]["message"]["role"], "ROLE_AGENT");
    assert_eq!(
        response["result"]["message"]["parts"][0]["text"],
        "Policy answer for: shipping"
    );
    assert!(response["result"].get("task").is_none());

    for (method, text, error) in [
        ("GetTask", String::new(), -32601),
        ("SendMessage", "x".repeat(2049), -32602),
        ("SendMessage", "x".repeat(17 * 1024), -32600),
        ("SendMessage", "fail".into(), -32603),
    ] {
        let response: Value = send(method, text)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(response["error"]["code"], error);
        assert!(!response.to_string().contains("internal credential"));
    }
    server.abort();
}
