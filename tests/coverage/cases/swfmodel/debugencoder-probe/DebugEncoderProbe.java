import flash.swf.DebugEncoder;
import flash.swf.debug.DebugModule;
import flash.swf.debug.LineRecord;
import flash.swf.debug.RegisterRecord;
import flash.swf.types.FlashUUID;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Method;

/** Exercise DebugEncoder's SWD assembly, name/bitmap classification and inner sorts. */
public class DebugEncoderProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    static DebugModule module(String name, String text, boolean corrupt) {
        DebugModule m = new DebugModule();
        m.id = 1;
        m.name = name;
        m.text = text;
        m.corrupt = corrupt;
        m.offsets = new int[8];
        m.index = new int[8];
        return m;
    }

    public static void main(String[] args) {
        DebugEncoder enc = new DebugEncoder();
        enc.header(10);
        enc.uuid(new FlashUUID());
        enc.adjust = 4;
        enc.setMainDebugScript("Main.mxml");
        enc.error("msg");

        DebugModule main = module("Main.mxml", "line1\nline2\n", false);
        DebugModule framework = module("mx.core.UIComponent: C:/sdk/mx/core/UIComponent.as",
                                       "a\n", false);
        DebugModule synth1 = module("synthetic: Baz", "b\n", false);
        DebugModule synth2 = module("synthetic: Object.registerClass() for Bar", "c\n", false);
        DebugModule actions = module("Actions for Main", "d\n", false);
        DebugModule authored = module("Sub.mxml", "e\n", false);
        DebugModule noext = module("plainName", "f\n", false);
        DebugModule corrupt = module("Corrupt.as", "g\n", true);

        enc.module(main);
        enc.module(framework);
        enc.module(synth1);
        enc.module(synth2);
        enc.module(actions);
        enc.module(authored);
        enc.module(noext);
        enc.module(corrupt); // guarded

        // offset() creates a script on first sight, reuses it afterwards.
        enc.offset(10, new LineRecord(1, main));
        enc.offset(20, new LineRecord(2, main));
        enc.offset(30, new LineRecord(1, authored));
        enc.offset(40, new LineRecord(1, noext));
        enc.offset(50, new LineRecord(0, corrupt)); // guarded
        // offset() must create the script itself when it has not been registered.
        enc.offset(60, new LineRecord(1, module("fresh.as", "z\n", false)));

        // Package-private updateUUID via reflection.
        safe(() -> {
            Method update = DebugEncoder.class.getDeclaredMethod("updateUUID", byte[].class);
            update.setAccessible(true);
            update.invoke(enc, (Object) new byte[]{1, 2, 3, 4});
        });

        enc.breakpoint(12);
        enc.breakpoint(8);
        RegisterRecord rr = new RegisterRecord(0, 2);
        rr.addRegister(1, "a"); rr.addRegister(2, "b");
        enc.registers(6, rr);
        RegisterRecord rr2 = new RegisterRecord(0, 1);
        rr2.addRegister(3, "c");
        enc.registers(2, rr2);

        ByteArrayOutputStream out = new ByteArrayOutputStream();
        safe(() -> enc.writeTo(out));
        enc.getBytesWritten();

        System.out.println("DebugEncoderProbe done: bytes=" + enc.getBytesWritten());
    }
}
