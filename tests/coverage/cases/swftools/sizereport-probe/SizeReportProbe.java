import flash.swf.*;
import flash.swf.tools.SizeReport;
import flash.swf.tags.*;
import java.io.*;

/** Decode rich SWF fixtures through the size-report encoder, then drive SizeReport API. */
public class SizeReportProbe {
    public static void main(String[] args) throws Exception {
        for (String path : args) {
            try {
                FileInputStream in = new FileInputStream(path);
                TagEncoderReporter r = new TagEncoderReporter();
                new TagDecoder(in).parse(r);
                String report = r.getSizeReport();
                if (report == null || report.length() < 20) throw new IllegalStateException("short report");
                r.finish();
                r.writeTo(new ByteArrayOutputStream());
                r.writeDebugTo(new ByteArrayOutputStream());
                in.close();
            } catch (Throwable ignored) { }
        }

        // Direct SizeReport API: every entry type, with/without stringData,
        // nested entries, addSymbol, sizes, generate().
        SizeReport sr = new SizeReport();
        int[] types = { SizeReport.BINARY, SizeReport.BITMAP, SizeReport.FONT,
                        SizeReport.FRAME, SizeReport.FRAME_DATA, SizeReport.HEADER_DATA,
                        SizeReport.SCRIPT, SizeReport.SHAPE, SizeReport.SOUND,
                        SizeReport.SPRITE, SizeReport.VIDEO };
        for (int t : types) {
            sr.startEntry(t, 0, 100 + t, "start" + t);
            sr.addEntry(t, 200 + t, 32, "add" + t);
            sr.endEntry(t, 64, "end" + t);
            sr.startEntry(t, 10, 300 + t);
            sr.addEntry(t, 400 + t, 16);
            sr.endEntry(t, 80);
        }
        sr.addSymbol("symbol1", 42);
        sr.addSymbol("symbol2", 43);
        sr.setSize(2048);
        sr.setCompressedSize(1024);
        String xml = sr.generate();
        if (!xml.contains("<report>")) throw new IllegalStateException("bad report");
        System.out.println("SizeReportProbe done: " + xml.length() + " bytes, args=" + args.length);
    }
}
