import flex2.compiler.Source;
import flex2.compiler.SourcePath;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.util.QName;
import java.io.File;
import java.lang.reflect.Method;

/** Direct exercise of SourcePath resolution, preference and cache paths. */
public class SourcePathProbe {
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
        Method m = SourcePath.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    public static void main(String[] args) throws Exception {
        File dir1 = new File("sp-src1");
        File dir2 = new File("sp-src2");
        File pkg1 = new File(dir1, "p/q");
        File pkg2 = new File(dir2, "p/q");
        pkg1.mkdirs(); pkg2.mkdirs();
        java.nio.file.Files.write(new File(pkg1, "Def.as").toPath(),
                                  "package p.q; public class Def {}".getBytes("UTF-8"));
        java.nio.file.Files.write(new File(pkg2, "Other.as").toPath(),
                                  "package p.q; public class Other {}".getBytes("UTF-8"));

        // SourcePath expects MIME types, not file extensions.
        final SourcePath sp = new SourcePath(new String[]{flex2.compiler.util.MimeMappings.AS,
                                                        flex2.compiler.util.MimeMappings.MXML}, true);

        call("add-path-elements", () -> {
            sp.addPathElements(new VirtualFile[]{new LocalFile(dir1), new LocalFile(dir2)});
            sp.getPaths().size();
        });

        call("definitions", () -> {
            sp.hasDefinition(new QName("p.q", "Def"));
            sp.hasDefinition(new QName("p.q", "Other"));
            sp.hasDefinition(new QName("p.q", "Missing"));
            sp.hasDefinition(new QName("p.q", "Missing"));
            sp.findSource("p.q", "Def");
            sp.findSource("p.q", "Missing");
        });

        call("resolve", () -> {
            sp.resolve("/p/q/Def.as");
            sp.resolve("/p/q/Missing.as");
        });

        call("has-directory", () -> {
            invoke(sp, "hasDirectory", new Class<?>[]{File.class, String.class}, dir1, "p.q");
            invoke(sp, "hasDirectory", new Class<?>[]{File.class, String.class}, dir1, "no.such.pkg");
            invoke(sp, "hasDirectory", new Class<?>[]{File.class, String.class}, dir1, "");
        });

        call("new-source", () -> {
            Object s = invoke(sp, "newSource", new Class<?>[]{File.class, File.class, String.class, String.class},
                              new File(pkg1, "Def.as"), dir1, "p.q", "Def");
            ((Source) s).getName();
        });

        call("check-preference", () -> {
            Source preferred = new Source(new LocalFile(new File(pkg1, "Def.as")),
                                          new LocalFile(dir1), "p/q", "Def", sp, false, false);
            invoke(sp, "checkPreference", new Class<?>[]{Source.class}, preferred);
            Source second = new Source(new LocalFile(new File(pkg1, "Def.as")),
                                       new LocalFile(dir2), "p/q", "Def", sp, false, false);
            invoke(sp, "checkPreference", new Class<?>[]{Source.class}, second);
            call("check-preference-no-relative", () -> {
                Source noRelativePath = new Source(new LocalFile(new File(pkg1, "Def.as")),
                                                   new LocalFile(new File(pkg1, "Def.as")), "", "Def", sp, false, false);
                invoke(sp, "checkPreference", new Class<?>[]{Source.class}, noRelativePath);
            });
        });

        System.out.println("source path probe done");
    }
}
