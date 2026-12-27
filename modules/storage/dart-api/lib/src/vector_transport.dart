// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'rust/api/vector.dart' as native;
import 'rust_initialization.dart';
import 'vector_contract.dart';

final class NativeOmnixVectorTransport implements OmnixVectorTransport {
  @override
  Future<BigInt> open(String path, String profile) async {
    await ensureRustInitialized();
    return native.vectorOpen(path: path, profile: profile);
  }

  @override
  Future<String> request(BigInt handle, String operation, String payload) =>
      native.vectorRequest(id: handle, operation: operation, payload: payload);
  @override
  Future<void> close(BigInt handle) => native.vectorClose(id: handle);
}
