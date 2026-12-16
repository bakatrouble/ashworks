import flex2.compiler.AssetInfo;
import flex2.compiler.CompilationUnit;
import flex2.compiler.CompilerContext;
import flex2.compiler.Source;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.util.LineNumberMap;
import flex2.compiler.util.MultiName;
import flex2.compiler.util.MultiNameMap;
import flex2.compiler.util.QName;
import java.io.File;
import java.lang.reflect.Method;
import java.util.*;

/** Direct exercise of Source's include, fragment, copy and static factory paths. */
public class SourceProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static Object invoke(Class<?> cls, Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = cls.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static final Class<?>[] NEW_SIG = new Class<?>[]{VirtualFile.class, long.class, VirtualFile.class,
        String.class, String.class, Object.class, boolean.class, boolean.class, boolean.class,
        Set.class, Map.class, flex2.compiler.util.LocalLogger.class};
    static final Class<?>[] NEW_BYTES_SIG = new Class<?>[]{byte[].class, String.class, long.class, VirtualFile.class,
        String.class, String.class, Object.class, boolean.class, boolean.class, boolean.class,
        Set.class, Map.class, flex2.compiler.util.LocalLogger.class};
    static final Class<?>[] POPULATE_SIG = new Class<?>[]{Source.class, long.class, VirtualFile.class,
        String.class, String.class, Object.class, boolean.class, boolean.class, boolean.class,
        Set.class, Map.class, flex2.compiler.util.LocalLogger.class};

    public static void main(String[] args) throws Exception {
        final File backing = new File("source-probe.as");
        java.nio.file.Files.write(backing.toPath(), "package p; public class source_probe {}".getBytes("UTF-8"));
        final VirtualFile file = new LocalFile(backing);
        final Source src = new Source(file, "source-probe.as", "source-probe", null, false, false);

        call("updated", () -> {
            src.setFileTime(1L);
            src.isUpdated();
            src.setFileTime(backing.lastModified());
            src.isUpdated();
        });

        call("includes", () -> {
            File inc = new File("source-probe-inc.as");
            inc.createNewFile();
            VirtualFile vf = new LocalFile(inc);
            src.addFileInclude(vf);
            src.addFileInclude("source-probe-inc.as");
            src.addFileInclude((VirtualFile) null);
            src.getFileIncludes();
            src.getFileIncludesSet();
            src.getFileIncludeTimes();
            src.isIncludedFile(inc.getName());
            invoke(Source.class, src, "getFileIncludeTime", new Class<?>[]{VirtualFile.class}, vf);
            src.getUpdatedFileIncludes();
            inc.setLastModified(0L);
            Iterator<VirtualFile> updated = src.getUpdatedFileIncludes();
            while (updated != null && updated.hasNext()) updated.next().getName();
            src.addFileIncludes(new Source(new InMemoryFile("x".getBytes("UTF-8"), "x.as", "text/plain", 1L), "x.as", "x", null, false, false));
        });

        call("fragments", () -> {
            src.addSourceFragment("f", "value", new LineNumberMap("source-probe.as"));
            src.getSourceFragment("f");
            src.getSourceFragmentLineMaps();
            src.addSourceFragment("g", "other", null);
            src.getSourceFragmentLineMaps();
        });

        call("identity", () -> {
            src.compareTo(src);
            src.equals(src);
            src.equals("x");
            src.hashCode();
            src.toString();
            src.reused();
            src.getReuseCount();
            src.setTotalDependentCount(2);
            src.getTotalDependentCount();
        });

        call("asset-info-update", () -> {
            Map<String, Object> a = new HashMap<String, Object>();
            a.put("source", "a");
            Map<String, Object> b = new HashMap<String, Object>();
            b.put("source", "b");
            Source one = new Source(new InMemoryFile("x".getBytes("UTF-8"), "one.as", "text/plain", 1L), "one.as", "one", null, false, false);
            Source two = new Source(new InMemoryFile("y".getBytes("UTF-8"), "two.as", "text/plain", 1L), "two.as", "two", null, false, false);
            one.setAssetInfo(new AssetInfo(null, null, 0L, a));
            two.setAssetInfo(new AssetInfo(null, null, 0L, b));
            invoke(Source.class, one, "isUpdated", new Class<?>[]{Source.class}, two);
            a.put("source", "a");
            invoke(Source.class, one, "isUpdated", new Class<?>[]{Source.class}, one);
        });

        call("copy-compilation-unit", () -> {
            CompilationUnit from = src.newCompilationUnit(null, new CompilerContext());
            CompilationUnit to = src.newCompilationUnit(null, new CompilerContext());
            from.topLevelDefinitions.add(new QName("p.Def"));
            from.inheritance.add(new QName("p.Base"));
            from.types.add(new QName("p.Type"));
            from.namespaces.add(new QName("p.Ns"));
            from.expressions.add(new QName("p.Expr"));
            from.inheritanceHistory = new MultiNameMap();
            from.typeHistory = new MultiNameMap();
            from.namespaceHistory = new MultiNameMap();
            from.expressionHistory = new MultiNameMap();
            Source.copyCompilationUnit(from, to, true);
            Source.copyCompilationUnit(from, to, false);
        });

        call("static-factories", () -> {
            Set<VirtualFile> includes = new HashSet<VirtualFile>(src.getFileIncludesSet());
            Map<VirtualFile, Long> times = new HashMap<VirtualFile, Long>(src.getFileIncludeTimes());
            invoke(Source.class, null, "newSource", NEW_SIG, file, 123L, file, "rel", "short", null,
                   false, false, false, includes, times, null).toString();
            invoke(Source.class, null, "newSource", NEW_BYTES_SIG, "abc".getBytes("UTF-8"), "abc.as", 123L,
                   file, "rel", "short", null, false, false, false, includes, times, null).toString();
            invoke(Source.class, null, "populateSource", POPULATE_SIG, src, 124L, file, "rel2", "short2", null,
                   false, false, false, includes, times, null).toString();
        });

        call("remove-compilation-unit", () -> {
            src.newCompilationUnit(null, new CompilerContext());
            invoke(Source.class, src, "removeCompilationUnit", new Class<?>[]{});
        });

        call("copy-and-close", () -> {
            Source copy = src.copy();
            src.close();
            System.out.println("copy=" + copy);
        });

        System.out.println("source probe done");
    }
}
