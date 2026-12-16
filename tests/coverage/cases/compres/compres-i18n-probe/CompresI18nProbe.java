import flex2.compiler.Source;
import flex2.compiler.SymbolTable;
import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.i18n.I18nUtils;
import flex2.compiler.i18n.PropertyTranslationFormat;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.ResourceFile;
import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.tools.oem.internal.ApplicationCompilerConfiguration;
import java.io.File;
import java.io.FileWriter;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.SortedSet;
import java.util.TreeSet;

public class CompresI18nProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static Object invoke(Object target, Class<?> cls, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = cls.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }
    public static void main(String[] args) {
        ThreadLocalToolkit.setLogger(new ConsoleLogger());
        call("i18n-ctor", () -> System.out.println("u=" + new I18nUtils()));
        call("translation-format-missing", () -> {
            CompilerConfiguration cfg = new CompilerConfiguration(new Configuration());
            cfg.cfgTranslationFormat(null, "no.such.CompresFormat");
            System.out.println("fmt=" + I18nUtils.getTranslationFormat(cfg));
        });
        call("bundle-names-null", () -> System.out.println("names="
            + invoke(null, I18nUtils.class, "codegenCompiledResourceBundleNames",
                     new Class<?>[]{SortedSet.class}, (Object) null)));
        call("bundle-names", () -> {
            SortedSet<String> names = new TreeSet<>(Arrays.asList("core", "MyBundle"));
            System.out.println("names=" + invoke(null, I18nUtils.class,
                "codegenCompiledResourceBundleNames", new Class<?>[]{SortedSet.class}, names));
        });
        call("resource-module", () -> {
            File f = I18nUtils.getGeneratedResourceModule(new String[]{"en_US", "ja_JP"},
                Arrays.asList("core", "MyBundle"));
            System.out.println("module=" + (f == null ? "null" : f.getName()));
        });
        call("resource-module-oem", () -> {
            ApplicationCompilerConfiguration cfg = new ApplicationCompilerConfiguration();
            cfg.cfgIncludeResourceBundles(null, Arrays.asList("core"));
            System.out.println("module=" + I18nUtils.getGeneratedResourceModule(cfg));
        });
        call("resource-module-badtmp", () -> {
            String old = System.getProperty("java.io.tmpdir");
            try {
                File blocked = new File("blocked-tmpdir");
                if (!blocked.exists()) { blocked.createNewFile(); }
                System.setProperty("java.io.tmpdir", blocked.getAbsolutePath());
                System.out.println("module="
                    + I18nUtils.getGeneratedResourceModule(new String[]{"en_US"}, Arrays.asList("core")));
            } finally { System.setProperty("java.io.tmpdir", old); }
        });
        call("codegen-write-fail", () -> {
            File dir = new File(".");
            System.out.println("module=" + invoke(null, I18nUtils.class, "codegenResourceModule",
                new Class<?>[]{File.class, String[].class, java.util.List.class},
                dir, new String[]{"en_US"}, Arrays.asList("core")));
        });
        call("property-translation", () -> {
            File prop = new File("bundle.properties");
            try (FileWriter w = new FileWriter(prop)) { w.write("hello=Hi\nkey=Value\n"); }
            CompilerConfiguration cfg = new CompilerConfiguration(new Configuration());
            cfg.cfgLocale(null, new String[]{"en_US"});
            ResourceFile rf = new ResourceFile("bundle", new String[]{"en_US"},
                new flex2.compiler.io.VirtualFile[]{new LocalFile(prop)},
                new flex2.compiler.io.VirtualFile[]{new LocalFile(prop)});
            Source src = new Source(rf, "", "bundle", null, false, true);
            PropertyTranslationFormat format = new PropertyTranslationFormat();
            System.out.println("supported=" + format.isSupported("text/properties")
                + " info=" + format.getTranslationSet(cfg,
                    new SymbolTable(new Configuration()), src, "en_US",
                    StandardDefs.getStandardDefs("4.0")));
        });
        call("property-translation-ioerror", () -> {
            LocalFile missing = new LocalFile(new File("no-such-bundle-file.properties"));
            ResourceFile rf = new ResourceFile("bundle", new String[]{"en_US"},
                new flex2.compiler.io.VirtualFile[]{missing},
                new flex2.compiler.io.VirtualFile[]{missing});
            Source src = new Source(rf, "", "bundle", null, false, true);
            System.out.println("info=" + new PropertyTranslationFormat().getTranslationSet(
                new CompilerConfiguration(new Configuration()), new SymbolTable(new Configuration()), src, "en_US",
                StandardDefs.getStandardDefs("4.0")));
        });
    }
}
