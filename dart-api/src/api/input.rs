#[derive(Clone)]
pub enum InteractionInputKind {
    Text,
    Image,
    Audio,
}
#[derive(Clone)]
pub struct InteractionInputPart {
    pub kind: InteractionInputKind,
    pub text: Option<String>,
    pub bytes: Vec<u8>,
}

pub(super) fn into_host(
    parts: Vec<InteractionInputPart>,
) -> Vec<engine::api::input::InteractionInputPart> {
    use engine::api::input::{InteractionInputKind as Kind, InteractionInputPart as Part};
    parts
        .into_iter()
        .map(|part| Part {
            kind: match part.kind {
                InteractionInputKind::Text => Kind::Text,
                InteractionInputKind::Image => Kind::Image,
                InteractionInputKind::Audio => Kind::Audio,
            },
            text: part.text,
            bytes: part.bytes,
        })
        .collect()
}
