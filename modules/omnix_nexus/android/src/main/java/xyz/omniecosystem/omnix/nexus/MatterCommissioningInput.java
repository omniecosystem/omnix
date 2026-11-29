// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

/** Validates explicit LAN setup inputs without DNS or retaining setup secrets. */
final class MatterCommissioningInput {
    static void validate(String node, String address, int port, int discriminator, long code) throws Exception {
        MatterSdkHost.nodeId(node);
        if (address == null || address.length() > 128) throw new IllegalArgumentException("Invalid literal LAN address");
        if (address.contains(":")) {
            if (!address.matches("[0-9a-fA-F:]+(%[A-Za-z0-9_.-]{1,32})?")) throw new IllegalArgumentException("Invalid IPv6 literal");
            if (!(java.net.InetAddress.getByName(address) instanceof java.net.Inet6Address)) throw new IllegalArgumentException("Expected IPv6 literal");
        } else {
            String[] parts = address.split("\\.", -1);
            if (parts.length != 4) throw new IllegalArgumentException("Expected literal IP address, not hostname");
            for (String part : parts) {
                if (!part.matches("0|[1-9][0-9]{0,2}") || Integer.parseInt(part) > 255)
                    throw new IllegalArgumentException("Invalid IPv4 literal");
            }
        }
        if (port < 1 || port > 65535 || discriminator < 0 || discriminator > 4095)
            throw new IllegalArgumentException("Invalid Matter port or discriminator");
        if (code < 1 || code > 99999998 || code == 12345678 || code == 87654321 || code % 11111111 == 0)
            throw new IllegalArgumentException("Invalid Matter setup code");
    }
}
