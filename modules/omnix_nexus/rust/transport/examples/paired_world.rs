//! Developer probe for a disposable, already-paired receiver and its public CA.

use std::{error::Error, fs, path::PathBuf};

use omnix_nexus_transport::client::{enroll, stream};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let [directory, origin, authority, question] = std::env::args_os()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| {
            "usage: paired_world <disposable-identity> <local-origin> <paired-ca.pem> <text>"
        })?;
    let directory = PathBuf::from(directory);
    let ca = fs::read(authority)?;
    let origin = origin.to_str().ok_or("expected a local HTTPS origin")?;
    let question = question.to_str().ok_or("expected a question")?;
    let offer = enroll(&directory, origin, &ca).await?;
    println!("World endpoint bound");
    let reply = stream(&directory, offer, question, &ca, |delta| {
        println!("delta: {delta}");
        true
    })
    .await?;
    println!("reply: {}", reply.texts.join("\n"));
    Ok(())
}
