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

    public static final String PISTOL_ASSET_PATH = "fps_audio/pistol_audio_bank.zip";
    private static final String[] PISTOL_NAMES = {
        "pm_report.wav", "pm_reload.wav", "desert_eagle_report.wav",
        "desert_eagle_report_alt.wav", "desert_eagle_last_round.wav", "desert_eagle_slide_release.wav"
    };
    private static final String[] PISTOL_SHA256 = {
        "e5afbf1d582748fd5eee5b6ba21849a76960f75d517f5a8a3d161fbce51419fb",
        "2d4574dfcee905fa333ece8d4b4a4969dd469d7a998a10c60e7ae34169e913fd",
        "834345212f23b71bbdc1f096d3f4dbf14799bead64b22c8df2fd6335a04c3fa6",
        "be1a462060cc0a51f7028a10cc8534f26183d142c18aa77ccfa809d66d8efb34",
        "8cd7da5b4eeae2fed7e936c69b9cac505dc36d8ea018d38fb2f809798842c17e",
        "1c8c98eac810eedc42586e4e2c9956f23dc7b685c62848eca36122fe8fa71821"
    };

    private FpsReportBank() {}

    public static byte[][] read(InputStream input) throws IOException {
        return readBank(input, NAMES, SHA256);
    }

    public static byte[][] readPistols(InputStream input) throws IOException {
        return readBank(input, PISTOL_NAMES, PISTOL_SHA256);
    }

    private static byte[][] readBank(InputStream input, String[] names, String[] hashes) throws IOException {
        byte[][] reports = new byte[names.length][];
        boolean manifestSeen = false;
        try (ZipInputStream zip = new ZipInputStream(input)) {
            ZipEntry entry;
            byte[] buffer = new byte[8192];
            while ((entry = zip.getNextEntry()) != null) {
                int index = Arrays.asList(names).indexOf(entry.getName());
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
                    if (!hashes[index].equals(sha256(report))) {
                        throw new IOException("Recording checksum mismatch: " + entry.getName());
                    }
                    reports[index] = report;
                }
            }
        }
        for (int i = 0; i < reports.length; i++) {
            if (reports[i] == null) throw new IOException("Missing recording: " + names[i]);
        }
        if (!manifestSeen) throw new IOException("Missing bank provenance manifest");
        return reports;
    }

    /** Reads a WAV from an APK asset stream without relying on openFd,
     * which is unavailable for compressed Android assets. */
    public static byte[] readMemoryWave(InputStream input, int expectedLength) throws IOException {
        if (expectedLength <= 44 || expectedLength > 2_000_000) {
            throw new IOException("Invalid expected memory WAV length");
        }
        byte[] bytes = new byte[expectedLength];
        int offset = 0;
        while (offset < bytes.length) {
            int read = input.read(bytes, offset, bytes.length - offset);
            if (read <= 0) throw new IOException("Truncated memory WAV");
            offset += read;
        }
        if (input.read() != -1 || !hasWaveHeader(bytes)) {
            throw new IOException("Invalid memory WAV length or header");
        }
        return bytes;
    }

    private static boolean hasWaveHeader(byte[] bytes) {
        return bytes[0] == 'R' && bytes[1] == 'I' && bytes[2] == 'F' && bytes[3] == 'F'
                && bytes[8] == 'W' && bytes[9] == 'A' && bytes[10] == 'V' && bytes[11] == 'E';
    }

    /** Verify the exact packaged sample before Rust decodes it. The checksum
     * is an integrity check, not proof of recording origin or license. */
    public static byte[] verifyDedicatedReport(byte[] bytes, String expected) throws IOException {
        if (bytes == null || bytes.length <= 44 || bytes.length > 2_000_000
                || !hasWaveHeader(bytes)) {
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
