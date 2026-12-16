import flex2.compiler.Source;
import flex2.compiler.SourceList;
import flex2.compiler.SourcePath;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.swc.*;
import flex2.compiler.util.NameMappings;
import flex2.tools.CompcConfiguration;
import java.io.File;
import java.util.*;

/** Direct exercise of SwcAPI entry points that compc's normal path does not reach. */
public class SwcApiEntryProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        File src = new File("swcapi-src");
        File pkg = new File(src, "p/q");
        pkg.mkdirs();
        java.nio.file.Files.write(new File(pkg, "Def.as").toPath(),
                                  "package p.q { public class Def {} }".getBytes("UTF-8"));
        final SourcePath sp = new SourcePath(new String[]{"as"}, true);
        sp.addPathElements(new VirtualFile[]{new LocalFile(src)});
        final SourceList sl = new SourceList(new ArrayList<VirtualFile>(), new VirtualFile[0],
                                             null, new String[]{"as"});
        final Map<String, Source> classes = new HashMap<String, Source>();

        final NameMappings mappings = new NameMappings();
        mappings.addClass("uri:test", "MyComp", "p.q.Def");
        mappings.addLookupOnly("uri:test", "p.q.LookupOnly");

        call("namespace-components", () -> {
            List<SwcComponent> cs = SwcAPI.setupNamespaceComponents(
                Arrays.asList("uri:test"), mappings, sp, sl, classes, false, false);
            System.out.println("components=" + cs.size());
        });

        call("lookup-only", () -> {
            List<SwcComponent> cs = SwcAPI.setupNamespaceComponents(
                Arrays.asList("uri:test"), mappings, sp, sl, new HashMap<String, Source>(), true, false);
            System.out.println("lookup-only=" + cs.size());
        });

        call("asdoc-all", () -> {
            NameMappings asdoc = new NameMappings();
            asdoc.addClass("uri:asdoc", "MissingComp", "p.q.NoSuchClass");
            List<SwcComponent> cs = SwcAPI.setupNamespaceComponents(
                Arrays.asList("uri:asdoc"), asdoc, sp, sl, new HashMap<String, Source>(), false, true);
            System.out.println("asdoc=" + cs.size());
        });

        call("unknown-namespace", () -> SwcAPI.setupNamespaceComponents(
            Arrays.asList("uri:unknown"), mappings, sp, sl, classes, false, false));

        call("setup-classes", () -> {
            SwcAPI.setupClasses(Arrays.asList("p/q/Def", "no.such.Class", "missing.as"),
                                sp, sl, new HashMap<String, Source>());
        });

        call("link-empty", () -> {
            SwcMovie movie = SwcAPI.link(new CompcConfiguration(), new ArrayList<flex2.compiler.CompilationUnit>());
            movie.getExportedUnits().size();
        });

        call("export-swc-overload", () -> {
            CompcConfiguration cfg = new CompcConfiguration();
            cfg.cfgOutput(null, "swcapi-entry.swc");
            Map<String, VirtualFile> extra = new HashMap<String, VirtualFile>();
            extra.put("extra.txt", new InMemoryFile("x".getBytes("UTF-8"), "extra.txt", "text/plain", 1L));
            cfg.addFiles(extra);
            SwcAPI.exportSwc(cfg, new ArrayList<flex2.compiler.CompilationUnit>(),
                             new ArrayList<SwcComponent>(), new SwcCache(), new HashMap<String, VirtualFile>());
        });

        System.out.println("swc api entry probe done");
    }
}
