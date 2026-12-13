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

    public static void main(String[] args) throws IOException {
        reject(new byte[0]);
        reject(archive("unexpected.wav", new byte[1]));
        reject(archive("manifest.json", new byte[1_000_001]));
        reject(archive("ak102_indoor_01.wav", new byte[100]));
        if (args.length == 1) {
            byte[][] reports = FpsReportBank.read(new FileInputStream(args[0]));
            if (reports.length != 4) throw new AssertionError("Expected four takes");
            for (byte[] report : reports) {
                if (report.length < 44 || report[0] != 'R' || report[8] != 'W') {
                    throw new AssertionError("Expected WAV recording");
                }
            }
            System.out.println("Approved bank: four verified WAV recordings");
        }
        System.out.println("Invalid bank cases rejected");
    }
}
