// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/**
 * Host-owned, fabric-scoped catalogue of verified operational pairings.
 * Persist entries only after successful verified commissioning; remove revoked
 * entries before allowing more commands. A catalogue entry is not user consent
 * to execute an action. The adapter neither persists nor invents pairings.
 */
@FunctionalInterface
public interface MatterPairingCatalogue {
    String[] pairedNodeIds() throws Exception;
}
