# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0

# JNI registration uses this class name; methods on the retained owner are
# looked up by exact JVM signature. Add explicitly to a consuming app's rules.
-keep class xyz.omniecosystem.omnix.nexus.MatterHostRegistration { *; }
-keep class xyz.omniecosystem.omnix.nexus.MatterPairingStore { *; }
-keepclassmembers class xyz.omniecosystem.omnix.nexus.MatterSdkHost {
    public void hostSetOnOff(java.lang.String, int, boolean);
    public boolean hostReadOnOff(java.lang.String, int);
    public java.lang.String[] hostListPairedNodes();
    public int[] hostOnOffEndpoints(java.lang.String);
}
