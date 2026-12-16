import flex2.compiler.io.LocalFile;
import flex2.compiler.io.ResourceFile;
import flex2.compiler.io.VirtualFile;
import java.io.File;

/** Direct exercise of ResourceFile's locale resolution and VirtualFile surface. */
public class ResourceFileProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        File dir = new File("resourcefile-probe");
        dir.mkdirs();
        VirtualFile en = new LocalFile(new File(dir, "bundle_en.properties"));
        VirtualFile gb = new LocalFile(new File(dir, "bundle_gb.properties"));
        VirtualFile root = new LocalFile(dir);
        java.nio.file.Files.write(new File(dir, "bundle_en.properties").toPath(), "a=1".getBytes("UTF-8"));
        java.nio.file.Files.write(new File(dir, "bundle_gb.properties").toPath(), "a=2".getBytes("UTF-8"));

        final ResourceFile rf = new ResourceFile("bundle", new String[]{"en_US", "en_GB"},
                new VirtualFile[]{en, gb}, new VirtualFile[]{root, root});
        final ResourceFile partial = new ResourceFile("partial", new String[]{"en_US", "fr_FR"},
                new VirtualFile[]{en, null}, new VirtualFile[]{root, null});

        call("basic-accessors", () -> {
            rf.getName(); rf.getNameForReporting(); rf.getURL(); rf.getParent();
            rf.isDirectory(); rf.isTextBased(); rf.size(); rf.getMimeType();
            rf.getLastModified(); rf.getResourceFile(); rf.getResourcePathRoot();
            rf.hashCode(); rf.equals(rf); rf.equals(null);
            int nf = rf.getResourceFiles().length;
            int nr = rf.getResourcePathRoots().length;
            System.out.println("resources " + nf + "/" + nr);
            rf.complete(); partial.complete();
        });

        call("locales", () -> {
            rf.setLocale("en_US");
            rf.getNameForReporting(); rf.getURL(); rf.getParent(); rf.isDirectory();
            rf.size(); rf.getMimeType(); rf.isTextBased(); rf.getResourceFile();
            rf.getResourcePathRoot(); rf.hashCode(); rf.equals(rf);
            rf.setLocale("no_such_locale");
            rf.getResourceFile(); rf.getResourcePathRoot();
            rf.setLocale(null);
            rf.getResourceFile(); rf.getResourcePathRoot();
        });

        call("stream-and-resolve", () -> {
            rf.getInputStream().close();
            rf.toByteArray();
            rf.resolve("other.properties");
            rf.close();
        });

        call("merge", () -> {
            ResourceFile merged = new ResourceFile("merged", new String[]{"en_US", "en_GB"},
                    new VirtualFile[]{null, null}, new VirtualFile[]{null, null});
            merged.complete();
            merged.merge(null);
            merged.merge(rf);
            merged.complete();
            int nf = merged.getResourceFiles().length;
            int nr = merged.getResourcePathRoots().length;
            System.out.println("merged " + nf + "/" + nr);
            merged.getResourceFile();
        });

        call("empty-resource", () -> {
            ResourceFile empty = new ResourceFile("empty", null, null, null);
            empty.getNameForReporting(); empty.getURL(); empty.getParent();
            empty.isDirectory(); empty.size(); empty.getMimeType(); empty.toByteArray();
            empty.resolve("x"); empty.close(); empty.equals(null); empty.hashCode();
            empty.isTextBased(); empty.complete(); empty.getResourceFile();
        });

        System.out.println("resource file probe done");
    }
}
