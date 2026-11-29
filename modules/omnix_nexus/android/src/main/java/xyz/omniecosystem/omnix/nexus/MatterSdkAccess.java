// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/** Blocking SDK operations, called only on the retained host's serial worker. */
public interface MatterSdkAccess {
    int[] onOffEndpoints(long nodeId) throws Exception;
    void setOnOff(long nodeId, int endpoint, boolean on) throws Exception;
    boolean readOnOff(long nodeId, int endpoint) throws Exception;
}
