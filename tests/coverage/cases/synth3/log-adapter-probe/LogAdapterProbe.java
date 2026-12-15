import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import flex2.compiler.ILocalizableMessage;
import flex2.compiler.Logger;
import flex2.compiler.mxml.MxmlLogAdapter;
import flex2.compiler.util.LineNumberMap;

/**
 * Cover MxmlLogAdapter (flex2.compiler.mxml.MxmlLogAdapter): every
 * logInfo/logDebug/logWarning/logError overload on matched-path
 * user-defined, matched-path non-user-defined and unmatched paths,
 * extras maps, renamed-variable substitution, the dedup `messages`
 * arms of the source-taking overloads, and log(ILocalizableMessage).
 * The wrapped Logger is a recording no-op proxy.
 */
public class LogAdapterProbe {
    static List<String> calls = new ArrayList<String>();
    static String msgPath;
    static int msgLine;

    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static Logger recordingLogger() {
        return (Logger) Proxy.newProxyInstance(LogAdapterProbe.class.getClassLoader(),
            new Class<?>[] { Logger.class },
            (proxy, method, margs) -> {
                calls.add(method.getName());
                Class<?> rt = method.getReturnType();
                if (rt == int.class) return 0;
                if (rt == boolean.class) return false;
                return null;
            });
    }

    static ILocalizableMessage message(String path, int line) {
        msgPath = path;
        msgLine = line;
        return (ILocalizableMessage) Proxy.newProxyInstance(
            LogAdapterProbe.class.getClassLoader(),
            new Class<?>[] { ILocalizableMessage.class },
            (proxy, method, margs) -> {
                String n = method.getName();
                if (n.equals("getPath")) return msgPath;
                if (n.equals("getLine")) return msgLine;
                if (n.equals("setPath")) { msgPath = (String) margs[0]; return null; }
                if (n.equals("setLine")) { msgLine = (Integer) margs[0]; return null; }
                if (method.getReturnType() == boolean.class) return true;
                if (method.getReturnType() == int.class) return 0;
                return null;
            });
    }

    public static void main(String[] args) {
        Logger orig = recordingLogger();

        // Main map: new name "gen.as", lines 100..104 map to old 10..14.
        LineNumberMap main = new LineNumberMap("Old.mxml", "gen.as");
        main.put(10, 100, 5);
        // Extras map: new name "extra.as", lines 50..52 map to old 3..5.
        LineNumberMap extra = new LineNumberMap("ExtraOld.mxml", "extra.as");
        extra.put(3, 50, 3);

        MxmlLogAdapter ad = new MxmlLogAdapter(orig, main);
        ad.addLineNumberMap(extra);
        ad.addLineNumberMaps(null);
        List<LineNumberMap> more = new ArrayList<LineNumberMap>();
        LineNumberMap extra2 = new LineNumberMap("SecondOld.mxml", "extra2.as");
        extra2.put(7, 70, 2);
        more.add(extra2);
        ad.addLineNumberMaps(more);

        Map<String, String> renamed = new HashMap<String, String>();
        renamed.put("_genVar1", "myVar");
        renamed.put("_genVar2", "otherVar");
        ad.setRenamedVariableMap(renamed);

        String[] paths = { "gen.as", "extra.as", "extra2.as", "unmatched.as" };
        // (path, line) pairs: user-defined for matched maps, else not.
        int[][] lines = { { 101, 999 }, { 51, 999 }, { 71, 999 }, { 101, 999 } };
        for (int p = 0; p < paths.length; p++) {
            final String path = paths[p];
            for (int li = 0; li < lines[p].length; li++) {
                final int line = lines[p][li];
                t(() -> ad.logInfo(path, "info"));
                t(() -> ad.logDebug(path, "debug"));
                t(() -> ad.logWarning(path, "warn"));
                t(() -> ad.logWarning(path, "warn", 42));
                t(() -> ad.logError(path, "err"));
                t(() -> ad.logError(path, "err", 43));
                t(() -> ad.logInfo(path, line, "info"));
                t(() -> ad.logDebug(path, line, "debug"));
                t(() -> ad.logWarning(path, line, "warn"));
                t(() -> ad.logWarning(path, line, "warn", 44));
                t(() -> ad.logError(path, line, "err"));
                t(() -> ad.logError(path, line, "err", 45));
                t(() -> ad.logInfo(path, line, 7, "info"));
                t(() -> ad.logDebug(path, line, 7, "debug"));
                t(() -> ad.logWarning(path, line, 7, "warn"));
                t(() -> ad.logWarning(path, line, 7, "warn", "src"));
                t(() -> ad.logError(path, line, 7, "err"));
                t(() -> ad.logError(path, line, 7, "err", "src"));
                // source-taking overloads (dedup arm fires on repeat calls)
                t(() -> ad.logWarning(path, line, 7, "warn about '_genVar1'", "src"));
                t(() -> ad.logWarning(path, line, 7, "warn about '_genVar1'", "src"));
                t(() -> ad.logWarning(path, line, 7, "other warn", "src", 48));
                t(() -> ad.logWarning(path, line, 7, "other warn", "src", 48));
                t(() -> ad.logError(path, line, 7, "err about '_genVar2'", "src"));
                t(() -> ad.logError(path, line, 7, "err about '_genVar2'", "src"));
                t(() -> ad.logError(path, line, 7, "other err", "src", 49));
                t(() -> ad.logError(path, line, 7, "other err", "src", 49));
                // ILocalizableMessage arms
                t(() -> ad.log(message(path, line)));
                t(() -> ad.log(message(path, line), "src"));
                t(() -> ad.log(message(path, line), null));
            }
        }
        t(() -> ad.needsCompilation("gen.as", "changed"));
        t(() -> ad.includedFileUpdated("gen.as"));
        t(() -> ad.includedFileAffected("gen.as"));
        t(() -> ad.setLocalizationManager(null));

        // Adapter with no main map entries matching and renamed map null:
        // exercises mapRenamedVariables null arm via the source overloads.
        MxmlLogAdapter bare = new MxmlLogAdapter(orig, new LineNumberMap("O.mxml", "bare.as"));
        t(() -> bare.logWarning("bare.as", 5, 1, "w", "s"));
        t(() -> bare.logError("bare.as", 5, 1, "e", "s"));
        t(() -> bare.logWarning("nope.as", 5, 1, "w", "s", 1));
        t(() -> bare.logError("nope.as", 5, 1, "e", "s", 1));
        bare.addLineNumberMaps(more);

        System.out.println("LogAdapterProbe calls=" + calls.size());
    }
}
