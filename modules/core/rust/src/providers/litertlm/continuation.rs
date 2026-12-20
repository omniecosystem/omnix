//! Bounded exact overlap removal at a provider-initiated text continuation.
//! Never rewrites prose, strips formatting, or guesses semantic equivalence.
#[derive(Default)]
pub(super) struct Joiner {
    previous: String,
    pending: String,
    decided: bool,
    pub text: String,
}
impl Joiner {
    pub fn new(previous: &str) -> Self {
        let start = previous.len().saturating_sub(1024);
        let start = (start..=previous.len())
            .find(|index| previous.is_char_boundary(*index))
            .unwrap();
        Self {
            previous: previous[start..].into(),
            ..Self::default()
        }
    }
    pub fn push(&mut self, delta: &str) -> String {
        if self.decided {
            self.text.push_str(delta);
            return delta.into();
        }
        self.pending.push_str(delta);
        // Buffer only while the new prefix could be an exact repeated suffix.
        // Ordinary new text is forwarded immediately, not held for a whole turn.
        if self.previous.char_indices().any(|(index, _)| {
            let suffix = &self.previous[index..];
            suffix.len() >= 16 && suffix.starts_with(&self.pending)
        }) {
            return String::new();
        }
        self.finish()
    }
    pub fn finish(&mut self) -> String {
        if self.decided {
            return String::new();
        }
        let overlap = self
            .previous
            .char_indices()
            .filter_map(|(index, _)| {
                let suffix = &self.previous[index..];
                (suffix.len() >= 16 && self.pending.starts_with(suffix)).then_some(suffix.len())
            })
            .max()
            .unwrap_or(0);
        self.decided = true;
        let delta = self.pending.split_off(overlap);
        self.pending.clear();
        self.text.push_str(&delta);
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_repeated_suffix_is_removed_across_arbitrary_chunk_boundaries() {
        let mut join = Joiner::new("A story. The city did not sit upon");
        assert_eq!(join.push("The city did "), "");
        assert_eq!(join.push("not sit upon"), "");
        assert_eq!(
            join.push(" any familiar surface."),
            " any familiar surface."
        );
        assert_eq!(join.finish(), "");
        assert_eq!(join.text, " any familiar surface.");
    }
    #[test]
    fn genuinely_new_text_is_not_delayed_and_short_repetition_is_preserved() {
        for (previous, next) in [
            ("a soft,", " warm blanket."),
            ("Go go", "go again"),
            ("An existing sentence here", "A different sentence"),
        ] {
            let mut join = Joiner::new(previous);
            assert_eq!(join.push(next), next);
            assert_eq!(join.text, next);
        }
    }
    #[test]
    fn mismatch_unicode_and_end_of_stream_preserve_actual_generated_text() {
        let mut join = Joiner::new("The city did not sit upon");
        assert_eq!(join.push("The city did "), "");
        assert_eq!(join.push("something else"), "The city did something else");
        let mut join = Joiner::new(&"é".repeat(600));
        assert_eq!(join.push("More text."), "More text.");
        let mut join = Joiner::new("The city did not sit upon");
        assert_eq!(join.push("The city did"), "");
        assert_eq!(join.finish(), "The city did");
    }
}
