import flash.swf.SwfDecoder;
import java.io.ByteArrayInputStream;
import java.io.InputStream;

/** Exercise SwfDecoder's byte[] and InputStream read paths under JaCoCo. */
public class SwfDecoderProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    static byte[] arr(int... v) {
        byte[] b = new byte[v.length];
        for (int i = 0; i < v.length; i++) b[i] = (byte) v[i];
        return b;
    }

    public static void main(String[] args) {
        // byte[] constructor: little-endian integers and bit reads.
        safe(() -> {
            SwfDecoder d = new SwfDecoder(arr(0x34, 0x12, 0x78, 0x56, 0x34, 0x12,
                                               0xE8, 0x03, 0x00, 0x00, 0xFF, 0x0F), 10);
            d.readUI8(); d.readUI16(); d.readSI32(); d.readUI32(); d.read64();
            d.readFixed8(); d.readFloat(); d.readSI16();
            d.syncBits();
            d.readBit(); d.readUBits(8); d.readUBits(12); d.readSBits(7);
            d.readUBits(0);
            d.getOffset();
        });
        safe(() -> {
            SwfDecoder d = new SwfDecoder(arr(0x81, 0x80, 0x80, 0x80, 0x01), 10);
            d.readSBits(32); d.readUI16(); d.readUI8(); d.readUI8(); // exhausted -> -1
            d.readUI16();
        });
        safe(() -> new SwfDecoder(arr(1), 10).readSBits(33)); // SwfFormatException
        safe(() -> new SwfDecoder(arr(0x34, 0x12), 10).readFully(new byte[8])); // truncated

        // String decoding: version >= 6 uses modified UTF-8, older uses platform bytes.
        safe(() -> new SwfDecoder(arr('A', 0xC3, 0xA9, 'E', 0xE2, 0x82, 0xAC, 0), 10).readString());
        safe(() -> new SwfDecoder(arr('H', 'i', 0), 5).readString());
        safe(() -> new SwfDecoder(arr(0xC3, 0, 0), 10).readString()); // bad 2-byte tail
        safe(() -> new SwfDecoder(arr(0xE2, 0x41, 0xAC, 0), 10).readString()); // bad 3-byte tail
        safe(() -> new SwfDecoder(arr(0xF0, 0), 10).readString()); // invalid lead byte
        safe(() -> new SwfDecoder(arr(4, 'A', 'B', 'C', 0), 10).readLengthString());
        safe(() -> new SwfDecoder(arr(4, 'A', 'B', 'C', 0), 5).readLengthString());

        // InputStream constructors (no-offset and offset variants): read/skip/mark/reset.
        byte[] stream = arr(0x10, 0x20, 0x30, 0x40, 0x50, 0x60);
        safe(() -> {
            SwfDecoder d = new SwfDecoder(new ByteArrayInputStream(stream), 10);
            d.read(); d.read(new byte[2], 0, 2); d.skip(1);
            d.mark(4); d.readUI8(); d.reset(); d.getOffset();
            d.readUI8(); d.readUI16(); d.readUI8();
        });
        safe(() -> {
            SwfDecoder d = new SwfDecoder(new ByteArrayInputStream(stream), 10, 100);
            d.getOffset(); d.readUI8(); d.getOffset();
            d.readFully(new byte[5]);
        });
        safe(() -> {
            InputStream in = new ByteArrayInputStream(arr(0x34, 0x12, 0x78, 0x56, 0x34, 0x12));
            SwfDecoder d = new SwfDecoder(in, 10);
            d.readUI16(); d.readSI32(); d.readUI32();
        });

        System.out.println("SwfDecoderProbe done");
    }
}
