//! C bindings for Agent sessions on top of Core models.
#![deny(unsafe_op_in_unsafe_fn)]

mod knowledge_agent;

pub use knowledge_agent::omnix_knowledge_agent_run;
pub use omnix_core_c::*;
