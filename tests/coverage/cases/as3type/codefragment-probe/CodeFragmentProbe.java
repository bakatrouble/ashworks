import flex2.compiler.as3.CodeFragmentLogAdapter;
import flex2.compiler.util.LocalLogger;

public class CodeFragmentProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        final LocalLogger base = new LocalLogger((flex2.compiler.Logger) null);
        final CodeFragmentLogAdapter l = new CodeFragmentLogAdapter(base, 10);
        call("info3", () -> l.logInfo("info", 1, "msg"));
        call("debug3", () -> l.logDebug("debug", 1, "msg"));
        call("warn3", () -> l.logWarning("warn", 1, "msg"));
        call("warn4i", () -> l.logWarning("warn", 1, "msg", 2));
        call("error3", () -> l.logError("error", 1, "msg"));
        call("error4i", () -> l.logError("error", 1, "msg", 2));
        call("info4", () -> l.logInfo("info", 1, 2, "msg"));
        call("debug4", () -> l.logDebug("debug", 1, 2, "msg"));
        call("warn4", () -> l.logWarning("warn", 1, 2, "msg"));
        call("error4", () -> l.logError("error", 1, 2, "msg"));
        call("warn5", () -> l.logWarning("warn", 1, 2, "path", "msg"));
        call("warn6", () -> l.logWarning("warn", 1, 2, "path", "msg", 3));
        call("error5", () -> l.logError("error", 1, 2, "path", "msg"));
        call("error6", () -> l.logError("error", 1, 2, "path", "msg", 3));
        call("log1", () -> l.log((flex2.compiler.ILocalizableMessage) null));
        call("log2", () -> l.log((flex2.compiler.ILocalizableMessage) null, "detail"));
    }
}
