import java.lang.reflect.*;
import flex2.compiler.Logger;
import flex2.compiler.util.LocalLogger;

/** Direct probe: LocalLogger records warnings through every logWarning
 * overload combination, then displayWarnings replays them into a printing
 * Logger proxy (all path/line/col/source/errorCode combinations). */
public class LoggerProbe
{
    public static void main(String[] args)
    {
        Logger proxy = (Logger) Proxy.newProxyInstance(
                LoggerProbe.class.getClassLoader(), new Class<?>[] {Logger.class},
                (p, method, a) -> {
                    if (method.getReturnType() == int.class) return 0;
                    System.out.println("LOG " + method.getName() + " " + java.util.Arrays.toString(a));
                    return null;
                });
        LocalLogger local = new LocalLogger(proxy);
        // disconnect(): original=null, so the path-carrying logWarning overloads
        // record only (no Source/checkPath needed); displayWarnings below replays
        // the recorded warnings into the proxy logger directly.
        local.disconnect();
        local.logWarning("plain warning");
        local.logWarning("path1", "path warning");
        local.logWarning("path2", "path warning with code", 42);
        local.logWarning("path3", 7, "line warning");
        local.logWarning("path4", 8, "line warning with code", 43);
        local.logWarning("path5", 9, 11, "linecol warning");
        local.logWarning("path6", 10, 12, "linecol warning with source", "the source text");
        local.logWarning("path7", 13, 14, "linecol warning with source and code", "src7", 44);

        local.displayWarnings(proxy);
        System.out.println("warnings=" + local.getWarnings().size());
    }
}
