// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';

/// Selects the requested LiteRT-LM execution backend without automatic fallback.
enum OmnixLiteRtLmBackend { cpu, gpu, npu }

/// Configures the native LiteRT-LM provider independently of the host UI.
///
/// Accelerator availability depends on the native distribution, device and
/// model. Selecting NPU does not make a CPU/GPU model NPU-compatible.
final class OmnixLiteRtLmOptions {
  const OmnixLiteRtLmOptions({
    this.backend = OmnixLiteRtLmBackend.cpu,
    this.cacheDirectory,
    this.dispatchDirectory,
    this.prefillOnInit = false,
    this.speculativeDecoding,
    this.initializationDiagnostics = false,
    this.performanceDiagnostics = false,
    this.kernelBatchSize,
  });
  final OmnixLiteRtLmBackend backend;

  /// The positive Android GPU kernel batch hint, or `null` for native defaults.
  ///
  /// Requires a runtime exporting the scheduling extension and Android GPU
  /// execution. Smaller batches may improve compositor responsiveness;
  /// throughput effects require device measurement.
  final int? kernelBatchSize;

  /// Whether to enable native speculative decoding for compatible bundles.
  ///
  /// `null` preserves native defaults. Explicit values require runtime support;
  /// `true` additionally requires model metadata declaring an MTP drafter.
  /// Throughput and memory costs depend on the model, device and workload.
  final bool? speculativeDecoding;

  /// Whether to emit initialization-stage durations through native logging.
  ///
  /// Logs contain stage names and durations, not prompts or model paths.
  final bool initializationDiagnostics;

  /// Whether to collect native decode counts and rates for diagnostic logging.
  ///
  /// Requires compatible benchmark exports. Successful native generations log
  /// runtime-reported counts and rates, never estimates from response text.
  /// Collection does not force an output length or submit a synthetic prompt.
  final bool performanceDiagnostics;

  /// Whether native creation processes the initial instructions and tools.
  ///
  /// Requires a native distribution exporting the prefill-on-init C extension.
  /// Unsupported runtimes reject `true` rather than silently deferring work.
  /// This does not generate an answer or execute tools.
  final bool prefillOnInit;

  /// Existing absolute directory for runtime-generated optimization caches.
  final String? cacheDirectory;

  /// Existing absolute directory containing NPU dispatch libraries.
  ///
  /// Only valid for NPU. When omitted, the native facade uses the engine
  /// library's directory; the required vendor libraries must be present there.
  final String? dispatchDirectory;

  String encode() {
    if (kernelBatchSize != null &&
        (backend != OmnixLiteRtLmBackend.gpu ||
            kernelBatchSize! < 1 ||
            kernelBatchSize! > 2147483647)) {
      throw ArgumentError(
        'Kernel batch size requires GPU and a positive int32.',
      );
    }
    if (dispatchDirectory != null && backend != OmnixLiteRtLmBackend.npu) {
      throw ArgumentError('A dispatch directory requires the NPU backend.');
    }
    for (final directory in [cacheDirectory, dispatchDirectory]) {
      if (directory != null &&
          (directory.trim().isEmpty || directory.contains('\u0000'))) {
        throw ArgumentError('Invalid runtime directory.');
      }
    }
    // Rust verifies target-specific paths and directory existence.
    return jsonEncode({
      'backend': backend.name,
      if (kernelBatchSize != null) 'kernelBatchSize': kernelBatchSize,
      if (prefillOnInit) 'prefillOnInit': true,
      if (speculativeDecoding != null)
        'speculativeDecoding': speculativeDecoding,
      if (initializationDiagnostics) 'initializationDiagnostics': true,
      if (performanceDiagnostics) 'performanceDiagnostics': true,
      if (cacheDirectory != null) 'cacheDirectory': cacheDirectory,
      if (dispatchDirectory != null) 'dispatchDirectory': dispatchDirectory,
    });
  }
}
