import flex2.compiler.CompilationUnit;
import flex2.compiler.swc.*;
import macromedia.asc.util.ByteList;
import java.io.File;
import java.io.FileWriter;
import java.lang.reflect.Field;
import java.util.Collections;

public class CompresSwcProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static CompilationUnit bytecodeUnit() throws Exception {
        flex2.compiler.Source source = new flex2.compiler.Source(
            new flex2.compiler.io.LocalFile(new File("Foo.as")), "", "Foo", null, false, true);
        CompilationUnit unit = source.newCompilationUnit(null, null);
        Field state = CompilationUnit.class.getDeclaredField("state");
        state.setAccessible(true);
        state.setInt(unit, CompilationUnit.abc);
        unit.bytes = new ByteList();
        unit.bytes.addAll(new byte[]{1, 2, 3});
        return unit;
    }
    public static void main(String[] args) {
        call("features", () -> {
            SwcFeatures f = new SwcFeatures();
            f.setComponents(true); f.setFiles(true); f.setDebug(true);
            f.setExternalDeps(true); f.setScriptDeps(true);
            System.out.println("flags=" + f.isComponents() + f.isFiles() + f.isDebug()
                + f.hasExternalDeps() + f.isScriptDeps());
        });
        call("versions", () -> {
            Versions v = new Versions();
            v.setFlexVersion("4.16.1"); v.setFlexBuild("build1"); v.setMinimumVersion("4.0.0");
            System.out.println("v=" + v.getFlexVersion() + " b=" + v.getFlexBuild()
                + " min=" + v.getMinimumVersionString());
        });
        call("component", () -> {
            SwcComponent c = new SwcComponent("lib.Foo", "Foo", "uri:lib");
            c.setIcon("icon.png"); c.setDocs("docs"); c.setPreview("preview.png");
            System.out.println("c=" + c.getClassName() + c.getName() + c.getUri()
                + c.getIcon() + c.getDocs() + c.getPreview() + c.getLocation());
        });
        call("script", () -> {
            SwcScript s = new SwcScript(null, "lib/Foo", Collections.singleton("lib.Foo"), null, 0L, null);
            s.setCompilationUnit(null);
            s.setCompilationUnit(bytecodeUnit());
            System.out.println("unit=" + (s.getCompilationUnit() != null));
        });
        call("lazy-real", () -> {
            SwcLazyReadArchive a = new SwcLazyReadArchive(args[0]);
            a.load();
            System.out.println("files=" + a.getFiles().size());
            a.close();
        });
        call("lazy-corrupt", () -> {
            File bad = File.createTempFile("compres-bad", ".swc");
            try (FileWriter w = new FileWriter(bad)) { w.write("not a zip file"); }
            SwcLazyReadArchive a = new SwcLazyReadArchive(bad.getPath());
            a.load();
        });
    }
}
