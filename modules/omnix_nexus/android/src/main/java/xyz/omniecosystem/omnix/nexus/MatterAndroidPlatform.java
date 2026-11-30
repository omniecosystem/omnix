// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import android.content.Context;
import chip.devicecontroller.ChipDeviceController;
import chip.platform.AndroidBleManager;
import chip.platform.AndroidChipPlatform;
import chip.platform.ChipMdnsCallbackImpl;
import chip.platform.DiagnosticDataProviderImpl;
import chip.platform.KeyValueStoreManager;
import chip.platform.NsdManagerServiceBrowser;
import chip.platform.NsdManagerServiceResolver;
import chip.platform.PreferencesConfigurationManager;
import chip.platform.PreferencesKeyValueStoreManager;
import java.util.Arrays;

/** Retains one Android CHIP platform owner for the application process. */
public final class MatterAndroidPlatform {
    private static AndroidChipPlatform platform;
    private static MatterPrivateFabricStorage privateStorage;
    private static boolean developmentStorage;

    private MatterAndroidPlatform() {}

    /** Initialize on a worker before opening a controller. No device is paired here. */
    public static synchronized void initialize(Context context) {
        if (platform != null) {
            if (privateStorage != null) throw new IllegalStateException("Private Matter platform already initialized");
            return;
        }
        Context app = context.getApplicationContext();
        initialize(app, new PreferencesKeyValueStoreManager(app));
    }

    /** Initializes the SDK with protected storage and a durable per-install IPK. */
    public static synchronized MatterPrivateFabricStorage initializePrivate(Context context) throws Exception {
        return initializeProtected(context, false);
    }

    /** Local development uses a separate Keystore alias and SDK credential directory. */
    public static synchronized MatterPrivateFabricStorage initializeDevelopment(Context context) throws Exception {
        return initializeProtected(context, true);
    }

    private static MatterPrivateFabricStorage initializeProtected(Context context, boolean development) throws Exception {
        if (platform != null) {
            if (privateStorage == null || developmentStorage != development)
                throw new IllegalStateException("A different Matter storage profile already owns the SDK");
            return privateStorage;
        }
        Context app = context.getApplicationContext();
        var storage = new MatterPrivateFabricStorage(app, development);
        Arrays.fill(storage.identityProtectionKey(), (byte) 0);
        initialize(app, storage);
        privateStorage = storage;
        developmentStorage = development;
        return storage;
    }

    private static void initialize(Context app, KeyValueStoreManager store) {
        ChipDeviceController.loadJni();
        AndroidBleManager ble = new AndroidBleManager(app);
        platform = new AndroidChipPlatform(ble, null, store,
            new PreferencesConfigurationManager(app), new NsdManagerServiceResolver(app),
            new NsdManagerServiceBrowser(app), new ChipMdnsCallbackImpl(), new DiagnosticDataProviderImpl(app));
        ble.setAndroidChipPlatform(platform);
    }
}
