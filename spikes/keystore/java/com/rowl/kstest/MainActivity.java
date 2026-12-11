package com.rowl.kstest;

import android.app.Activity;
import android.os.Build;
import android.os.Bundle;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyInfo;
import android.security.keystore.KeyProperties;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.security.Key;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.spec.ECGenParameterSpec;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONException;
import org.json.JSONObject;

// K34 spike: direct AndroidKeyStore Ed25519 signing and AES-256-GCM wrapping
// of a random Ed25519 seed. Runs everything on a background thread, writes one
// compact "KS_REPORT <json>" log line, then finishes the activity.
public final class MainActivity extends Activity {
    private static final String TAG = "KSTEST";
    private static final String REPORT_PREFIX = "KS_REPORT ";
    private static final int DATA_LEN = 1024;
    private static final int SIGN_WARMUP = 3;
    private static final int SIGN_N = 10;
    private static final int WRAP_WARMUP = 3;
    private static final int WRAP_N = 10;
    private static final String ALIAS_ED25519 = "rowl_kstest_ed25519";
    private static final String ALIAS_ED25519_WARM = "rowl_kstest_ed25519_warm";
    private static final String ALIAS_ED25519_EC = "rowl_kstest_ed25519_ec";
    private static final String ALIAS_ED25519_EC_WARM = "rowl_kstest_ed25519_ec_warm";
    private static final String ALIAS_WRAP = "rowl_kstest_aes_wrap";
    private static final String ALIAS_WRAP_SB = "rowl_kstest_aes_wrap_strongbox";

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    JSONObject report = buildReport();
                    Log.i(TAG, REPORT_PREFIX + report.toString());
                } catch (Throwable t) {
                    try {
                        JSONObject report = new JSONObject();
                        report.put("ok", false);
                        report.put("fatal_error", err(t));
                        Log.i(TAG, REPORT_PREFIX + report.toString());
                    } catch (Exception ignored) {
                        Log.i(TAG, REPORT_PREFIX + "{\"ok\":false}");
                    }
                } finally {
                    runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            finish();
                        }
                    });
                }
            }
        }).start();
    }

    private JSONObject buildReport() throws JSONException {
        JSONObject root = new JSONObject();
        root.put("device", deviceObject());
        byte[] data = makeData();
        root.put("data_len_bytes", DATA_LEN);
        root.put("data_hex", hex(data));
        root.put("direct", runDirect(data));
        root.put("wrap", runWrap(false));
        root.put("wrap_strongbox", runWrap(true));
        return root;
    }

    private static JSONObject deviceObject() throws JSONException {
        JSONObject d = new JSONObject();
        d.put("manufacturer", Build.MANUFACTURER);
        d.put("model", Build.MODEL);
        d.put("android_release", Build.VERSION.RELEASE);
        d.put("sdk_int", Build.VERSION.SDK_INT);
        return d;
    }

    // Fixed 1 KiB test vector: byte[i] = i % 251.
    private static byte[] makeData() {
        byte[] data = new byte[DATA_LEN];
        for (int i = 0; i < data.length; i++) {
            data[i] = (byte) (i % 251);
        }
        return data;
    }

    // (a) Direct Keystore Ed25519: try the dedicated algorithm first
    // (API 33+), fall back to an EC key pair on the "ed25519" curve.
    private JSONObject runDirect(byte[] data) {
        JSONObject o = new JSONObject();
        try {
            o.put("ok", false);
            KeyPair kp = null;
            String method = null;
            String primaryError = null;
            double keygenMs = 0.0;
            if (Build.VERSION.SDK_INT >= 33) {
                try {
                    deleteAlias(ALIAS_ED25519);
                    deleteAlias(ALIAS_ED25519_WARM);
                    KeyPairGenerator warm = KeyPairGenerator.getInstance("Ed25519", "AndroidKeyStore");
                    warm.initialize(new KeyGenParameterSpec.Builder(ALIAS_ED25519_WARM,
                            KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                            .setDigests(KeyProperties.DIGEST_NONE).build());
                    warm.generateKeyPair();
                    deleteAlias(ALIAS_ED25519_WARM);
                    KeyPairGenerator kpg = KeyPairGenerator.getInstance("Ed25519", "AndroidKeyStore");
                    kpg.initialize(new KeyGenParameterSpec.Builder(ALIAS_ED25519,
                            KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                            .setDigests(KeyProperties.DIGEST_NONE).build());
                    long t0 = System.nanoTime();
                    kp = kpg.generateKeyPair();
                    keygenMs = elapsedMs(t0);
                    method = "Ed25519";
                    // AndroidKeyStore may silently fall back to its default EC curve (P-256).
                    if (hex(kp.getPublic().getEncoded()).contains("2a8648ce3d030107")) {
                        primaryError = "getInstance(\"Ed25519\") silently produced P-256 key: "
                                + hex(kp.getPublic().getEncoded());
                        kp = null;
                        method = null;
                    }
                } catch (Throwable t) {
                    primaryError = err(t);
                }
            } else {
                primaryError = "SDK<33";
            }
            if (kp == null) {
                try {
                    deleteAlias(ALIAS_ED25519_EC);
                    deleteAlias(ALIAS_ED25519_EC_WARM);
                    KeyPairGenerator warm = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC,
                            "AndroidKeyStore");
                    warm.initialize(new KeyGenParameterSpec.Builder(ALIAS_ED25519_EC_WARM,
                            KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                            .setDigests(KeyProperties.DIGEST_NONE)
                            .setAlgorithmParameterSpec(new ECGenParameterSpec("ed25519"))
                            .build());
                    warm.generateKeyPair();
                    deleteAlias(ALIAS_ED25519_EC_WARM);
                    KeyPairGenerator kpg = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC,
                            "AndroidKeyStore");
                    kpg.initialize(new KeyGenParameterSpec.Builder(ALIAS_ED25519_EC,
                            KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                            .setDigests(KeyProperties.DIGEST_NONE)
                            .setAlgorithmParameterSpec(new ECGenParameterSpec("ed25519"))
                            .build());
                    long t0 = System.nanoTime();
                    kp = kpg.generateKeyPair();
                    keygenMs = elapsedMs(t0);
                    method = "EC:ed25519";
                } catch (Throwable t) {
                    o.put("primary_error", primaryError);
                    o.put("fallback_error", err(t));
                    return o;
                }
            }
            if (primaryError != null) {
                o.put("primary_error", primaryError);
            }
            o.put("method", method);
            o.put("key_generation_ms", stats(new double[]{keygenMs}, 1));
            PublicKey pub = kp.getPublic();
            byte[] enc = pub.getEncoded();
            // Positive check: X.509 SPKI for Ed25519 is 44 bytes with OID 1.3.101.112 (06 03 2b 65 70).
            boolean isEd = enc != null && enc.length == 44 && hex(enc).contains("06032b6570");
            o.put("public_key_is_ed25519", isEd);
            if (!isEd) {
                o.put("error", "key is not Ed25519 (SPKI " + hex(enc) + ")");
                return o;
            }
            o.put("public_key_hex", hex(rawPublicKey(enc)));
            if (enc != null && enc.length != 44 && enc.length != 32) {
                o.put("public_key_encoded_hex", hex(enc));
            }
            Signature sig = newSignatureFor(kp.getPrivate());
            o.put("signature_algorithm", sig.getAlgorithm());
            for (int i = 0; i < SIGN_WARMUP; i++) {
                sig.initSign(kp.getPrivate());
                sig.update(data);
                sig.sign();
            }
            double[] samples = new double[SIGN_N];
            byte[] sigBytes = null;
            for (int i = 0; i < SIGN_N; i++) {
                long t0 = System.nanoTime();
                sig.initSign(kp.getPrivate());
                sig.update(data);
                byte[] s = sig.sign();
                samples[i] = elapsedMs(t0);
                if (i == 0) {
                    sigBytes = s;
                }
            }
            o.put("signature_hex", hex(sigBytes));
            o.put("signature_ms", stats(samples, SIGN_WARMUP));
            o.put("key_info", keyInfo(kp.getPrivate()));
            o.put("ok", true);
        } catch (Throwable t) {
            try {
                o.put("ok", false);
                if (!o.has("error")) {
                    o.put("error", err(t));
                }
            } catch (Exception ignored) {
            }
        }
        return o;
    }

    // (b) Wrap a random 32-byte Ed25519 seed with an AndroidKeyStore
    // AES-256-GCM key, persist IV || ciphertext in the files dir, read it
    // back and decrypt. With strongBox=true the same is attempted with a
    // StrongBox-backed key and reported separately.
    private JSONObject runWrap(boolean strongBox) {
        JSONObject o = new JSONObject();
        String alias = strongBox ? ALIAS_WRAP_SB : ALIAS_WRAP;
        String fileName = strongBox ? "wrapped_seed_strongbox.bin" : "wrapped_seed.bin";
        try {
            o.put("ok", false);
            o.put("strongbox_requested", strongBox);
            String warmAlias = alias + "_warm";
            deleteAlias(alias);
            deleteAlias(warmAlias);
            KeyGenerator warmKg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            warmKg.init(aesSpec(warmAlias, strongBox));
            warmKg.generateKey();
            deleteAlias(warmAlias);
            KeyGenerator kg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            kg.init(aesSpec(alias, strongBox));
            long t0 = System.nanoTime();
            SecretKey key = (SecretKey) kg.generateKey();
            double keygenMs = elapsedMs(t0);
            o.put("key_generation_ms", stats(new double[]{keygenMs}, 1));
            o.put("key_info", keyInfo(key));
            byte[] seed = new byte[32];
            new SecureRandom().nextBytes(seed);
            Encrypted first = encryptWith(key, seed);
            File outFile = new File(getFilesDir(), fileName);
            writeStored(outFile, first.iv, first.ct);
            byte[] stored = readAll(outFile);
            if (stored.length < 12) {
                throw new IllegalStateException("stored data too short");
            }
            byte[] iv = Arrays.copyOfRange(stored, 0, 12);
            byte[] ct = Arrays.copyOfRange(stored, 12, stored.length);
            byte[] pt = decryptWith(key, iv, ct);
            boolean allEqual = Arrays.equals(seed, pt);
            o.put("stored_file", fileName);
            o.put("stored_len_bytes", stored.length);
            o.put("roundtrip_equal", allEqual);
            for (int i = 0; i < WRAP_WARMUP; i++) {
                Encrypted e = encryptWith(key, seed);
                byte[] back = decryptWith(key, e.iv, e.ct);
                if (!Arrays.equals(seed, back)) {
                    allEqual = false;
                }
            }
            double[] encSamples = new double[WRAP_N];
            double[] decSamples = new double[WRAP_N];
            for (int i = 0; i < WRAP_N; i++) {
                long t1 = System.nanoTime();
                Encrypted e = encryptWith(key, seed);
                encSamples[i] = elapsedMs(t1);
                long t2 = System.nanoTime();
                byte[] back = decryptWith(key, e.iv, e.ct);
                decSamples[i] = elapsedMs(t2);
                if (!Arrays.equals(seed, back)) {
                    allEqual = false;
                }
            }
            o.put("encrypt_ms", stats(encSamples, WRAP_WARMUP));
            o.put("decrypt_ms", stats(decSamples, WRAP_WARMUP));
            o.put("ok", allEqual);
            if (!allEqual) {
                o.put("error", "roundtrip mismatch");
            }
        } catch (Throwable t) {
            try {
                o.put("ok", false);
                if (!o.has("error")) {
                    o.put("error", err(t));
                }
            } catch (Exception ignored) {
            }
        }
        return o;
    }

    private static KeyGenParameterSpec aesSpec(String alias, boolean strongBox) {
        KeyGenParameterSpec.Builder b = new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setUserAuthenticationRequired(false)
                .setRandomizedEncryptionRequired(true);
        if (strongBox) {
            b.setIsStrongBoxBacked(true);
        }
        return b.build();
    }

    private static Signature newSignatureFor(PrivateKey pk) throws Exception {
        Exception last = null;
        String[] names = new String[]{"Ed25519", "NONEwithEd25519"};
        for (int i = 0; i < names.length; i++) {
            try {
                Signature s = Signature.getInstance(names[i]);
                s.initSign(pk);
                return s;
            } catch (Exception e) {
                last = e;
            }
        }
        if (last != null) {
            throw last;
        }
        throw new IllegalStateException("no signature algorithm");
    }

    // Raw 32-byte Ed25519 public key: an X.509 SubjectPublicKeyInfo encoding
    // is 44 bytes with the raw key as the last 32 bytes.
    private static byte[] rawPublicKey(byte[] enc) {
        if (enc == null || enc.length < 32) {
            throw new IllegalStateException("public key encoding missing or short");
        }
        if (enc.length == 32) {
            return Arrays.copyOf(enc, enc.length);
        }
        return Arrays.copyOfRange(enc, enc.length - 32, enc.length);
    }

    private static JSONObject keyInfo(Key key) throws JSONException {
        JSONObject o = new JSONObject();
        try {
            o.put("algorithm", key.getAlgorithm());
            KeyInfo info;
            if (key instanceof SecretKey) {
                javax.crypto.SecretKeyFactory skf = javax.crypto.SecretKeyFactory.getInstance(
                        key.getAlgorithm(), "AndroidKeyStore");
                info = (KeyInfo) skf.getKeySpec((SecretKey) key, KeyInfo.class);
            } else {
                java.security.KeyFactory kf;
                try {
                    kf = java.security.KeyFactory.getInstance(key.getAlgorithm(), "AndroidKeyStore");
                } catch (Exception e) {
                    // AndroidKeyStore exposes Ed25519 private keys as "EdDSA"/"XDH" but
                    // registers no KeyFactory under those names; the EC one accepts them.
                    kf = java.security.KeyFactory.getInstance("EC", "AndroidKeyStore");
                    o.put("key_factory", "EC");
                }
                info = (KeyInfo) kf.getKeySpec(key, KeyInfo.class);
            }
            o.put("inside_secure_hardware", info.isInsideSecureHardware());
            if (Build.VERSION.SDK_INT >= 31) {
                int lvl = info.getSecurityLevel();
                o.put("security_level", lvl);
                o.put("security_level_name", securityLevelName(lvl));
            }
        } catch (Throwable t) {
            if (!o.has("algorithm")) {
                try {
                    o.put("algorithm", key.getAlgorithm());
                } catch (Exception ignored) {
                }
            }
            o.put("error", err(t));
        }
        return o;
    }

    private static String securityLevelName(int lvl) {
        switch (lvl) {
            case 1:
                return "TRUSTED_ENVIRONMENT";
            case 2:
                return "STRONGBOX_SECURE_ENVIRONMENT";
            default:
                return "UNKNOWN_OR_OTHER";
        }
    }

    private static void deleteAlias(String alias) throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        if (ks.containsAlias(alias)) {
            ks.deleteEntry(alias);
        }
    }

    private static final class Encrypted {
        private final byte[] iv;
        private final byte[] ct;

        private Encrypted(byte[] iv, byte[] ct) {
            this.iv = iv;
            this.ct = ct;
        }
    }

    private static Encrypted encryptWith(SecretKey key, byte[] pt) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.ENCRYPT_MODE, key);
        byte[] ct = c.doFinal(pt);
        return new Encrypted(c.getIV(), ct);
    }

    private static byte[] decryptWith(SecretKey key, byte[] iv, byte[] ct) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
        return c.doFinal(ct);
    }

    private static void writeStored(File file, byte[] iv, byte[] ct) throws IOException {
        FileOutputStream fos = new FileOutputStream(file);
        try {
            fos.write(iv);
            fos.write(ct);
        } finally {
            fos.close();
        }
    }

    private static byte[] readAll(File file) throws IOException {
        FileInputStream in = new FileInputStream(file);
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
            return out.toByteArray();
        } finally {
            in.close();
        }
    }

    // Summary statistics in milliseconds. p99 uses linear interpolation
    // between closest ranks; with n=1 it is the single sample.
    private static JSONObject stats(double[] samplesMs, int warmupDropped) throws JSONException {
        JSONObject o = new JSONObject();
        double[] s = Arrays.copyOf(samplesMs, samplesMs.length);
        Arrays.sort(s);
        o.put("n", s.length);
        o.put("warmup_dropped", warmupDropped);
        if (s.length == 0) {
            o.put("min_ms", 0.0);
            o.put("median_ms", 0.0);
            o.put("p99_ms", 0.0);
            o.put("max_ms", 0.0);
            return o;
        }
        double median;
        if (s.length % 2 == 1) {
            median = s[s.length / 2];
        } else {
            median = (s[s.length / 2 - 1] + s[s.length / 2]) / 2.0;
        }
        double p99;
        if (s.length == 1) {
            p99 = s[0];
        } else {
            double rank = 0.99d * (s.length - 1);
            int lo = (int) Math.floor(rank);
            int hi = (int) Math.ceil(rank);
            if (lo == hi) {
                p99 = s[lo];
            } else {
                p99 = s[lo] + (s[hi] - s[lo]) * (rank - lo);
            }
        }
        o.put("min_ms", round3(s[0]));
        o.put("median_ms", round3(median));
        o.put("p99_ms", round3(p99));
        o.put("max_ms", round3(s[s.length - 1]));
        return o;
    }

    private static double round3(double v) {
        return Math.round(v * 1000.0) / 1000.0;
    }

    private static double elapsedMs(long t0) {
        return (System.nanoTime() - t0) / 1000000.0d;
    }

    private static String hex(byte[] data) {
        if (data == null) {
            return "";
        }
        char[] digits = "0123456789abcdef".toCharArray();
        StringBuilder sb = new StringBuilder(data.length * 2);
        for (int i = 0; i < data.length; i++) {
            sb.append(digits[(data[i] >> 4) & 0x0f]);
            sb.append(digits[data[i] & 0x0f]);
        }
        return sb.toString();
    }

    private static String err(Throwable t) {
        String m = t.getMessage();
        String s = t.getClass().getSimpleName() + (m == null ? "" : ": " + m);
        s = s.replace('\n', ' ').replace('\r', ' ');
        if (s.length() > 180) {
            s = s.substring(0, 180);
        }
        return s;
    }
}
