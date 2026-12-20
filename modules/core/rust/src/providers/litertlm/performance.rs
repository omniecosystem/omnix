// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Optional native counters. No token estimates, synthetic input or forced lengths.
use crate::generated::litertlm_bindings as ffi;
use std::ffi::c_void;

type PrefillCounters = (
    unsafe extern "C" fn(*const c_void) -> i32,
    unsafe extern "C" fn(*const c_void, i32) -> i32,
    unsafe extern "C" fn(*const c_void, i32) -> f64,
);

#[derive(Clone, Copy)]
pub(crate) struct PerformanceApi {
    pub enabled: bool,
    pub enable: unsafe extern "C" fn(*mut ffi::LiteRtLmEngineSettings),
    get: unsafe extern "C" fn(*mut ffi::LiteRtLmConversation) -> *mut c_void,
    delete: unsafe extern "C" fn(*mut c_void),
    turns: unsafe extern "C" fn(*const c_void) -> i32,
    tokens: unsafe extern "C" fn(*const c_void, i32) -> i32,
    rate: unsafe extern "C" fn(*const c_void, i32) -> f64,
    prefill: Option<PrefillCounters>,
}

#[derive(Debug, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DecodeMetrics {
    native_decode_turn: i32,
    decode_tokens: i32,
    decode_tokens_per_second: f64,
}

fn validated_metrics(turns: i32, tokens: i32, rate: f64) -> Result<DecodeMetrics, &'static str> {
    if turns <= 0 {
        return Err("no-decode-samples");
    }
    if tokens <= 0 || !rate.is_finite() || rate <= 0.0 {
        return Err("invalid-native-metrics");
    }
    Ok(DecodeMetrics {
        native_decode_turn: turns - 1,
        decode_tokens: tokens,
        decode_tokens_per_second: rate,
    })
}

impl PerformanceApi {
    pub unsafe fn load(library: &libloading::Library) -> Option<Self> {
        Some(Self {
            enabled: false,
            enable: *library
                .get(b"litert_lm_engine_settings_enable_benchmark\0")
                .ok()?,
            get: *library
                .get(b"litert_lm_conversation_get_benchmark_info\0")
                .ok()?,
            delete: *library.get(b"litert_lm_benchmark_info_delete\0").ok()?,
            turns: *library
                .get(b"litert_lm_benchmark_info_get_num_decode_turns\0")
                .ok()?,
            tokens: *library
                .get(b"litert_lm_benchmark_info_get_decode_token_count_at\0")
                .ok()?,
            rate: *library
                .get(b"litert_lm_benchmark_info_get_decode_tokens_per_sec_at\0")
                .ok()?,
            prefill: (|| {
                Some((
                    *library
                        .get(b"litert_lm_benchmark_info_get_num_prefill_turns\0")
                        .ok()?,
                    *library
                        .get(b"litert_lm_benchmark_info_get_prefill_token_count_at\0")
                        .ok()?,
                    *library
                        .get(b"litert_lm_benchmark_info_get_prefill_tokens_per_sec_at\0")
                        .ok()?,
                ))
            })(),
        })
    }

    pub unsafe fn report_prefill(&self, conversation: *mut ffi::LiteRtLmConversation) {
        if !self.enabled {
            return;
        }
        let Some((turns, tokens, rate)) = self.prefill else {
            log::info!("[Omnix][init-prefill] unavailable reason=runtime-exports");
            return;
        };
        let snapshot = (self.get)(conversation);
        if snapshot.is_null() {
            log::info!("[Omnix][init-prefill] unavailable reason=native-snapshot");
            return;
        }
        let count = turns(snapshot);
        let values = if count > 0 {
            Some((tokens(snapshot, count - 1), rate(snapshot, count - 1)))
        } else {
            None
        };
        (self.delete)(snapshot);
        match values {
            Some((tokens, rate)) if tokens > 0 && rate.is_finite() && rate > 0.0 => log::info!(
                "[Omnix][init-prefill] tokens={tokens} tokensPerSecond={rate} derivedPrefillMs={}",
                tokens as f64 / rate * 1000.0
            ),
            _ => log::info!("[Omnix][init-prefill] unavailable reason=no-valid-prefill-samples"),
        }
    }

    unsafe fn read(
        &self,
        conversation: *mut ffi::LiteRtLmConversation,
    ) -> Result<DecodeMetrics, &'static str> {
        struct Snapshot(*mut c_void, unsafe extern "C" fn(*mut c_void));
        impl Drop for Snapshot {
            fn drop(&mut self) {
                unsafe { (self.1)(self.0) };
            }
        }
        let pointer = (self.get)(conversation);
        if pointer.is_null() {
            return Err("native-metrics-unavailable");
        }
        let snapshot = Snapshot(pointer, self.delete);
        let turns = (self.turns)(snapshot.0);
        if turns <= 0 {
            return Err("no-decode-samples");
        }
        validated_metrics(
            turns,
            (self.tokens)(snapshot.0, turns - 1),
            (self.rate)(snapshot.0, turns - 1),
        )
    }

    pub unsafe fn report(&self, conversation: *mut ffi::LiteRtLmConversation) {
        if !self.enabled {
            return;
        }
        match self.read(conversation) {
            Ok(metrics) => {
                log::info!(target: "omnix_core", "[Omnix][perf] {}", serde_json::to_string(&metrics).expect("finite native metrics"))
            }
            Err(reason) => {
                log::info!(target: "omnix_core", "[Omnix][perf] unavailable reason={reason}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_counts_are_preserved_without_estimating_from_text() {
        let metrics = validated_metrics(3, 128, 42.5).unwrap();
        assert_eq!(
            serde_json::to_value(metrics).unwrap(),
            serde_json::json!({
                "nativeDecodeTurn": 2, "decodeTokens": 128, "decodeTokensPerSecond": 42.5
            })
        );
    }
    #[test]
    fn absent_or_invalid_native_measurements_are_not_reported_as_zero_speed() {
        assert!(validated_metrics(0, 32, 10.0).is_err());
        for count in [-1, 0] {
            assert!(validated_metrics(1, count, 10.0).is_err());
        }
        for rate in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0] {
            assert!(validated_metrics(1, 32, rate).is_err());
        }
    }

    #[test]
    fn native_snapshots_are_released_on_success_and_invalid_metrics() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        #[derive(Clone)]
        struct Values {
            turns: i32,
            tokens: i32,
            rate: f64,
            drops: Arc<AtomicUsize>,
        }
        unsafe extern "C" fn enable(_: *mut ffi::LiteRtLmEngineSettings) {}
        unsafe extern "C" fn get(c: *mut ffi::LiteRtLmConversation) -> *mut c_void {
            Box::into_raw(Box::new((*c.cast::<Values>()).clone())).cast()
        }
        unsafe extern "C" fn delete(p: *mut c_void) {
            let value = Box::from_raw(p.cast::<Values>());
            value.drops.fetch_add(1, Ordering::SeqCst);
        }
        unsafe extern "C" fn turns(p: *const c_void) -> i32 {
            (*p.cast::<Values>()).turns
        }
        unsafe extern "C" fn tokens(p: *const c_void, index: i32) -> i32 {
            assert_eq!(index, 1);
            (*p.cast::<Values>()).tokens
        }
        unsafe extern "C" fn rate(p: *const c_void, index: i32) -> f64 {
            assert_eq!(index, 1);
            (*p.cast::<Values>()).rate
        }
        let drops = Arc::new(AtomicUsize::new(0));
        let mut values = Values {
            turns: 2,
            tokens: 48,
            rate: 12.0,
            drops: drops.clone(),
        };
        let api = PerformanceApi {
            enabled: true,
            enable,
            get,
            delete,
            turns,
            tokens,
            rate,
            prefill: None,
        };
        unsafe {
            assert_eq!(
                api.read((&mut values as *mut Values).cast())
                    .unwrap()
                    .decode_tokens,
                48
            );
            values.rate = f64::NAN;
            assert!(api.read((&mut values as *mut Values).cast()).is_err());
            values.turns = 0;
            assert!(api.read((&mut values as *mut Values).cast()).is_err());
            let mut prefill_api = api;
            prefill_api.prefill = Some((turns, tokens, rate));
            values.turns = 2;
            values.rate = 12.0;
            prefill_api.report_prefill((&mut values as *mut Values).cast());
        }
        assert_eq!(drops.load(Ordering::SeqCst), 4);
    }
}
