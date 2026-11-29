use super::*;
use crate::{api::interaction::*, core::*};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Default)]
struct Behavior {
    calls: Arc<AtomicUsize>,
    entered: Option<mpsc::Sender<()>>,
    release: Arc<Mutex<Option<mpsc::Receiver<()>>>>,
    fail: bool,
}
struct Provider {
    descriptor: ProviderDescriptor,
    behavior: Behavior,
}
impl RuntimeProvider for Provider {
    fn descriptor(&self) -> &ProviderDescriptor {
        &self.descriptor
    }
    fn load(&self, _: &ModelRequest, _: &Path) -> Result<Box<dyn LoadedModel>, CoreError> {
        Ok(Box::new(Model(self.behavior.clone())))
    }
}
struct Model(Behavior);
impl LoadedModel for Model {
    fn provider_id(&self) -> &str {
        "test-host"
    }
    fn start_conversation(
        &self,
        _: ConversationOptions,
    ) -> Result<Box<dyn Conversation>, CoreError> {
        Ok(Box::new(Chat {
            behavior: self.0.clone(),
            history: vec![],
        }))
    }
}
struct Chat {
    behavior: Behavior,
    history: Vec<(String, String)>,
}
impl Conversation for Chat {
    fn send(&mut self, text: &str) -> Result<String, CoreError> {
        Ok(text.to_owned())
    }
    fn history(&mut self) -> Result<Vec<(String, String)>, CoreError> {
        Ok(self.history.clone())
    }
    fn restore_history(&mut self, messages: Vec<(String, String)>) -> Result<(), CoreError> {
        self.history = messages;
        Ok(())
    }
    fn send_message_events(
        &mut self,
        input: &CoreMessage,
        mut consume: Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        cancel: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<StreamOutcome, CoreError> {
        self.behavior.calls.fetch_add(1, Ordering::Relaxed);
        if let Some(entered) = &self.behavior.entered {
            entered.send(()).unwrap();
        }
        if let Some(release) = self.behavior.release.lock().unwrap().take() {
            release.recv().unwrap();
        }
        if self.behavior.fail {
            return Err(CoreError::BackendFailure("test-failure".into()));
        }
        for event in [
            ConversationDelta::Reasoning("reason".into()),
            ConversationDelta::Progress(RecoveryPhase::ResumingResponse),
            ConversationDelta::Text("Réponse 🦀".into()),
        ] {
            if cancel.load(Ordering::Acquire) || !consume(event) {
                return Ok(StreamOutcome::Cancelled);
            }
        }
        self.history.push(("user".into(), input.text_only()?));
        self.history.push(("assistant".into(), "Réponse 🦀".into()));
        Ok(StreamOutcome::Completed)
    }
}
struct Fixture {
    _directory: tempfile::TempDir,
    engine: u64,
    session: u64,
}
impl Fixture {
    fn new(behavior: Behavior) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fake.litertlm");
        std::fs::write(&path, b"LITERTLM").unwrap();
        let mut registry = RuntimeRegistry::default();
        registry
            .register(Box::new(Provider {
                behavior,
                descriptor: ProviderDescriptor {
                    priority: 0,
                    id: "test-host".into(),
                    formats: [ModelFormat::LiteRtLm].into(),
                    platforms: [TargetPlatform::Windows, TargetPlatform::Android].into(),
                    input_modalities: [InputModality::Text].into(),
                    thinking: false,
                    tools: false,
                },
            }))
            .unwrap();
        let engine =
            crate::api::interaction::native::test_engine(crate::session::Omnix::new(registry));
        let session = interaction_open(engine, path.to_str().unwrap().into(), None, 128).unwrap();
        Self {
            _directory: directory,
            engine,
            session,
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = interaction_close_session(self.session);
        let _ = interaction_close_engine(self.engine);
    }
}
#[test]
fn streams_all_channels_and_restores_existing_history_envelopes() {
    let fixture = Fixture::new(Behavior::default());
    let events = Arc::new(Mutex::new(vec![]));
    let updates = events.clone();
    interaction_prepare(fixture.session).unwrap();
    stream_message(
        fixture.session,
        &CoreMessage::text("question"),
        KnowledgeUse::Disabled,
        Box::new(move |event| {
            updates.lock().unwrap().push(event);
            true
        }),
    )
    .unwrap();
    let events = events.lock().unwrap();
    assert_eq!(
        events.iter().map(HostEvent::kind).collect::<Vec<_>>(),
        ["reasoning", "progress", "text", "completed"]
    );
    assert_eq!(events[2].text(), Some("Réponse 🦀"));
    assert_eq!(
        events[2].to_json(),
        r#"{"kind":"text","text":"Réponse 🦀"}"#
    );
    let history = interaction_history(fixture.session).unwrap();
    interaction_restore(fixture.session, history.clone(), None).unwrap();
    assert_eq!(history, interaction_history(fixture.session).unwrap());
}
#[test]
fn callback_cancellation_emits_cancelled_and_invalidates_interrupted_context() {
    let fixture = Fixture::new(Behavior::default());
    let events = Arc::new(Mutex::new(vec![]));
    let updates = events.clone();
    stream_message(
        fixture.session,
        &CoreMessage::text("question"),
        KnowledgeUse::Disabled,
        Box::new(move |event| {
            let accepted = event == HostEvent::Cancelled;
            updates.lock().unwrap().push(event);
            accepted
        }),
    )
    .unwrap();
    assert_eq!(events.lock().unwrap().last(), Some(&HostEvent::Cancelled));
    assert_eq!(
        interaction_prepare(fixture.session).unwrap_err(),
        "Session closed"
    );
}
#[test]
fn cancellation_before_execution_preserves_the_cancellation_request() {
    let behavior = Behavior::default();
    let fixture = Fixture::new(behavior.clone());
    interaction_prepare(fixture.session).unwrap();
    interaction_cancel(fixture.session).unwrap();
    stream_message(
        fixture.session,
        &CoreMessage::text("question"),
        KnowledgeUse::Disabled,
        Box::new(|event| {
            assert_eq!(event, HostEvent::Cancelled);
            true
        }),
    )
    .unwrap();
    assert_eq!(behavior.calls.load(Ordering::Relaxed), 0);
}
#[test]
fn native_close_waits_for_the_current_turn_to_drain() {
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let fixture = Fixture::new(Behavior {
        entered: Some(entered),
        release: Arc::new(Mutex::new(Some(waiting))),
        ..Behavior::default()
    });
    let session = fixture.session;
    let sending = std::thread::spawn(move || {
        stream_message(
            session,
            &CoreMessage::text("question"),
            KnowledgeUse::Disabled,
            Box::new(|_| true),
        )
    });
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    let (closed, completion) = mpsc::channel();
    let closing = std::thread::spawn(move || {
        interaction_close_session(session).unwrap();
        closed.send(()).unwrap();
    });
    assert!(completion.recv_timeout(Duration::from_millis(30)).is_err());
    release.send(()).unwrap();
    sending.join().unwrap().unwrap();
    completion.recv_timeout(Duration::from_secs(5)).unwrap();
    closing.join().unwrap();
}
#[test]
fn failed_turns_invalidate_context_and_invalid_handles_are_rejected() {
    let fixture = Fixture::new(Behavior {
        fail: true,
        ..Behavior::default()
    });
    assert!(stream_message(
        fixture.session,
        &CoreMessage::text("question"),
        KnowledgeUse::Disabled,
        Box::new(|_| true)
    )
    .is_err());
    assert_eq!(
        interaction_prepare(fixture.session).unwrap_err(),
        "Session closed"
    );
    assert_eq!(
        stream_message(
            u64::MAX,
            &CoreMessage::text("question"),
            KnowledgeUse::Disabled,
            Box::new(|_| true)
        )
        .unwrap_err(),
        "Session closed"
    );
    assert!(knowledge_policy("unknown").is_err());
}
