import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;

import flash.swf.DebugDecoder;
import flash.swf.DebugHandler;
import flash.swf.TagDecoder;
import flash.swf.TagHandler;
import flash.swf.debug.DebugModule;
import flash.swf.debug.DebugTable;
import flash.swf.debug.LineRecord;
import flash.swf.debug.RegisterRecord;
import flash.swf.tags.DebugID;
import flash.swf.types.FlashUUID;
import flash.swf.Header;

/**
 * TagDecoder.decodeDebugID SWD branches (TagDecoder.java:518-597) via the
 * two-stream and URL constructors - unreachable from stock mxmlc/compc
 * (single-stream ctor only, TagDecoder.java:79-95) - plus DebugDecoder
 * SWD parsing (DebugDecoder.java:75-259: script/offset-before-module/
 * duplicate-module purge, breakpoint, registers, error arms),
 * adjustModuleName and DebugDecoder.main's handler.
 * SWF/SWD inputs are tiny synthetic byte streams built here.
 */
public class DebugIdProbe {
    static final byte[] UUID_A = new byte[16];
    static final byte[] UUID_B = new byte[16];
    static {
        for (int i = 0; i < 16; i++) {
            UUID_A[i] = (byte) (i + 1);
            UUID_B[i] = (byte) (i + 101);
        }
    }

    interface R { void run() throws Throwable; }
    static void t(R r) { try { r.run(); } catch (Throwable ignored) { } }

    static void ui16(ByteArrayOutputStream b, int v) {
        b.write(v & 0xFF); b.write((v >> 8) & 0xFF);
    }
    static void ui32(ByteArrayOutputStream b, int v) {
        b.write(v & 0xFF); b.write((v >> 8) & 0xFF);
        b.write((v >> 16) & 0xFF); b.write((v >> 24) & 0xFF);
    }
    static void str(ByteArrayOutputStream b, String s) {
        for (int i = 0; i < s.length(); i++) b.write((byte) s.charAt(i));
        b.write(0);
    }

    /** Minimal FWS v9 SWF: RECT(nbits=1,zero), 24fps, 1 frame, DebugID tag, ShowFrame, End. */
    static byte[] swf(byte[] uuid) {
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        body.write(0x08); body.write(0x00); // RECT: nbits=1, 4 zero coords, pad
        ui16(body, 0x0018);
        ui16(body, 1);
        // DebugID tag 63, length 16
        ui16(body, (63 << 6) | 16);
        body.write(uuid, 0, uuid.length);
        ui16(body, 1 << 6); // ShowFrame
        ui16(body, 0);      // End
        byte[] b = body.toByteArray();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write('F'); out.write('W'); out.write('S'); out.write(9);
        ui32(out, b.length + 8);
        out.write(b, 0, b.length);
        return out.toByteArray();
    }

    static void swdScript(ByteArrayOutputStream b, int id, int bitmap, String name, String text) {
        ui32(b, 0); ui32(b, id); ui32(b, bitmap); str(b, name); str(b, text);
    }
    static void swdOffset(ByteArrayOutputStream b, int id, int line, int off) {
        ui32(b, 1); ui32(b, id); ui32(b, line); ui32(b, off);
    }
    static void swdUuid(ByteArrayOutputStream b, byte[] uuid) {
        ui32(b, 3); b.write(uuid, 0, uuid.length);
    }
    static byte[] swd(int version, ByteArrayOutputStream tags) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write('F'); out.write('W'); out.write('D'); out.write(version);
        byte[] t = tags.toByteArray();
        out.write(t, 0, t.length);
        ui32(out, -1);
        return out.toByteArray();
    }

    static byte[] matchingSwd(byte[] uuid, int version) {
        ByteArrayOutputStream tags = new ByteArrayOutputStream();
        swdUuid(tags, uuid);
        return swd(version, tags);
    }

    static class RecordingHandler extends TagHandler {
        List<String> errors = new ArrayList<String>();
        DebugID seen;
        @Override public void error(String s) { errors.add(s); }
        @Override public void debugID(DebugID tag) { seen = tag; }
        @Override public void header(Header h) { }
    }

    static void parseTwoStream(byte[] swfBytes, byte[] swdBytes) {
        t(() -> new TagDecoder(new ByteArrayInputStream(swfBytes),
                new ByteArrayInputStream(swdBytes))
            .parse(new RecordingHandler()));
    }
    static void parseUrl(URL url, byte[] swfBytes) {
        t(() -> new TagDecoder(new ByteArrayInputStream(swfBytes), url)
            .parse(new RecordingHandler()));
    }

    static void writeFile(String name, byte[] bytes) {
        t(() -> {
            FileOutputStream fos = new FileOutputStream(name);
            fos.write(bytes);
            fos.close();
        });
    }

    static class Rec implements DebugHandler {
        List<String> errors = new ArrayList<String>();
        public void header(int v) { }
        public void uuid(FlashUUID id) { }
        public void module(DebugModule dm) { }
        public void offset(int o, LineRecord lr) { }
        public void breakpoint(int o) { }
        public void registers(int o, RegisterRecord r) { }
        public void error(String m) { errors.add(m); }
    }

    public static void main(String[] args) {
        byte[] swfA = swf(UUID_A);

        // --- TagDecoder(InputStream, InputStream): match / uuid / version arms ---
        parseTwoStream(swfA, matchingSwd(UUID_A, 9));   // match -> this.swd set
        parseTwoStream(swfA, matchingSwd(UUID_B, 9));   // uuid mismatch -> handler.error
        parseTwoStream(swfA, matchingSwd(UUID_A, 8));   // version mismatch -> handler.error
        parseTwoStream(swfA, new byte[] { 'X', 'X', 'X', 'X', 9 }); // bad SWD header throws

        // --- TagDecoder(InputStream, URL): sibling .swd lookup arms ---
        writeFile("matrix.swd", matchingSwd(UUID_A, 9));
        writeFile("matrix2.swd", matchingSwd(UUID_B, 9));
        writeFile("matrix3.swd", matchingSwd(UUID_A, 7));
        t(() -> parseUrl(new File("matrix.swf").toURI().toURL(), swfA));      // .swf -> .swd match
        t(() -> parseUrl(new File("matrix2.swf").toURI().toURL(), swfA));     // uuid mismatch (URL arm)
        t(() -> parseUrl(new File("matrix3.swf").toURI().toURL(), swfA));     // version mismatch (URL arm)
        t(() -> parseUrl(new File("matrix").toURI().toURL(), swfA));          // no .swf suffix -> +.swd (missing)
        t(() -> parseUrl(new URL(new File("matrix.swf").toURI().toURL() + "?q=1"), swfA)); // query arm
        t(() -> parseUrl(new File("ghost.swf").toURI().toURL(), swfA));       // SWD not found catch

        // --- DebugDecoder.readSwd synthetic documents ---
        // Full doc: script, ok offset, out-of-range offset, breakpoint, registers, uuid.
        ByteArrayOutputStream tags = new ByteArrayOutputStream();
        swdScript(tags, 1, 7, "<anon>", "line0\nline1\nline2\n");
        swdOffset(tags, 1, 1, 100);
        swdOffset(tags, 1, 99, 200);
        ui32(tags, 2); ui32(tags, 42);                    // breakpoint
        ui32(tags, 5); ui32(tags, 55); tags.write(1);     // registers: count 1
        tags.write(3); str(tags, "r3");
        swdUuid(tags, UUID_A);
        byte[] full = swd(9, tags);
        t(() -> new DebugDecoder(full).readSwd(new Rec()));
        t(() -> new DebugDecoder(full).readSwd(new DebugTable()));
        writeFile("full.swd", full);
        t(() -> DebugDecoder.main(new String[] { "full.swd" }));

        // Dangling offsets resolved at end / missing module error at end.
        tags = new ByteArrayOutputStream();
        swdOffset(tags, 7, 1, 10);
        swdScript(tags, 7, 0, "http://example.com/seven.as", "a\nb\n");
        swdOffset(tags, 9, 1, 20);
        final byte[] dangling = swd(9, tags);
        t(() -> new DebugDecoder(dangling).readSwd(new Rec()));

        // Duplicate module id: differing module purges dangling records;
        // identical redefinition does not.
        tags = new ByteArrayOutputStream();
        swdOffset(tags, 5, 1, 10);
        swdOffset(tags, 6, 1, 30);
        swdScript(tags, 5, 0, "first.as", "a\nb\n");
        swdScript(tags, 5, 0, "second.as", "c\nd\n");
        swdScript(tags, 5, 0, "second.as", "c\nd\n");
        final byte[] dup = swd(9, tags);
        t(() -> new DebugDecoder(dup).readSwd(new Rec()));
        t(() -> new DebugDecoder(dup).readSwd(new DebugTable()));

        // Unknown tag + bad header throw arms.
        tags = new ByteArrayOutputStream();
        ui32(tags, 99);
        byte[] badTag = swd(9, tags);
        t(() -> new DebugDecoder(badTag).readSwd(new Rec()));
        t(() -> new DebugDecoder(new byte[] { 'X', 'X', 'X', 'X' }).readSwd(new Rec()));
        t(() -> new DebugDecoder(new byte[] { 'F', 'W', 'D', 5 }).readSwd(new Rec()));

        // --- adjustModuleName arms ---
        writeFile("Real.as", "class Real {}\n".getBytes());
        String[] names = {
            "<anonymous>",                       // angle-bracket arm
            "http://example.com/a.as",           // valid URL arm
            "./Real.as",                         // existing file, '.' -> canonical arm
            "Real.as",                           // existing file, no dot in token2
            "MyClass: missing/Rel.as",           // colon arm, token2 not a file
            "plain.as",                          // no colon, not a file
            "C:\\src\\Win.as",                   // colon arm (drive-letter shape)
        };
        for (String n : names) t(() -> DebugDecoder.adjustModuleName(n));
        t(() -> DebugDecoder.adjustModuleName(new File("Real.as").getAbsolutePath()));

        System.out.println("DebugIdProbe done");
    }
}
