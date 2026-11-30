// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.omnix.nexus;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import android.util.Base64;
import chip.platform.KeyValueStoreManager;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Android CHIP storage protected by a per-install Android Keystore key. */
public final class MatterPrivateFabricStorage implements KeyValueStoreManager {
    private static final String ALIAS = "xyz.omniecosystem.omnix.matter.private-fabric.v1";
    private static final String IPK = "host/fabric-ipk";
    private static final String CONTROLLER_ID = "host/controller-identity";
    private static final int IV_BYTES = 12;
    private static final int TAG_BYTES = 16;
    private static final byte VERSION = 1;
    private final File directory;
    private final SecretKey key;
    private boolean failed;

    MatterPrivateFabricStorage(Context context, boolean development) throws Exception {
        String suffix = development ? "-development" : "";
        String alias = ALIAS + suffix;
        directory = new File(context.getNoBackupFilesDir(), "omnix-matter-private-fabric-v1" + suffix);
        if (!directory.isDirectory() && !directory.mkdir())
            throw new IllegalStateException("Could not create private Matter storage");
        var keyStore = KeyStore.getInstance("AndroidKeyStore");
        keyStore.load(null);
        var existing = keyStore.getKey(alias, null);
        if (existing == null) {
            if (hasRecords()) throw new IllegalStateException("Private Matter storage key is unavailable");
            var generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            generator.init(new KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).build());
            key = generator.generateKey();
        } else {
            if (!(existing instanceof SecretKey)) throw new IllegalStateException("Invalid Matter storage key");
            key = (SecretKey) existing;
        }
    }

    /** Private 16-byte identity protection key for the patched SDK's controller params. */
    public synchronized byte[] identityProtectionKey() throws Exception {
        requireHealthy();
        var saved = read(IPK);
        if (saved != null) {
            if (saved.length != 16) throw new IllegalStateException("Invalid saved Matter fabric key");
            return saved;
        }
        if (hasRecords()) throw new IllegalStateException("Saved Matter fabric key is missing");
        byte[] fresh = new byte[16];
        new SecureRandom().nextBytes(fresh);
        write(IPK, fresh);
        return fresh;
    }

    synchronized void bindControllerIdentity(byte[] identity) throws Exception {
        requireHealthy();
        byte[] previous = read(CONTROLLER_ID);
        if (previous == null) write(CONTROLLER_ID, identity);
        else if (!MessageDigest.isEqual(previous, identity))
            throw new IllegalStateException("Stored Matter controller identity changed");
    }

    @Override public synchronized String get(String name) {
        requireHealthy();
        try {
            byte[] value = read("sdk/" + name);
            if (value == null) return null;
            try { return new String(value, StandardCharsets.UTF_8); }
            finally { Arrays.fill(value, (byte) 0); }
        } catch (Exception error) { throw storageFailure(error); }
    }

    @Override public synchronized void set(String name, String value) {
        requireHealthy();
        byte[] bytes = value.getBytes(StandardCharsets.UTF_8);
        try { write("sdk/" + name, bytes); }
        catch (Exception error) { throw storageFailure(error); }
        finally { Arrays.fill(bytes, (byte) 0); }
    }

    @Override public synchronized void delete(String name) {
        requireHealthy();
        try {
            AtomicFile record = record("sdk/" + name);
            record.delete();
            if (exists(record)) throw new IllegalStateException("Could not remove Matter storage record");
        } catch (Exception error) { throw storageFailure(error); }
    }

    private boolean hasRecords() {
        String[] records = directory.list();
        if (records == null) throw new IllegalStateException("Private Matter storage is inaccessible");
        return records.length != 0;
    }

    private AtomicFile record(String name) throws Exception {
        byte[] digest = MessageDigest.getInstance("SHA-256").digest(name.getBytes(StandardCharsets.UTF_8));
        String filename = Base64.encodeToString(digest, Base64.URL_SAFE | Base64.NO_WRAP | Base64.NO_PADDING);
        return new AtomicFile(new File(directory, filename));
    }

    private static boolean exists(AtomicFile record) {
        File file = record.getBaseFile();
        return file.exists() || new File(file.getPath() + ".bak").exists() || new File(file.getPath() + ".new").exists();
    }

    private byte[] read(String name) throws Exception {
        var record = record(name);
        if (!exists(record)) return null;
        byte[] bytes = record.readFully();
        if (bytes.length < 1 + IV_BYTES + TAG_BYTES || bytes[0] != VERSION)
            throw new IllegalStateException("Invalid Matter storage record");
        var cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BYTES * 8, bytes, 1, IV_BYTES));
        cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
        return cipher.doFinal(bytes, 1 + IV_BYTES, bytes.length - 1 - IV_BYTES);
    }

    private void write(String name, byte[] value) throws Exception {
        var cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.ENCRYPT_MODE, key);
        cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
        byte[] iv = cipher.getIV();
        if (iv.length != IV_BYTES) throw new IllegalStateException("Unexpected Matter encryption nonce");
        byte[] sealed = cipher.doFinal(value);
        byte[] bytes = ByteBuffer.allocate(1 + IV_BYTES + sealed.length).put(VERSION).put(iv).put(sealed).array();
        var record = record(name);
        FileOutputStream stream = record.startWrite();
        try {
            stream.write(bytes);
            stream.getFD().sync();
            record.finishWrite(stream);
        } catch (Exception error) {
            record.failWrite(stream);
            throw error;
        }
        // AtomicFile reports some filesystem errors through logging instead of throwing.
        if (!MessageDigest.isEqual(bytes, record.readFully()))
            throw new IllegalStateException("Matter storage write did not commit");
    }

    private void requireHealthy() {
        if (failed) throw new IllegalStateException("Protected Matter storage is unavailable");
    }

    private IllegalStateException storageFailure(Exception cause) {
        failed = true;
        return new IllegalStateException("Could not access protected Matter storage", cause);
    }
}
