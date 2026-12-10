// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Serve one explicitly selected public text file through A2A.
use std::{
    env, fs,
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use omnix_core::litertlm_embedding::LiteRtLmEmbeddingModel;
use omnix_knowledge::{
    core::OwnedCoreEmbedder, qdrant::QdrantKnowledgeStore, text::TextChunkOptions, AccessScope,
    Embedder, KnowledgeIndex, Record, SearchOptions, Source,
};
use omnix_nexus::a2a::public::{public_text_router, TextAgentInfo};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(Into::into).collect();
    let [runtime, model, public_file] = args.as_slice() else {
        return Err("Pass three paths: LITERT_RUNTIME EMBEDDING_MODEL PUBLIC_TEXT_FILE".into());
    };
    let content = fs::read_to_string(public_file)?;
    let title = public_file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Missing UTF-8 file name")?;
    let embedder = OwnedCoreEmbedder::new(unsafe {
        // The operator supplies the trusted, verified SDK runtime and model.
        LiteRtLmEmbeddingModel::from_library(runtime, model)?
    });
    let profile = embedder.profile()?;
    // Give the public process its own corpus on every startup.
    let temporary = tempfile::tempdir()?;
    let mut index = KnowledgeIndex::open(
        QdrantKnowledgeStore::open(temporary.path(), profile.clone())?,
        profile,
    )?;
    index.replace_text_document(
        Record {
            id: "public-reference".into(),
            document_id: "public-reference".into(),
            source: Source {
                title: title.into(),
                location: None,
            },
            content,
            public: true,
        },
        &embedder,
        TextChunkOptions::default(),
        || false,
    )?;
    let knowledge = Arc::new(Mutex::new((index, embedder)));
    let port = env::var("AGENT_PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let address = listener.local_addr()?;
    let origin = env::var("AGENT_PUBLIC_ORIGIN").unwrap_or_else(|_| format!("http://{address}"));
    let router = public_text_router(
        &origin,
        env!("CARGO_PKG_VERSION"),
        TextAgentInfo {
            name: "Public documentation agent".into(),
            description: "Answers from a published document and identifies its source.".into(),
            skill_id: "public-document-search".into(),
            skill_name: "Search public documentation".into(),
            skill_description:
                "Retrieve an attributed passage from the publisher's public documentation.".into(),
        },
        move |question| {
            let knowledge = Arc::clone(&knowledge);
            async move {
                tokio::task::spawn_blocking(move || {
                    let guard = knowledge
                        .try_lock()
                        .map_err(|_| "Knowledge lookup is busy".to_string())?;
                    let (index, embedder) = &*guard;
                    let results = index
                        .search_text(
                            &question,
                            embedder,
                            SearchOptions {
                                top_k: 1,
                                threshold: 0.25,
                                scope: AccessScope::PublicOnly,
                            },
                        )
                        .map_err(|error| error.to_string())?;
                    let Some(hit) = results.first() else {
                        return Ok(
                            "I couldn't find a relevant passage in this public document.".into(),
                        );
                    };
                    let source = &hit.record.source;
                    let location = source.location.as_deref().unwrap_or("full document");
                    Ok(format!(
                        "{}\n\nSource: {} ({})",
                        hit.record.content, source.title, location
                    ))
                })
                .await
                .map_err(|error| error.to_string())?
            }
        },
    )?;
    println!("Listening on {address}");
    axum::serve(listener, router).await?;
    Ok(())
}
