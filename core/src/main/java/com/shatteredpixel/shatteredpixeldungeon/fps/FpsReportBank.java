package com.shatteredpixel.shatteredpixeldungeon.fps;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** Reads the owner-approved recording bytes; decoding and mixing remain in Rust. */
public final class FpsReportBank {
    public static final String ASSET_PATH = "fps_audio/ak102_bodycam_bank.zip";
    public static final String MK14_MECHANICAL_PATH = "fps_audio/mk14_mechanical.wav";
    public static final String MK14_MECHANICAL_SHA256 =
            "844a79e88847f978ff7df16ccb9b4fbc74f9103d2b759b69e7a219210d9b9b1d";
    private static final int MAX_ENTRY_BYTES = 1_000_000;
    private static final String[] NAMES = {
            "ak102_indoor_01.wav", "ak102_indoor_02.wav",
            "ak102_range_01.wav", "ak102_range_02.wav"
    };
    private static final String[] SHA256 = {
            "d4ebdd5ebe4c2a20ed46d4e356885512f91e800186f9da644352dfe5d80e0fe5",
            "bcbfe7ec0a93826c20dfc3a87da4358c51980fed3e2f8e1636dadf86ae06cc79",
            "063fa5f9140cf01a15792af6024189d438bb8c09f182fcabef39725028452d50",
            "44969fffe7044ba2a19b73aaf2228c3f662c9eb79b91a870a1eeba3642019807"
    };

    private FpsReportBank() {}

    public static byte[][] read(InputStream input) throws IOException {
        byte[][] reports = new byte[NAMES.length][];
        boolean manifestSeen = false;
        try (ZipInputStream zip = new ZipInputStream(input)) {
            ZipEntry entry;
            byte[] buffer = new byte[8192];
            while ((entry = zip.getNextEntry()) != null) {
                int index = Arrays.asList(NAMES).indexOf(entry.getName());
                boolean manifest = "manifest.json".equals(entry.getName());
                if (entry.isDirectory() || (!manifest && index < 0)
                        || (manifest && manifestSeen) || (!manifest && reports[index] != null)) {
                    throw new IOException("Unexpected or duplicate bank entry: " + entry.getName());
                }
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                int count;
                while ((count = zip.read(buffer)) != -1) {
                    if (count > MAX_ENTRY_BYTES - bytes.size()) {
                        throw new IOException("Oversized bank entry: " + entry.getName());
                    }
                    bytes.write(buffer, 0, count);
                }
                zip.closeEntry();
                if (manifest) {
                    manifestSeen = true;
                } else {
                    byte[] report = bytes.toByteArray();
                    if (!SHA256[index].equals(sha256(report))) {
                        throw new IOException("Recording checksum mismatch: " + entry.getName());
                    }
                    reports[index] = report;
                }
            }
        }
        for (int i = 0; i < reports.length; i++) {
            if (reports[i] == null) throw new IOException("Missing recording: " + NAMES[i]);
        }
        if (!manifestSeen) throw new IOException("Missing bank provenance manifest");
        return reports;
    }

    /** Verify the exact packaged sample before Rust decodes it. The checksum
     * is an integrity check, not proof of recording origin or license. */
    public static byte[] verifyDedicatedReport(byte[] bytes, String expected) throws IOException {
        if (bytes == null || bytes.length <= 44 || bytes.length > 2_000_000
                || bytes[0] != 'R' || bytes[1] != 'I' || bytes[2] != 'F' || bytes[3] != 'F'
                || bytes[8] != 'W' || bytes[9] != 'A' || bytes[10] != 'V' || bytes[11] != 'E') {
            throw new IOException("Invalid dedicated WAV recording");
        }
        if (expected == null || !expected.matches("[0-9a-f]{64}")
                || !expected.equals(sha256(bytes))) {
            throw new IOException("Dedicated recording SHA-256 mismatch");
        }
        return bytes;
    }

    private static String sha256(byte[] bytes) throws IOException {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(bytes);
            char[] hex = "0123456789abcdef".toCharArray();
            StringBuilder result = new StringBuilder(64);
            for (byte value : digest) {
                result.append(hex[(value & 0xff) >>> 4]).append(hex[value & 0x0f]);
            }
            return result.toString();
        } catch (NoSuchAlgorithmException error) {
            throw new IOException("SHA-256 unavailable", error);
        }
    }
}
