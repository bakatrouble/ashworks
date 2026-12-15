import flash.swf.builder.types.ZoneRecordBuilder;
import flash.swf.debug.DebugModule;
import flash.swf.debug.DebugTable;
import flash.swf.debug.LineRecord;
import flash.swf.debug.RegisterRecord;
import flash.swf.types.FlashUUID;

/** Cover DebugTable callback surface and ZoneRecordBuilder setters/build. */
public class SwfDebugBuilderProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }
    static class ProbeZone extends ZoneRecordBuilder { }

    public static void main(String[] args) {
        DebugTable dt = new DebugTable();
        DebugModule dm = new DebugModule();
        LineRecord lr = new LineRecord(42, dm);
        RegisterRecord rr = new RegisterRecord(0, 3);
        FlashUUID uuid = new FlashUUID();
        t(() -> dt.header(6));
        t(() -> dt.header(7));
        t(() -> dt.module(dm));
        t(() -> dt.offset(10, lr));
        t(() -> dt.offset(20, null));
        t(() -> dt.registers(10, rr));
        t(() -> dt.registers(20, null));
        t(() -> dt.uuid(uuid));
        t(() -> dt.breakpoint(10));
        t(() -> dt.breakpoint(11));
        t(() -> dt.error("oops"));
        t(() -> dt.getLine(10));
        t(() -> dt.getRegisters(10));

        t(() -> ZoneRecordBuilder.createInstance());
        ZoneRecordBuilder zrb = new ProbeZone();
        t(() -> zrb.setFontAlias("Arial"));
        t(() -> zrb.setFontBuilder(null));
        t(() -> zrb.setFontFace(null));
        t(() -> zrb.build(1));
        t(() -> zrb.build(0));

        System.out.println("SwfDebugBuilderProbe done");
    }
}
