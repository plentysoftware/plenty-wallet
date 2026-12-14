// Makes crates/wallet/tests/vectors/zxing-3.5.3.json: what ZXing 3.5.3 (the library Plenty Wallet 0.20.4 draws its
// barcodes with) draws for each number and format, with 0.20.4's own settings (Barcodes.encode: a margin of 1 for
// the 2D codes and 8 for the rest, UTF-8 when the number isn't plain ASCII), at the smallest size (one dot a module),
// and which numbers it can't draw. Run from the repo root:
//
//   J=$(ls ~/.gradle/caches/modules-2/files-2.1/com.google.zxing/core/3.5.3/*/core-3.5.3.jar)
//   javac -cp "$J" -d /tmp/zv tools/barcode-vectors/ZxingVectors.java
//   java -cp "$J:/tmp/zv" ZxingVectors > crates/wallet/tests/vectors/zxing-3.5.3.json

import com.google.zxing.BarcodeFormat;
import com.google.zxing.EncodeHintType;
import com.google.zxing.MultiFormatWriter;
import com.google.zxing.common.BitMatrix;
import java.util.*;

public class ZxingVectors {
    static final Set<String> TWO_D = new HashSet<>(Arrays.asList("QR_CODE", "PDF_417", "AZTEC", "DATA_MATRIX"));

    static String esc(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\') b.append('\\').append(c);
            else if (c < 0x20) b.append(String.format("\\u%04x", (int) c));
            else b.append(c);
        }
        return b.append('"').toString();
    }

    public static void main(String[] args) throws Exception {
        String[][] cases = {
            {"QR_CODE", "https://plentysoftware.org"},
            {"QR_CODE", "Café ☕ 42"},
            {"QR_CODE", "PLENTY-0001"},
            {"CODE_128", "FRESH-0042"},
            {"CODE_128", "123456789012"},
            {"CODE_128", "Café"},
            {"EAN_13", "9300601482214"},
            {"EAN_13", "930060148221"},
            {"EAN_13", "9300601482215"},
            {"EAN_13", "12345"},
            {"EAN_13", "ABCDEFGHIJKLM"},
            {"PDF_417", "M1SMITH/JOHN          EABC123 BNEMELQF 0612 339Y012A0042 100"},
            {"PDF_417", "Home game 2 of 4"},
            {"AZTEC", "TICKET-2026-12-05-0042"},
            {"AZTEC", "Ünïcödé"},
            {"DATA_MATRIX", "0101234567890128"},
            {"DATA_MATRIX", "Hello, Plenty Wallet"},
            {"CODE_39", "ABC-123"},
            {"CODE_39", "abc"},
            {"CODE_93", "ABC123"},
            {"CODE_93", "wallet"},
            {"EAN_8", "96385074"},
            {"EAN_8", "9638507"},
            {"EAN_8", "96385075"},
            {"UPC_A", "036000291452"},
            {"UPC_A", "03600029145"},
            {"UPC_A", "036000291453"},
            {"UPC_E", "01234565"},
            {"UPC_E", "0123456"},
            {"UPC_E", "91234565"},
            {"ITF", "00012345678905"},
            {"ITF", "1234"},
            {"ITF", "123"},
            {"ITF", "12AB"},
            {"CODABAR", "A40156B"},
            {"CODABAR", "40156"},
            {"CODABAR", "A40156X"},
        };
        StringBuilder out = new StringBuilder();
        out.append("{\n  \"about\": \"ZXing 3.5.3 with Plenty Wallet 0.20.4's settings (margin 1 for 2D codes, 8 for the rest; UTF-8 for non-ASCII), at the smallest size. Made by tools/barcode-vectors/ZxingVectors.java.\",\n  \"vectors\": [");
        boolean first = true;
        for (String[] c : cases) {
            String format = c[0], text = c[1];
            Map<EncodeHintType, Object> hints = new HashMap<>();
            hints.put(EncodeHintType.MARGIN, TWO_D.contains(format) ? 1 : 8);
            boolean wide = false;
            for (char ch : text.toCharArray()) if (ch > 127) wide = true;
            if (wide) hints.put(EncodeHintType.CHARACTER_SET, "UTF-8");
            out.append(first ? "\n" : ",\n");
            first = false;
            out.append("    {\"format\": ").append(esc(format)).append(", \"text\": ").append(esc(text));
            try {
                BitMatrix m = new MultiFormatWriter().encode(text, BarcodeFormat.valueOf(format), 0, 0, hints);
                out.append(", \"ok\": true, \"width\": ").append(m.getWidth()).append(", \"height\": ").append(m.getHeight()).append(", \"rows\": [");
                // a 1D code's rows are all the same: one row is enough
                int rows = TWO_D.contains(format) ? m.getHeight() : 1;
                for (int y = 0; y < rows; y++) {
                    StringBuilder r = new StringBuilder();
                    for (int x = 0; x < m.getWidth(); x++) r.append(m.get(x, y) ? '1' : '0');
                    out.append(y == 0 ? "\n      " : ",\n      ").append(esc(r.toString()));
                }
                out.append("\n    ]}");
            } catch (Exception e) {
                out.append(", \"ok\": false}");
            }
        }
        out.append("\n  ]\n}\n");
        System.out.print(out);
    }
}
