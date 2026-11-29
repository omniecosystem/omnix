use super::{result, utf8, OmnixCancellation, OmnixModel, TextCallback};
use omnix_agent::{knowledge_session, AgentError, AgentEvent, ContextProvider, ContextSource};
use omnix_core::{ConversationOptions, CoreError};
use std::{
    ffi::{c_char, c_void},
    ptr,
    sync::{atomic::Ordering, Arc},
};

type Retrieve =
    unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut *const u8, *mut usize) -> bool;

struct HostKnowledge {
    retrieve: Retrieve,
    context: usize,
}

impl ContextProvider for HostKnowledge {
    fn retrieve(&self, query: &str) -> Result<Vec<ContextSource>, AgentError> {
        let mut evidence = ptr::null();
        let mut len = 0;
        if !unsafe {
            (self.retrieve)(
                self.context as *mut c_void,
                query.as_ptr(),
                query.len(),
                &mut evidence,
                &mut len,
            )
        } {
            return Err(AgentError::Execution);
        }
        if len == 0 {
            return Ok(Vec::new());
        }
        if evidence.is_null() || len > 12_000 {
            return Err(AgentError::Limit);
        }
        let content = std::str::from_utf8(unsafe { std::slice::from_raw_parts(evidence, len) })
            .map_err(|_| AgentError::Execution)?;
        Ok(vec![ContextSource {
            title: "Authorized document excerpts".into(),
            content: content.into(),
        }])
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_agent_run(
    model: *mut OmnixModel,
    system_prompt: *const c_char,
    question: *const c_char,
    output_tokens: u32,
    cancel: *const OmnixCancellation,
    retrieve: Option<Retrieve>,
    delta: Option<TextCallback>,
    final_answer: Option<TextCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    result(unsafe { error.as_mut() }, -1, || {
        let model = unsafe { model.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let cancel = unsafe { cancel.as_ref() }.ok_or(CoreError::InvalidRequest)?;
        let question = unsafe { utf8(question)? };
        if question.trim().is_empty() || question.len() > 4096 || output_tokens == 0 {
            return Err(CoreError::InvalidRequest);
        }
        let context = user as usize;
        let provider = Arc::new(HostKnowledge {
            retrieve: retrieve.ok_or(CoreError::InvalidRequest)?,
            context,
        });
        let final_answer = final_answer.ok_or(CoreError::InvalidRequest)?;
        let agent_error = |error: AgentError| CoreError::BackendFailure(error.to_string());
        if cancel.shared_flag().load(Ordering::Acquire) {
            return Ok(1);
        }
        let mut session = knowledge_session(
            model.loaded_model(),
            ConversationOptions {
                thinking: false,
                system_prompt: Some(unsafe { utf8(system_prompt)? }.to_owned()),
                max_output_tokens: output_tokens,
                sampling: None,
            },
            provider,
        )
        .map_err(agent_error)?;
        let reply = session.run_stream(
            question,
            cancel.shared_flag().clone(),
            Box::new(move |event| match (delta, event) {
                (Some(callback), AgentEvent::Text(text)) => unsafe {
                    callback(context as *mut c_void, text.as_ptr(), text.len())
                },
                _ => true,
            }),
        );
        if cancel.shared_flag().load(Ordering::Acquire)
            || matches!(reply, Err(AgentError::Cancelled))
        {
            return Ok(1);
        }
        let reply = reply.map_err(agent_error)?;
        if reply.text.trim().is_empty() {
            return Err(CoreError::BackendFailure(
                "The model returned no answer.".into(),
            ));
        }
        let accepted = unsafe { final_answer(user, reply.text.as_ptr(), reply.text.len()) };
        Ok(if accepted { 0 } else { 1 })
    })
}
