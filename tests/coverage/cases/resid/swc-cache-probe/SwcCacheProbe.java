import flex2.compiler.swc.Digest;
import flex2.compiler.swc.SwcCache;
import flex2.compiler.swc.SwcGroup;
import flex2.compiler.swc.SwcLibrary;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedList;
import java.util.List;
import java.util.Map;

/** Residual SWC cache / group / library object-graph paths. */
public class SwcCacheProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static Object invoke(Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = SwcCache.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static SwcGroup group() throws Exception {
        Constructor<SwcGroup> ctor = SwcGroup.class.getDeclaredConstructor(Map.class);
        ctor.setAccessible(true);
        return ctor.newInstance(new HashMap<String, flex2.compiler.swc.Swc>());
    }

    public static void main(String[] args) throws Exception {
        final String swcPath = args.length > 0 ? args[0] : "missing.swc";
        call("swccache-groups", () -> {
            SwcCache cache = new SwcCache();
            cache.setLazyRead(false);
            cache.getSwcGroup(new String[] {});
            cache.getSwcGroup(new VirtualFile[] { new LocalFile(new File(swcPath)) });
            SwcGroup loaded = cache.getSwcGroup(new String[] { swcPath });
            loaded.getNumberLoaded(); loaded.getNameMappings(); loaded.getFiles();
            loaded.getScriptMap(); loaded.getQNames(); loaded.getSwcs();
            loaded.getSwcTimes(); loaded.getObsoleted();
            loaded.getFile("lib/Foo"); loaded.getSwc("lib.Foo");
            cache.getSwcGroup(new ArrayList<SwcGroup>(), group());
            List<SwcGroup> groups = new ArrayList<SwcGroup>();
            groups.add(null);
            groups.add(group());
            cache.getSwcGroup(groups, null);
            cache.setLastModified("some.swc", 123L);
            cache.remove("some.swc");
        });

        call("swccache-getswcs-missing", () -> {
            SwcCache cache = new SwcCache();
            Object map = invoke(cache, "getSwcs", new Class<?>[] { String.class }, "does-not-exist.swc");
            System.out.println("map=" + ((Map<?, ?>) map).size());
        });

        call("swccache-getswcs-dir", () -> {
            File dir = new File("swc-cache-dir");
            dir.mkdirs();
            java.nio.file.Files.write(new File(dir, "a.swc").toPath(), new byte[] { 1, 2, 3 });
            java.nio.file.Files.write(new File(dir, "b-generated.swc").toPath(), new byte[] { 1 });
            java.nio.file.Files.write(new File(dir, "c.txt").toPath(), new byte[] { 1 });
            SwcCache cache = new SwcCache();
            Object map = invoke(cache, "getSwcs", new Class<?>[] { String.class }, swcPath);
            invoke(cache, "getSwc", new Class<?>[] { File.class }, new File(swcPath));
            System.out.println("swc loaded=" + ((Map<?, ?>) map).size());
            Object dirMap = invoke(cache, "getSwcs", new Class<?>[] { String.class }, dir.getPath());
            System.out.println("dir map=" + ((Map<?, ?>) dirMap).size());
        });

        call("swcgroup-empty", () -> {
            SwcGroup g = group();
            g.getNumberLoaded(); g.getNameMappings(); g.getFiles(); g.getScriptMap();
            g.getQNames(); g.getSwcs(); g.getSwcTimes(); g.getObsoleted();
            g.getFile("missing"); g.getSwc("missing"); g.close();
        });

        call("swclibrary", () -> {
            SwcLibrary lib = new SwcLibrary(null, "library.swf");
            lib.getPath(); lib.getSwc();
            lib.getExterns(); lib.getMetadata();
            lib.setMetadata(new java.util.TreeSet<String>(Arrays.asList("a", "b")));
            lib.addMetadata(Arrays.asList("c"));
            lib.getMetadata();
            Digest d = new Digest();
            d.setType("SHA-256"); d.setValue("abcd"); d.setSigned(false);
            d.hasDigest();
            lib.setDigest(d);
            lib.getDigest("SHA-256", false);
            lib.getDigest("SHA-256", true);
            lib.getDigests();
            lib.setDigests(new HashMap<String, Digest>());
            lib.getDigests();
            lib.addScript("s1", new java.util.TreeSet<String>(Arrays.asList("A", "B")),
                          new flex2.compiler.swc.SwcDependencySet(), 0L, null);
            lib.getScriptIterator().hasNext();
            lib.getSymbol("A");
            Method getScript = SwcLibrary.class.getDeclaredMethod(
                "getScript", flash.swf.tags.DoABC.class);
            getScript.setAccessible(true);
            getScript.invoke(lib, new Object[] { null });
            lib.clear();
            lib.getSwcLocation();
            lib.getSwcCreationTime();
        });

        System.out.println("swc cache probe done");
    }
}
