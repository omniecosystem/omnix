use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
};

use omnix_nexus::a2a::public::{public_text_router, TextAgentInfo};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bind: SocketAddr = env::var("AGENT_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let local_address = listener.local_addr()?;
    let advertised_origin = match env::var("AGENT_PUBLIC_ORIGIN") {
        Ok(origin) => origin,
        Err(env::VarError::NotPresent) if local_address.ip() == Ipv4Addr::LOCALHOST => {
            format!("http://{local_address}")
        }
        Err(env::VarError::NotPresent) => {
            return Err("set AGENT_PUBLIC_ORIGIN when listening outside IPv4 loopback".into())
        }
        Err(error) => return Err(error.into()),
    };

    if !local_address.ip().is_loopback() && !advertised_origin.starts_with("https://") {
        return Err("a non-loopback listener requires an HTTPS public origin".into());
    }

    let info = TextAgentInfo {
        name: "Northstar Bikes Support".into(),
        description: "Answers public questions about Northstar Bikes shipping and returns.".into(),
        skill_id: "store-policy".into(),
        skill_name: "Shipping and returns".into(),
        skill_description: "Looks up the store's public shipping and returns policies.".into(),
    };
    let router = public_text_router(&advertised_origin, env!("CARGO_PKG_VERSION"), info, answer)?;
    println!("Listening on {local_address}");
    println!(
        "Agent Card: {}/.well-known/agent-card.json",
        advertised_origin.trim_end_matches('/')
    );
    axum::serve(listener, router).await?;
    Ok(())
}

async fn answer(question: String) -> Result<String, String> {
    const SHIPPING: &str = "Standard shipping takes 3–5 business days.";
    const RETURNS: &str = "Unused bikes can be returned within 30 days with proof of purchase.";
    let question = question.to_lowercase();
    let shipping = question.contains("ship") || question.contains("deliver");
    let returns = question.contains("return") || question.contains("refund");
    Ok(match (shipping, returns) {
        (true, true) => format!("{SHIPPING} {RETURNS}"),
        (true, false) => SHIPPING.into(),
        (false, true) => RETURNS.into(),
        (false, false) => {
            "I can answer questions about shipping and returns at Northstar Bikes.".into()
        }
    })
}
