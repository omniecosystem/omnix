use flutter_rust_bridge::DartFnFuture;

pub fn agent_open_registered(
    engine_id: u64,
    model_path: String,
    instructions: Option<String>,
    max_output_tokens: u32,
    registration_json: String,
    execute: impl Fn(String) -> DartFnFuture<String> + Send + Sync + 'static,
) -> Result<u64, String> {
    agent_open_sampled_registered(
        engine_id,
        model_path,
        instructions,
        max_output_tokens,
        None,
        false,
        registration_json,
        execute,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn agent_open_sampled_registered(
    engine_id: u64,
    model_path: String,
    instructions: Option<String>,
    max_output_tokens: u32,
    sampling_json: Option<String>,
    thinking: bool,
    registration_json: String,
    execute: impl Fn(String) -> DartFnFuture<String> + Send + Sync + 'static,
) -> Result<u64, String> {
    #[cfg(all(feature = "agent", not(target_arch = "wasm32")))]
    return engine::agent_hosting::open(
        engine_id,
        model_path,
        instructions,
        max_output_tokens,
        sampling_json,
        thinking,
        registration_json,
        execute,
    );

    #[cfg(not(all(feature = "agent", not(target_arch = "wasm32"))))]
    {
        let _ = (
            engine_id,
            model_path,
            instructions,
            max_output_tokens,
            sampling_json,
            thinking,
            registration_json,
            execute,
        );
        Err("Native agent is not selected".into())
    }
}
