// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import android.content.Context;
import chip.devicecontroller.ChipDeviceController;
import chip.platform.AndroidBleManager;
import chip.platform.AndroidChipPlatform;
import chip.platform.ChipMdnsCallbackImpl;
import chip.platform.DiagnosticDataProviderImpl;
import chip.platform.NsdManagerServiceBrowser;
import chip.platform.NsdManagerServiceResolver;
import chip.platform.PreferencesConfigurationManager;
import chip.platform.PreferencesKeyValueStoreManager;

/** Retains one Android CHIP platform owner for the application process. */
public final class MatterAndroidPlatform {
    private static AndroidChipPlatform platform;

    private MatterAndroidPlatform() {}

    /** Initialize on a worker before opening a controller. No device is paired here. */
    public static synchronized void initialize(Context context) {
        if (platform != null) return;
        Context app = context.getApplicationContext();
        ChipDeviceController.loadJni();
        AndroidBleManager ble = new AndroidBleManager(app);
        platform = new AndroidChipPlatform(ble, null, new PreferencesKeyValueStoreManager(app),
            new PreferencesConfigurationManager(app), new NsdManagerServiceResolver(app),
            new NsdManagerServiceBrowser(app), new ChipMdnsCallbackImpl(), new DiagnosticDataProviderImpl(app));
        ble.setAndroidChipPlatform(platform);
    }
}
