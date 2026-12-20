// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn sampling_rejects_nonfinite_and_out_of_range_values() {
    let valid = SamplingOptions {
        temperature: 0.8,
        top_k: 40,
        top_p: 0.95,
        seed: 0,
    };
    assert!(valid.validate().is_ok());
    assert!(SamplingOptions {
        temperature: 0.0,
        ..valid.clone()
    }
    .validate()
    .is_ok());
    for temperature in [f32::NAN, f32::INFINITY, -0.1, 2.1] {
        assert!(SamplingOptions {
            temperature,
            ..valid.clone()
        }
        .validate()
        .is_err());
    }
    for top_p in [f32::NAN, 0.0, 1.1] {
        assert!(SamplingOptions {
            top_p,
            ..valid.clone()
        }
        .validate()
        .is_err());
    }
    for top_k in [0, 10001] {
        assert!(SamplingOptions {
            top_k,
            ..valid.clone()
        }
        .validate()
        .is_err());
    }
    assert!(SamplingOptions {
        seed: u32::MAX,
        ..valid
    }
    .validate()
    .is_err());
}
