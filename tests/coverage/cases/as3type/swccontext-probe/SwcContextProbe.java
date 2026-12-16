import flex2.compiler.CompilerSwcContext;
import flex2.compiler.util.QName;
import java.lang.reflect.*;

public class SwcContextProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static Object invoke(Object t, String n, Class<?>[] ty, Object... a) throws Exception {
        Method m = CompilerSwcContext.class.getDeclaredMethod(n, ty); m.setAccessible(true); return m.invoke(t, a);
    }
    public static void main(String[] args) {
        final CompilerSwcContext ctx = new CompilerSwcContext();
        call("checksum", () -> System.out.println("checksum=" + ctx.checksum()));
        call("getSwc", () -> ctx.getSwc("missing.swc"));
        call("getChecksum", () -> ctx.getChecksum(new QName("foo")));
        call("getDefinitionIterator", () -> ctx.getDefinitionIterator());
        call("getIncludeFiles", () -> ctx.getIncludeFiles());
        call("getResourceIncludes", () -> ctx.getResourceIncludes());
        call("getSource", () -> ctx.getSource("pkg", "name"));
        call("getResourceBundle", () -> ctx.getResourceBundle(new String[]{"en_US"}, "bundle", "pkg"));
        call("cachedSources", () -> invoke(ctx, "cachedSources", new Class<?>[0]));
        call("getCachedScript", () -> invoke(ctx, "getCachedScript", new Class<?>[]{QName.class}, new QName("foo")));
    }
}
