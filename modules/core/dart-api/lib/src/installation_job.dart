// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import '../model_installation_types.dart';

abstract interface class InstallationJob {
  Future<OmnixInstallationProgress> status();
  Future<void> cancel();
  Future<void> release();
}
