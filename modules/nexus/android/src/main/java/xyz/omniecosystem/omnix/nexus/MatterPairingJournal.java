// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/** Trusted SDK completion journal, never a model-facing verification tool. */
public interface MatterPairingJournal extends MatterPairingCatalogue {
    String fabricScope();
    long begin(String node) throws Exception;
    void verified(long attempt, String node) throws Exception;
    void failed(long attempt, String node) throws Exception;
}
