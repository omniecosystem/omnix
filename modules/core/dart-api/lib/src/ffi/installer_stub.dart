// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import '../../model_installation_types.dart';
import '../installation_job.dart';

abstract interface class FfiInstaller {
  factory FfiInstaller(String library, String root) =>
      throw UnsupportedError('Native installation requires Dart FFI.');
  Future<OmnixTransferReservation> reserveTransfer(OmnixModelSpec spec);
  Future<List<OmnixTransferReservation>> pendingTransfers();
  Future<OmnixInstalledModel> completeTransfer(String id);
  Future<List<OmnixInstalledModel>> installed();
  Future<String?> remove(OmnixModelSpec spec);
  Future<OmnixInstalledModel> adoptFile(OmnixModelSpec spec, String path);
  InstallationJob install(
    OmnixModelSpec spec,
    String source,
    bool network,
    String? token,
  );
}
