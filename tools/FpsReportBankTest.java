import com.shatteredpixel.shatteredpixeldungeon.fps.FpsReportBank;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.IOException;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

public final class FpsReportBankTest {
    private static void reject(byte[] bytes) throws IOException {
        try {
            FpsReportBank.read(new ByteArrayInputStream(bytes));
            throw new AssertionError("Invalid bank accepted");
        } catch (IOException expected) {
            // Correct: fail before handing incomplete/corrupt takes to JNI.
        }
    }

    private static byte[] archive(String name, byte[] data) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            zip.putNextEntry(new ZipEntry(name));
            zip.write(data);
            zip.closeEntry();
        }
        return bytes.toByteArray();
    }

    private static void rejectDedicated(byte[] sample, String checksum) throws IOException {
        try {
            FpsReportBank.verifyDedicatedReport(sample, checksum);
            throw new AssertionError("Invalid dedicated recording accepted");
        } catch (IOException expected) {
            // Invalid bytes must never reach the native decoder.
        }
    }

    private static void testDedicatedIntegrity() throws IOException {
        // Header-shaped test bytes are not a sound asset; decoding remains Rust's job.
        byte[] sample = new byte[45];
        byte[] riff = {'R', 'I', 'F', 'F'};
        byte[] wave = {'W', 'A', 'V', 'E'};
        System.arraycopy(riff, 0, sample, 0, 4);
        System.arraycopy(wave, 0, sample, 8, 4);
        String checksum;
        try {
            byte[] digest = java.security.MessageDigest.getInstance("SHA-256").digest(sample);
            StringBuilder hex = new StringBuilder();
            for (byte value : digest) hex.append(String.format("%02x", value & 0xff));
            checksum = hex.toString();
        } catch (java.security.NoSuchAlgorithmException error) {
            throw new IOException(error);
        }
        if (FpsReportBank.verifyDedicatedReport(sample, checksum) != sample) {
            throw new AssertionError("Verified bytes must be passed unchanged");
        }
        rejectDedicated(sample, null);
        rejectDedicated(sample, "invalid");
        sample[44] = 1;
        rejectDedicated(sample, checksum);
        rejectDedicated(new byte[0], checksum);
        rejectDedicated(new byte[2_000_001], checksum);
    }

    private static void rejectMemoryWave(byte[] stored, int expectedLength) throws IOException {
        try {
            FpsReportBank.readMemoryWave(new ByteArrayInputStream(stored), expectedLength);
            throw new AssertionError("Invalid packaged WAV accepted");
        } catch (IOException expected) {
            // Corrupt, truncated and oversized entries do not reach JNI.
        }
    }

    private static void testPackagedMemoryWave(byte[] original) throws IOException {
        // AssetManager exposes a decompressed stream, like ZipInputStream here.
        try (java.util.zip.ZipInputStream zip = new java.util.zip.ZipInputStream(
                new ByteArrayInputStream(archive("take.pcmwave", original)))) {
            zip.getNextEntry();
            byte[] wave = FpsReportBank.readMemoryWave(zip, original.length);
            if (!java.util.Arrays.equals(original, wave)) {
                throw new AssertionError("Audio changed by lossless packaging");
            }
        }
        rejectMemoryWave(original, original.length + 1);
        rejectMemoryWave(original, original.length - 1);
        rejectMemoryWave(original, 2_000_001);
        byte[] invalidHeader = original.clone();
        invalidHeader[0] = 'X';
        rejectMemoryWave(invalidHeader, original.length);
    }

    public static void main(String[] args) throws IOException {
        testDedicatedIntegrity();
        reject(new byte[0]);
        reject(archive("unexpected.wav", new byte[1]));
        reject(archive("manifest.json", new byte[1_000_001]));
        reject(archive("ak102_indoor_01.wav", new byte[100]));
        if (args.length >= 1 && !args[0].isEmpty()) {
            byte[][] reports = FpsReportBank.read(new FileInputStream(args[0]));
            if (reports.length != 4) throw new AssertionError("Expected four takes");
            for (byte[] report : reports) {
                if (report.length < 44 || report[0] != 'R' || report[8] != 'W') {
                    throw new AssertionError("Expected WAV recording");
                }
            }
            System.out.println("Approved bank: four verified WAV recordings");
        }
        if (args.length >= 2) {
            byte[] original = java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(args[1]));
            FpsReportBank.verifyDedicatedReport(original, FpsReportBank.MK14_MECHANICAL_SHA256);
            testPackagedMemoryWave(original);
            original[original.length - 1] ^= 1;
            rejectDedicated(original, FpsReportBank.MK14_MECHANICAL_SHA256);
            System.out.println("Approved Mk14 mechanical recording: original bytes verified");
        }
        if (args.length >= 3) {
            byte[][] pistols = FpsReportBank.readPistols(new FileInputStream(args[2]));
            if (pistols.length != 6) throw new AssertionError("Expected six pistol recordings");
            try {
                FpsReportBank.readPistols(new ByteArrayInputStream(archive("pm_report.wav", new byte[100])));
                throw new AssertionError("Corrupt pistol bank accepted");
            } catch (IOException expected) { }
            System.out.println("Approved pistol bank: six verified WAV recordings");
        }
        System.out.println("Invalid bank cases rejected");
    }
}
