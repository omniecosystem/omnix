// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Opt-in conversation adapter for the LiteRT-LM C ABI.
//! Windows pins v0.17.1; Android and Apple v0.18 preserve this conversation API.
//! Media encoders and accelerators require compatible models and native binaries.
//! All engine/conversation calls run on one owning thread. No raw native pointer
//! is sent between threads, and the library outlives every native allocation.

use crate::generated::litertlm_bindings as ffi;
use crate::tools::{ToolCall, ToolConversation, ToolDefinition, ToolResult, ToolTurn};
use crate::*;

mod checkpoint;
mod compaction;
mod completion;
mod continuation;
mod conversation;
mod model;
mod performance;
mod recovery;
mod response;
mod rewind;
mod state;
mod stream;
mod tool_chat;
#[cfg(windows)]
mod windows_loader;
mod worker;

use base64::Engine;
use checkpoint::*;
use response::*;
use state::*;
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use stream::*;
use worker::run_worker;

// The generated table retains the library and typed upstream function pointers.
// Symbol presence alone still does NOT establish ABI compatibility.
type SetPrefillOnInit = unsafe extern "C" fn(*mut ffi::LiteRtLmConversationConfig, bool);
type SetKernelBatch = unsafe extern "C" fn(*mut ffi::LiteRtLmEngineSettings, i32);
type SetSpeculative = unsafe extern "C" fn(*mut ffi::LiteRtLmEngineSettings, bool);
type LoadInfo = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_void;
type DeleteInfo = unsafe extern "C" fn(*mut std::ffi::c_void);
type SupportsSpeculative = unsafe extern "C" fn(*mut std::ffi::c_void) -> bool;
#[derive(Clone, Copy)]
struct SpeculativeApi {
    set: SetSpeculative,
    load: LoadInfo,
    delete: DeleteInfo,
    supports: SupportsSpeculative,
}
struct Api(
    Arc<ffi::LiteRtLm>,
    Option<SetPrefillOnInit>,
    bool,
    Option<SpeculativeApi>,
    bool,
    Option<performance::PerformanceApi>,
    Option<SetKernelBatch>,
    Option<rewind::RewindCancelledTurn>,
);

// Android's runtime contains process-wide Rust TLS keys and native callbacks.
// Keep the library mapped until process exit, not merely until engine deletion.
// This does not retain model weights or live engines.
#[cfg(any(target_os = "android", windows, test))]
pub(crate) fn resident_library<T>(
    cache: &std::sync::Mutex<BTreeMap<std::path::PathBuf, Arc<T>>>,
    path: &Path,
    load: impl FnOnce() -> Result<T, CoreError>,
) -> Result<Arc<T>, CoreError> {
    let mut cache = cache
        .lock()
        .map_err(|_| failure("native-library-registry"))?;
    if let Some(api) = cache.get(path) {
        return Ok(api.clone());
    }
    // Runtime replacement requires an app restart; bound trusted override paths.
    if cache.len() >= 4 {
        return Err(failure("native-library-resident-limit"));
    }
    let api = Arc::new(load()?);
    cache.insert(path.to_owned(), api.clone());
    Ok(api)
}

fn failure(code: &str) -> CoreError {
    CoreError::BackendFailure(code.into())
}

fn library_error(error: libloading::Error) -> CoreError {
    use std::error::Error;
    let code = error
        .source()
        .and_then(|source| source.downcast_ref::<std::io::Error>())
        .and_then(std::io::Error::raw_os_error);
    failure(&match code {
        Some(code) => format!("native-library-load:os-{code}"),
        None => "native-library-load".into(),
    })
}

impl Api {
    unsafe fn shared(path: &Path) -> Result<Arc<Self>, CoreError> {
        #[cfg(target_os = "android")]
        {
            static APIS: std::sync::OnceLock<
                std::sync::Mutex<BTreeMap<std::path::PathBuf, Arc<Api>>>,
            > = std::sync::OnceLock::new();
            resident_library(APIS.get_or_init(Default::default), path, || {
                Self::load(path)
            })
        }
        #[cfg(not(target_os = "android"))]
        {
            Ok(Arc::new(Self::load(path)?))
        }
    }
    unsafe fn load(path: &Path) -> Result<Self, CoreError> {
        #[cfg(windows)]
        windows_loader::preload(path)?;
        #[cfg(windows)]
        let library: libloading::Library = libloading::os::windows::Library::load_with_flags(
            path,
            // Search dependencies beside this library and in default trusted
            // directories, not in the process current working directory.
            0x00000100 | 0x00001000,
        )
        .map_err(library_error)?
        .into();
        #[cfg(not(windows))]
        let library = libloading::Library::new(path).map_err(library_error)?;
        // The versioned C API changed existing signatures. Exported names
        // alone cannot establish compatibility with these legacy bindings.
        if library
            .get::<unsafe extern "C" fn()>(b"litert_lm_get_api_version\0")
            .is_ok()
        {
            return Err(failure("native-abi-incompatible:litertlm-versioned-c-api"));
        }
        let prefill = library
            .get::<SetPrefillOnInit>(b"litert_lm_conversation_config_set_prefill_preface_on_init\0")
            .ok()
            .map(|symbol| *symbol);
        let speculative = (|| {
            Some(SpeculativeApi {
                set: *library
                    .get::<SetSpeculative>(
                        b"litert_lm_engine_settings_set_enable_speculative_decoding\0",
                    )
                    .ok()?,
                load: *library
                    .get::<LoadInfo>(b"litert_lm_loaded_file_create\0")
                    .ok()?,
                delete: *library
                    .get::<DeleteInfo>(b"litert_lm_loaded_file_delete\0")
                    .ok()?,
                supports: *library
                    .get::<SupportsSpeculative>(
                        b"litert_lm_loaded_file_has_speculative_decoding_support\0",
                    )
                    .ok()?,
            })
        })();
        let performance = performance::PerformanceApi::load(&library);
        let kernel_batch = library
            .get::<SetKernelBatch>(b"litert_lm_engine_settings_set_kernel_batch_size\0")
            .ok()
            .map(|symbol| *symbol);
        let rewind = library
            .get::<rewind::RewindCancelledTurn>(b"litert_lm_conversation_rewind_cancelled_turn\0")
            .ok()
            .map(|symbol| *symbol);
        Ok(Self(
            Arc::new(
                ffi::LiteRtLm::from_library(library)
                    .map_err(|_| failure("native-symbol-missing"))?,
            ),
            prefill,
            false,
            speculative,
            false,
            performance,
            kernel_batch,
            rewind,
        ))
    }
}

/// Native allocation confined to its owner thread; the Api lives outside it.
struct Resource<T>(*mut T, unsafe extern "C" fn(*mut T));
impl<T> Resource<T> {
    fn new(
        handle: *mut T,
        delete: unsafe extern "C" fn(*mut T),
        code: &str,
    ) -> Result<Self, CoreError> {
        if handle.is_null() {
            Err(failure(code))
        } else {
            Ok(Self(handle, delete))
        }
    }
}
impl<T> Drop for Resource<T> {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}

/// LiteRT-LM provider with explicit encoder/backend selection.
/// Apple ARM64 is experimental. iOS requires a host-provided library.
/// Runtime initialization validates the selected model and native configuration.
pub struct LiteRtLmProvider {
    api: Arc<Api>,
    descriptor: ProviderDescriptor,
    context_tokens: u32,
    cache_directory: Option<CString>,
    backend: LiteRtLmBackend,
    dispatch_directory: Option<CString>,
    speculative_decoding: Option<bool>,
    kernel_batch_size: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiteRtLmBackend {
    #[default]
    Cpu,
    Gpu,
    Npu,
}

impl LiteRtLmBackend {
    pub fn parse(name: &str) -> Result<Self, CoreError> {
        match name {
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            "npu" => Ok(Self::Npu),
            _ => Err(failure("invalid-litertlm-backend")),
        }
    }
    fn native_name(self) -> &'static CStr {
        match self {
            Self::Cpu => c"cpu",
            Self::Gpu => c"gpu",
            Self::Npu => c"npu",
        }
    }
}

impl LiteRtLmProvider {
    /// Resolves the build-time distribution beside the executable or Core DLL.
    /// No working-directory or PATH search, and no inference-time download.
    pub fn bundled_library_path() -> Result<std::path::PathBuf, CoreError> {
        crate::bundled_runtime::litertlm_path()
            .map(std::path::PathBuf::from)
            .map_err(CoreError::BackendFailure)
    }

    /// Loads the pinned distribution installed by Cargo or the Flutter build hook.
    /// The deployment must preserve the native libraries beside the executable/Core library.
    pub fn from_bundled(context_tokens: u32) -> Result<Self, CoreError> {
        Self::from_bundled_with_modalities(context_tokens, [InputModality::Text].into())
    }

    /// Load the same verified runtime with the requested media encoders.
    pub fn from_bundled_with_modalities(
        context_tokens: u32,
        modalities: std::collections::BTreeSet<InputModality>,
    ) -> Result<Self, CoreError> {
        let path = Self::bundled_library_path()?;
        // Build-time acquisition verifies the pinned C-ABI distribution.
        unsafe { Self::from_library_with_modalities(&path, context_tokens, modalities) }
    }

    /// Load an explicitly selected trusted native runtime, without downloading.
    ///
    /// # Safety
    /// The caller must verify this library and its dependencies are trusted and
    /// implement the pinned platform's compatible LiteRT-LM C ABI (v0.17.1 on
    /// Windows, v0.18.0 on Android and Apple ARM64). Loading arbitrary or ABI-incompatible
    /// native code can execute malicious code or cause undefined behavior.
    pub unsafe fn from_library(path: &Path, context_tokens: u32) -> Result<Self, CoreError> {
        Self::from_library_with_modalities(path, context_tokens, [InputModality::Text].into())
    }

    /// Enables requested encoders for a host-approved model containing them.
    /// Engine initialization must succeed; this is not model capability discovery.
    ///
    /// # Safety
    /// The runtime must meet the same trust and ABI requirements as `from_library`.
    pub unsafe fn from_library_with_modalities(
        path: &Path,
        context_tokens: u32,
        modalities: std::collections::BTreeSet<InputModality>,
    ) -> Result<Self, CoreError> {
        if !path.is_absolute()
            || !path.is_file()
            || !(128..=i32::MAX as u32).contains(&context_tokens)
            || !modalities.contains(&InputModality::Text)
        {
            return Err(CoreError::InvalidRequest);
        }
        Ok(Self {
            api: Api::shared(&path.canonicalize().map_err(|_| CoreError::InvalidRequest)?)?,
            descriptor: ProviderDescriptor {
                id: "litertlm-cpu".into(),
                priority: 0,
                formats: [ModelFormat::LiteRtLm].into(),
                platforms: [current_platform()?].into(),
                input_modalities: modalities,
                thinking: true,
                tools: false,
            },
            context_tokens: context_tokens.max(1024),
            cache_directory: None,
            backend: LiteRtLmBackend::Cpu,
            dispatch_directory: None,
            speculative_decoding: None,
            kernel_batch_size: None,
        })
    }

    // Selection is not hardware discovery. A missing driver, incompatible
    // compiled model or unsupported device is reported by native creation.
    pub fn with_backend(
        mut self,
        backend: LiteRtLmBackend,
        dispatch_directory: Option<&Path>,
    ) -> Result<Self, CoreError> {
        if backend == LiteRtLmBackend::Npu && dispatch_directory.is_none() {
            return Err(failure("npu-dispatch-directory-required"));
        }
        if backend != LiteRtLmBackend::Npu && dispatch_directory.is_some() {
            return Err(failure("dispatch-directory-requires-npu"));
        }
        self.dispatch_directory = dispatch_directory.map(cache_directory).transpose()?;
        self.backend = backend;
        self.descriptor.id = format!("litertlm-{}", backend.native_name().to_string_lossy());
        Ok(self)
    }

    /// Selects an existing host-owned directory for native optimized caches.
    /// Does not create, clean or move files; existing default caches stay intact.
    pub fn with_cache_directory(mut self, directory: &Path) -> Result<Self, CoreError> {
        self.cache_directory = Some(cache_directory(directory)?);
        Ok(self)
    }

    /// Requests periodic Android GPU kernel submission for compositor fairness.
    /// None leaves the native policy unchanged. Explicit values require the
    /// scheduling C extension and Android GPU execution; no silent fallback.
    pub fn with_kernel_batch_size(mut self, size: Option<u32>) -> Result<Self, CoreError> {
        if let Some(size) = size {
            if size == 0 || size > i32::MAX as u32 {
                return Err(CoreError::InvalidRequest);
            }
            if !cfg!(target_os = "android") || self.backend != LiteRtLmBackend::Gpu {
                return Err(failure("kernel-batch-requires-android-gpu"));
            }
            if self.api.6.is_none() {
                return Err(failure("kernel-batch-unsupported:litertlm"));
            }
        }
        self.kernel_batch_size = size;
        Ok(self)
    }

    /// Prefills the actual conversation preface during native creation.
    /// No user turn is generated and no host tools are executed. A runtime
    /// lacking the required C extension rejects an explicit request.
    pub fn with_prefill_on_init(mut self, enabled: bool) -> Result<Self, CoreError> {
        if enabled && self.api.1.is_none() {
            return Err(failure("prefill-on-init-unsupported:litertlm"));
        }
        self.api = Arc::new(Api(
            self.api.0.clone(),
            self.api.1,
            enabled,
            self.api.3,
            self.api.4,
            self.api.5,
            self.api.6,
            self.api.7,
        ));
        Ok(self)
    }

    /// Selects speculative decoding explicitly; None preserves native defaults.
    /// Explicit settings require both the setter and model-inspection C API.
    /// Enabling it also requires compatible model drafter metadata at load time.
    pub fn with_speculative_decoding(mut self, enabled: Option<bool>) -> Result<Self, CoreError> {
        if enabled.is_some() && self.api.3.is_none() {
            return Err(failure("speculative-decoding-unsupported:litertlm"));
        }
        self.speculative_decoding = enabled;
        Ok(self)
    }

    /// Emits stage durations through the host-configured Rust log subscriber.
    /// Diagnostics contain no model paths, prompts or tool arguments.
    pub fn with_initialization_diagnostics(mut self, enabled: bool) -> Self {
        self.api = Arc::new(Api(
            self.api.0.clone(),
            self.api.1,
            self.api.2,
            self.api.3,
            enabled,
            self.api.5,
            self.api.6,
            self.api.7,
        ));
        self
    }

    /// Enables native decode counters without forcing prompt/output lengths.
    /// Unsupported native distributions reject an explicit request. Counters
    /// are emitted through Rust logging only after successful model generations.
    pub fn with_performance_diagnostics(mut self, enabled: bool) -> Result<Self, CoreError> {
        if enabled && self.api.5.is_none() {
            return Err(failure("performance-diagnostics-unsupported:litertlm"));
        }
        let performance = self.api.5.map(|mut value| {
            value.enabled = enabled;
            value
        });
        self.api = Arc::new(Api(
            self.api.0.clone(),
            self.api.1,
            self.api.2,
            self.api.3,
            self.api.4,
            performance,
            self.api.6,
            self.api.7,
        ));
        Ok(self)
    }

    /// Inspects model metadata without creating an inference engine.
    /// A positive result is a declared capability, not hardware qualification.
    pub fn supports_speculative_decoding(&self, path: &Path) -> Result<bool, CoreError> {
        if !path.is_absolute() || !path.is_file() {
            return Err(CoreError::InvalidModelPath);
        }
        let api = self
            .api
            .3
            .ok_or_else(|| failure("speculative-decoding-unsupported:litertlm"))?;
        let path = CString::new(path.to_str().ok_or(CoreError::InvalidModelPath)?)
            .map_err(|_| CoreError::InvalidModelPath)?;
        unsafe {
            let info = Resource::new(
                (api.load)(path.as_ptr()),
                api.delete,
                "model-inspection-failed",
            )?;
            Ok((api.supports)(info.0))
        }
    }
}

fn initialization_timing(api: &Api, stage: &str, started: std::time::Instant) {
    if api.4 {
        log::info!(target: "omnix_core", "[Omnix][init] stage={stage} elapsed={}ms", started.elapsed().as_millis());
    }
}

unsafe fn configure_kernel_batch(
    setter: Option<SetKernelBatch>,
    settings: *mut ffi::LiteRtLmEngineSettings,
    size: Option<u32>,
) -> Result<(), CoreError> {
    if let Some(size) = size {
        if size == 0 || size > i32::MAX as u32 {
            return Err(CoreError::InvalidRequest);
        }
        let set = setter.ok_or_else(|| failure("kernel-batch-unsupported:litertlm"))?;
        set(settings, size as i32);
    }
    Ok(())
}

unsafe fn configure_speculation(
    api: &Api,
    settings: *mut ffi::LiteRtLmEngineSettings,
    enabled: Option<bool>,
) -> Result<(), CoreError> {
    if let Some(enabled) = enabled {
        let speculative = api
            .3
            .ok_or_else(|| failure("speculative-decoding-unsupported:litertlm"))?;
        (speculative.set)(settings, enabled);
    }
    Ok(())
}

impl RuntimeProvider for LiteRtLmProvider {
    fn descriptor(&self) -> &ProviderDescriptor {
        &self.descriptor
    }
    fn load(&self, request: &ModelRequest, path: &Path) -> Result<Box<dyn LoadedModel>, CoreError> {
        if !self.descriptor.supports(request) || request.platform != current_platform()? {
            return Err(CoreError::NoCompatibleProvider);
        }
        if !path.is_absolute() || !path.is_file() {
            return Err(CoreError::InvalidModelPath);
        }
        if self.speculative_decoding == Some(true) {
            let started = std::time::Instant::now();
            let supported = self.supports_speculative_decoding(path)?;
            initialization_timing(&self.api, "model-inspection", started);
            if !supported {
                return Err(failure("speculative-decoding-model-unsupported"));
            }
        }
        let path = path.to_str().ok_or(CoreError::InvalidModelPath)?;
        let path = CString::new(path).map_err(|_| CoreError::InvalidModelPath)?;
        let api = self.api.clone();
        let tokens = self.context_tokens;
        let cache_directory = self.cache_directory.clone();
        let backend = self.backend;
        let dispatch_directory = self.dispatch_directory.clone();
        let speculative_decoding = self.speculative_decoding;
        let kernel_batch_size = self.kernel_batch_size;
        if kernel_batch_size.is_some() && self.backend != LiteRtLmBackend::Gpu {
            return Err(failure("kernel-batch-requires-android-gpu"));
        }
        // Advertised capabilities bound routing, while the request controls
        // which encoders this model actually initializes. A text-only model
        // must not be forced to contain image/audio encoders.
        let modalities = model_modalities(request);
        let (sender, receiver) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = thread::Builder::new()
            .name("omnix-core-litertlm".into())
            .spawn(move || {
                let started = std::time::Instant::now();
                let engine = unsafe {
                    (|| {
                        let settings = Resource::new(
                            (api.0.litert_lm_engine_settings_create)(
                                path.as_ptr(),
                                backend.native_name().as_ptr(),
                                encoder_backend(&modalities, InputModality::Image),
                                encoder_backend(&modalities, InputModality::Audio),
                            ),
                            api.0.litert_lm_engine_settings_delete,
                            "engine-settings-create",
                        )?;
                        (api.0.litert_lm_engine_settings_set_max_num_tokens)(
                            settings.0,
                            tokens as i32,
                        );
                        configure_speculation(&api, settings.0, speculative_decoding)?;
                        configure_kernel_batch(api.6, settings.0, kernel_batch_size)?;
                        if let Some(size) = kernel_batch_size {
                            log::info!(target: "omnix_core", "[Omnix][gpu-config] kernelBatchSize={size}");
                        }
                        if let Some(performance) = api.5.filter(|value| value.enabled) {
                            (performance.enable)(settings.0);
                            log::info!(target: "omnix_core", "[Omnix][perf-config] backend={} mtpRequested={:?}", backend.native_name().to_string_lossy(), speculative_decoding);
                        }
                        if let Some(directory) = &cache_directory {
                            (api.0.litert_lm_engine_settings_set_cache_dir)(
                                settings.0,
                                directory.as_ptr(),
                            );
                        }
                        if let Some(directory) = &dispatch_directory {
                            (api.0.litert_lm_engine_settings_set_litert_dispatch_lib_dir)(
                                settings.0,
                                directory.as_ptr(),
                            );
                        }
                        Resource::new(
                            (api.0.litert_lm_engine_create)(settings.0),
                            api.0.litert_lm_engine_delete,
                            match backend {
                                LiteRtLmBackend::Cpu => "engine-create:cpu",
                                LiteRtLmBackend::Gpu => "engine-create:gpu",
                                LiteRtLmBackend::Npu => "engine-create:npu",
                            },
                        )
                    })()
                };
                initialization_timing(&api, "engine-create", started);
                match engine {
                    Ok(engine) => {
                        if ready_tx.send(Ok(())).is_ok() {
                            run_worker(&api, &engine, tokens, receiver);
                        }
                        // All conversations are destroyed before engine, then Api.
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                    }
                }
            })
            .map_err(|_| failure("worker-start"))?;
        match ready_rx.recv().map_err(|_| failure("worker-stopped"))? {
            Ok(()) => Ok(Box::new(Model(Arc::new(Worker {
                sender,
                join: Some(join),
                modalities: model_modalities(request),
                provider_id: self.descriptor.id.clone(),
            })))),
            Err(error) => {
                let _ = join.join();
                Err(error)
            }
        }
    }
}

fn model_modalities(request: &ModelRequest) -> std::collections::BTreeSet<InputModality> {
    request.input_modalities.clone()
}

fn cache_directory(directory: &Path) -> Result<CString, CoreError> {
    if !directory.is_absolute() || !directory.is_dir() {
        return Err(failure("cache-directory-must-exist-and-be-absolute"));
    }
    // Keep the host spelling: Windows canonicalization introduces an extended
    // path prefix that some native file APIs do not accept.
    CString::new(directory.to_str().ok_or(CoreError::InvalidModelPath)?)
        .map_err(|_| CoreError::InvalidModelPath)
}

fn current_platform() -> Result<TargetPlatform, CoreError> {
    if cfg!(target_os = "windows") {
        Ok(TargetPlatform::Windows)
    } else if cfg!(target_os = "android") {
        Ok(TargetPlatform::Android)
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Ok(TargetPlatform::Macos)
    } else if cfg!(all(target_os = "ios", target_arch = "aarch64")) {
        Ok(TargetPlatform::Ios)
    } else {
        Err(CoreError::NoCompatibleProvider)
    }
}

#[derive(Clone, Copy)]
enum OpenPreparation {
    Eager,
    OnRestoreOrSend,
}

enum Command {
    Compaction(u64, bool, mpsc::Sender<Result<(), CoreError>>),
    ContextPolicy(
        u64,
        Option<working_context::SharedContextPolicy>,
        mpsc::Sender<Result<(), CoreError>>,
    ),
    ContextUsage(
        u64,
        mpsc::Sender<Result<Option<working_context::ContextUsage>, CoreError>>,
    ),
    ImportChat(
        u64,
        Vec<serde_json::Value>,
        mpsc::Sender<Result<(), CoreError>>,
    ),
    ToolsEnabled(u64, bool, mpsc::Sender<Result<(), CoreError>>),
    Thinking(u64, bool, mpsc::Sender<Result<(), CoreError>>),
    Reconfigure(
        u64,
        u32,
        Option<SamplingOptions>,
        mpsc::Sender<Result<(), CoreError>>,
    ),
    ToolCheckpoint(
        u64,
        Option<String>,
        Option<bool>,
        mpsc::Sender<Result<String, CoreError>>,
    ),
    RetainInterrupted(u64, String, mpsc::Sender<Result<String, CoreError>>),
    RewindInterrupted(
        u64,
        String,
        CoreMessage,
        String,
        mpsc::Sender<Result<bool, CoreError>>,
    ),
    History(u64, mpsc::Sender<Result<Vec<(String, String)>, CoreError>>),
    Restore(
        u64,
        Vec<(String, String)>,
        Option<bool>,
        mpsc::Sender<Result<(), CoreError>>,
    ),
    Open(
        ConversationOptions,
        Vec<ToolDefinition>,
        OpenPreparation,
        mpsc::Sender<Result<u64, CoreError>>,
    ),
    Tool(u64, ToolInput, mpsc::Sender<Result<ToolTurn, CoreError>>),
    ToolStream(
        u64,
        ToolInput,
        Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        Arc<AtomicBool>,
        mpsc::Sender<Result<ToolTurn, CoreError>>,
    ),
    Send(u64, CoreMessage, mpsc::Sender<Result<String, CoreError>>),
    Stream(
        u64,
        CoreMessage,
        Box<dyn FnMut(ConversationDelta) -> bool + Send>,
        Arc<AtomicBool>,
        mpsc::Sender<Result<StreamOutcome, CoreError>>,
    ),
    Close(u64),
    Shutdown,
}
struct Worker {
    sender: mpsc::Sender<Command>,
    join: Option<thread::JoinHandle<()>>,
    modalities: std::collections::BTreeSet<InputModality>,
    provider_id: String,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.sender.send(Command::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
            #[cfg(target_os = "android")]
            release_unused_android_heap();
        }
    }
}

#[cfg(target_os = "android")]
fn release_unused_android_heap() {
    // Bionic M_PURGE (API 28+) returns unused allocator pages to the kernel.
    // Engine deletion alone can leave hundreds of MB in allocator free lists.
    // Only purge after the owning worker has destroyed its native resources;
    // do not change the process-wide allocation/decay policy or live memory.
    // https://android.googlesource.com/platform/bionic/+/main/libc/include/malloc.h
    unsafe extern "C" {
        fn mallopt(parameter: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
    }
    // SAFETY: M_PURGE ignores its value and operates only on unused pages.
    let accepted = unsafe { mallopt(-101, 0) };
    log::info!("[Omnix][lifecycle] unused-heap-purge accepted={accepted}");
}
struct Model(Arc<Worker>);
enum ToolInput {
    User(CoreMessage),
    Results(Vec<ToolResult>),
}
struct ToolChat(Chat, ConversationOptions, Vec<ToolDefinition>, bool);
struct Chat {
    worker: Arc<Worker>,
    id: u64,
}

#[cfg(test)]
mod tests;
