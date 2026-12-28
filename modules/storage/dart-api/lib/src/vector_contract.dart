// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

abstract interface class OmnixVectorTransport {
  Future<BigInt> open(String path, String profile);
  Future<String> request(BigInt handle, String operation, String payload);
  Future<void> close(BigInt handle);
}
