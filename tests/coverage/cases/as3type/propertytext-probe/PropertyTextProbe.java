import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.SymbolTable;
import flex2.compiler.Source;
import flex2.compiler.io.LocalFile;
import flex2.compiler.i18n.PropertyText;
import flex2.compiler.mxml.lang.StandardDefs;
import java.io.*;

public class PropertyTextProbe {
    static class LegacyConfig extends CompilerConfiguration {
        public LegacyConfig() { super(new Configuration()); }
        public int getCompatibilityVersion() { return 0x02000001; }
    }
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        final SymbolTable st = new SymbolTable(new Configuration());
        final Source src = new Source(new LocalFile(new File("probe.properties")), "", "probeBundle", null, false, true);
        final StandardDefs defs = StandardDefs.getStandardDefs("4.0");
        final PropertyText pt = new PropertyText(new LegacyConfig(), st, src, "en_US", defs);
        call("load-legacy", () -> pt.load(new StringReader(
            "greeting=a\"b\"c\n"
            + "escaped=one\\ntwo\n"
            + "raw=line1\\rline2\n"
            + "clazz=ClassReference(\"mx.resources.ResourceManager\")\n"
            + "embedded=Embed(source=\"dot.png\", mimeType=\"image/png\")\n"
        )));
        call("getTerminators", () -> {
            java.lang.reflect.Method m = PropertyText.class.getDeclaredMethod("getTerminators");
            m.setAccessible(true);
            System.out.println("term=" + m.invoke(pt));
        });
    }
}
