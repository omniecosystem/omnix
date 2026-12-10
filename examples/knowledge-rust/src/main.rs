use omnix_knowledge::{
    qdrant::QdrantKnowledgeStore, text::TextChunkOptions, AccessScope, Embedder, EmbeddingProfile,
    KnowledgeError, KnowledgeIndex, Record, SearchOptions, Source,
};

struct FixtureEmbedder;

impl Embedder for FixtureEmbedder {
    fn profile(&self) -> Result<EmbeddingProfile, KnowledgeError> {
        Ok(EmbeddingProfile {
            id: "knowledge-sdk-example-v1".into(),
            dimension: 2,
        })
    }

    fn embed_document(&self, text: &str) -> Result<Vec<f32>, KnowledgeError> {
        Ok(if text.to_lowercase().contains("handover") {
            vec![1.0, 0.0]
        } else {
            vec![0.0, 1.0]
        })
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>, KnowledgeError> {
        self.embed_document(text)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let embedder = FixtureEmbedder;
    let profile = embedder.profile()?;
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Pass an absolute index path")?;
    let path = std::path::Path::new(&path);
    let open = || {
        KnowledgeIndex::open(
            QdrantKnowledgeStore::open(path, profile.clone())?,
            profile.clone(),
        )
    };
    if !path.is_absolute() {
        return Err("The index path must be absolute".into());
    }
    {
        let mut index = open()?;
        for (id, title, content) in [
            (
                "dock-policy",
                "Copper Dock",
                "The handover is due on 18 March.",
            ),
            (
                "recipe",
                "Strawberry smoothie",
                "Blend strawberries with yogurt.",
            ),
        ] {
            let document = Record {
                id: id.into(),
                document_id: id.into(),
                content: content.into(),
                source: Source {
                    title: title.into(),
                    location: Some("page 1".into()),
                },
                public: true,
            };
            index.replace_text_document(
                document,
                &embedder,
                TextChunkOptions::default(),
                || false,
            )?;
        }
    }

    let index = open()?;
    let hits = index.search_text(
        "When is the handover due?",
        &embedder,
        SearchOptions {
            top_k: 1,
            threshold: 0.5,
            scope: AccessScope::PublicOnly,
        },
    )?;
    let hit = hits.first().ok_or("No relevant passage")?;
    if hit.record.document_id != "dock-policy" {
        return Err("Expected the Copper Dock policy".into());
    }
    println!(
        "{} / {}: {}",
        hit.record.source.title,
        hit.record
            .source
            .location
            .as_deref()
            .unwrap_or("unknown location"),
        hit.record.content
    );
    Ok(())
}
