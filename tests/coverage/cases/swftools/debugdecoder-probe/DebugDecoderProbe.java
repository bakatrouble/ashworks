import flash.swf.*;
import flash.swf.debug.*;
import flash.swf.types.FlashUUID;
import java.io.*;
import java.util.*;

/** Decode a crafted SWD stream through DebugDecoder's full tag/handler surface. */
public class DebugDecoderProbe {
    static class Handler implements DebugHandler {
        public void header(int v) {}
        public void uuid(FlashUUID id) {}
        public void module(DebugModule dm) {}
        public void offset(int offset, LineRecord lr) {}
        public void registers(int offset, RegisterRecord r) {}
        public void breakpoint(int offset) {}
        public void error(String message) {}
    }
    private static void i32(ByteArrayOutputStream o, int v) {
        o.write(v & 0xff); o.write((v >> 8) & 0xff);
        o.write((v >> 16) & 0xff); o.write((v >> 24) & 0xff);
    }
    private static void str(ByteArrayOutputStream o, String s) throws IOException {
        o.write(s.getBytes("UTF-8")); o.write(0);
    }
    public static byte[] swdBytes() throws IOException { return swd(); }
    private static byte[] swd() throws IOException {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write('F'); o.write('W'); o.write('D'); o.write(6);
        // module 7 (name with colon + abs path -> adjustModuleName branches)
        i32(o, DebugDecoder.kDebugScript); i32(o, 7); i32(o, 0);
        str(o, "C:\\dev\\Probe.as"); str(o, "text of module");
        // module 7 again with a different name -> duplicate-ID error/purge path
        i32(o, DebugDecoder.kDebugScript); i32(o, 7); i32(o, 1);
        str(o, "<inline>"); str(o, "other text");
        // offsets before and after the module, including a dangling record
        i32(o, DebugDecoder.kDebugOffset); i32(o, 7); i32(o, 12); i32(o, 100);
        i32(o, DebugDecoder.kDebugOffset); i32(o, 99); i32(o, 20); i32(o, 200);
        // breakpoint, uuid, registers
        i32(o, DebugDecoder.kDebugBreakpoint); i32(o, 300);
        i32(o, DebugDecoder.kDebugID);
        for (int k = 0; k < 16; k++) o.write(k);
        i32(o, DebugDecoder.kDebugRegisters); i32(o, 400); o.write(2);
        o.write(1); str(o, "reg1"); o.write(2); str(o, "reg2");
        // second module to resolve the dangling records at the end
        i32(o, DebugDecoder.kDebugScript); i32(o, 99); i32(o, 0);
        str(o, "Probe:file:///dev/Probe.as"); str(o, "");
        i32(o, -1);
        return o.toByteArray();
    }
    public static void main(String[] args) throws Exception {
        byte[] data = swd();
        Handler h = new Handler();
        new DebugDecoder(data).readSwd(h);
        DebugDecoder d2 = new DebugDecoder(new ByteArrayInputStream(data));
        d2.readSwd(h);
        DebugDecoder d3 = new DebugDecoder(new byte[4]);
        d3.setTagData(java.util.Arrays.copyOfRange(data, 4, data.length));
        d3.readTags(h);

        for (String n : new String[]{"<inline>", "http://example.com/a.as",
                "C:\\dev\\A.as", "relative.as", "Class:file:///dev/A.as",
                "/abs/path/A.as", "no:colon:twice", ""}) {
            try { DebugDecoder.adjustModuleName(n); } catch (Throwable ignored) { }
        }
        System.out.println("DebugDecoderProbe done: swd=" + data.length);
    }
}
