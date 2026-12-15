import flex2.compiler.CompilationUnit;
import flex2.compiler.CompilerBenchmarkHelper;
import flex2.compiler.FileSpec;
import flex2.compiler.ResourceBundlePath;
import flex2.compiler.ResourceContainer;
import flex2.compiler.Source;
import flex2.compiler.SourceList;
import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.util.MimeMappings;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.tools.oem.ApplicationCache;
import flash.localization.LocalizationManager;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Residual compiler source-list / resource / benchmark helper paths. */
public class CompilerPathProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static Object invoke(Class<?> cls, String name, Class<?>[] types, Object target, Object... args) throws Exception {
        Method m = cls.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static void setField(Object target, Class<?> cls, String name, Object value) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("trace.phase", "true");
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());

        File root = new File("cp-src").getAbsoluteFile();
        File pkg = new File(root, "p/q");
        pkg.mkdirs();
        File asFile = new File(pkg, "Foo.as");
        Files.write(asFile.toPath(), "package p.q; public class Foo {}".getBytes("UTF-8"));
        File txtFile = new File(root, "notes.txt");
        Files.write(txtFile.toPath(), "notes".getBytes("UTF-8"));
        File outside = new File("outside.as");
        Files.write(outside.toPath(), "public class Outside {}".getBytes("UTF-8"));

        call("filespec", () -> {
            FileSpec fs = new FileSpec(Arrays.asList(new VirtualFile[] { new LocalFile(asFile) }),
                                       new String[] { MimeMappings.AS });
            fs.retrieveSources();
            invoke(FileSpec.class, "getMimeTypes", new Class<?>[0], fs);
            invoke(FileSpec.class, "sources", new Class<?>[0], fs);
            new FileSpec.UnsupportedFileType("notes.txt").getMessage();
        });

        call("filespec-unsupported", () -> {
            new FileSpec(Arrays.asList(new VirtualFile[] { new LocalFile(txtFile) }),
                         new String[] { MimeMappings.AS });
        });

        call("sourcelist", () -> {
            SourceList sl = new SourceList(Arrays.asList(new VirtualFile[] { new LocalFile(asFile) }),
                    new VirtualFile[] { new LocalFile(root) }, null, new String[] { MimeMappings.AS });
            sl.retrieveSources();
            sl.findSource("p.q", "Foo");
            sl.findSource("x.y", "Missing");
            sl.getPaths(); sl.sources();
            sl.applyApplicationCache(new ApplicationCache());
            invoke(SourceList.class, "getMimeTypes", new Class<?>[0], sl);
            new SourceList.FileNotInSourcePath("outside.as").getMessage();
            new SourceList.UnsupportedFileType("notes.txt").getMessage();
        });

        call("sourcelist-errors", () -> {
            new SourceList(Arrays.asList(new VirtualFile[] { new LocalFile(txtFile) }),
                    new VirtualFile[] { new LocalFile(root) }, null, new String[] { MimeMappings.AS });
        });
        call("sourcelist-no-root", () -> {
            new SourceList(Arrays.asList(new VirtualFile[] { new LocalFile(outside) }),
                    new VirtualFile[] { new LocalFile(root) }, null, new String[] { MimeMappings.AS });
        });

        call("resourcecontainer", () -> {
            ResourceContainer rc = new ResourceContainer();
            Source s = new Source(new LocalFile(asFile), new LocalFile(root), "p/q", "Foo", rc, false, true);
            rc.addResource(s);
            rc.findSource(asFile.getAbsolutePath());
            invoke(ResourceContainer.class, "findSource", new Class<?>[] { String.class, String.class },
                   rc, "p.q", "Foo");
            rc.sources().size();
            rc.refresh();
            rc.setApplicationCache(new ApplicationCache());
            rc.findSource("missing");
            rc.addResource(s);
        });

        call("resourcebundlepath", () -> {
            CompilerConfiguration config = new CompilerConfiguration(new Configuration());
            setField(config, CompilerConfiguration.class, "translationFormat",
                     "flex2.compiler.i18n.PropertyTranslationFormat");
            setField(config, CompilerConfiguration.class, "locales", new String[] { "en_US" });
            File rbDir = new File("cp-rb/en_US").getAbsoluteFile();
            rbDir.mkdirs();
            Files.write(new File(rbDir, "messages.properties").toPath(), "a=b".getBytes("UTF-8"));
            Map<String, VirtualFile[]> paths = new HashMap<String, VirtualFile[]>();
            paths.put("en_US", new VirtualFile[] { new LocalFile(rbDir) });
            setField(config, CompilerConfiguration.class, "resourceBundlePaths", paths);

            ResourceBundlePath rbp = new ResourceBundlePath(config, new LocalFile(root));
            invoke(ResourceBundlePath.class, "getLocales", new Class<?>[0], rbp);
            invoke(ResourceBundlePath.class, "getResourceBundlePaths", new Class<?>[0], rbp);
            rbp.findVirtualFiles("messages");
            rbp.findVirtualFiles("absent");
            Object prefSource = invoke(ResourceBundlePath.class, "newSource",
                new Class<?>[] { String.class, VirtualFile[].class, VirtualFile[].class,
                                 File.class, String.class, String.class },
                rbp, "messages", new VirtualFile[] { new LocalFile(new File(rbDir, "messages.properties")) },
                new VirtualFile[] { new LocalFile(rbDir) }, rbDir, "p.q", "messages");
            invoke(ResourceBundlePath.class, "checkPreference",
                   new Class<?>[] { Source.class }, rbp, (Source) prefSource);
            invoke(ResourceBundlePath.class, "checkPreference",
                   new Class<?>[] { Source.class }, rbp,
                   new Source(new LocalFile(asFile), new LocalFile(root), "p/q", "Foo", rbp, false, true));
            invoke(ResourceBundlePath.class, "findFile",
                   new Class<?>[] { String.class, String.class, String.class },
                   rbp, "messages", "p.q", "messages");
            invoke(ResourceBundlePath.class, "adjustDefinitionName",
                   new Class<?>[] { String.class, String.class, Source.class,
                                    CompilationUnit.class },
                   rbp, "messages", "p.q",
                   new Source(new LocalFile(asFile), new LocalFile(root), "p/q", "Foo", rbp, false, true),
                   null);
        });

        call("benchmark", () -> {
            CompilerBenchmarkHelper h = new CompilerBenchmarkHelper("abc");
            h.initBenchmarks(); h.initBenchmarks();
            h.getBenchmarks();
            for (int p = 0; p <= CompilerBenchmarkHelper.POSTPROCESS; p++) {
                h.startPhase(p, "Foo.as");
                h.endPhase(p);
            }
            Object logger = Proxy.newProxyInstance(
                CompilerPathProbe.class.getClassLoader(),
                new Class<?>[] { flex2.compiler.Logger.class },
                (proxy, method, margs) -> null);
            h.logBenchmarks((flex2.compiler.Logger) logger);
            h.subtract(new CompilerBenchmarkHelper("other"));
            for (int p = -1; p <= CompilerBenchmarkHelper.POSTPROCESS + 1; p++) {
                invoke(CompilerBenchmarkHelper.class, "getPhaseName", new Class<?>[] { int.class }, null, p);
            }
        });

        System.out.println("compiler path probe done");
    }
}
