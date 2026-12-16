import flex2.compiler.SymbolTable;
import flex2.compiler.common.Configuration;
import flex2.compiler.util.QName;
import java.lang.reflect.*;

public class SymbolTableProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static void reflect(Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = SymbolTable.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        m.invoke(target, args);
    }
    public static void main(String[] args) {
        final SymbolTable st = new SymbolTable(new Configuration());
        call("adjustProgress", () -> { st.adjustProgress(); st.adjustProgress(); });
        call("getStyles", () -> System.out.println("styles=" + st.getStyles()));
        call("registerQName", () -> st.registerQName(new QName("foo"), null));
        call("registerMultiName", () -> reflect(st, "registerMultiName",
                new Class<?>[]{flex2.compiler.util.MultiName.class, QName.class},
                new flex2.compiler.util.MultiName(new String[]{"foo"}, ""), new QName("foo")));
        call("registerResourceBundleName", () -> reflect(st, "registerResourceBundleName",
                new Class<?>[]{String.class, QName[].class}, "bundle", new QName[]{new QName("foo")}));
    }
}
