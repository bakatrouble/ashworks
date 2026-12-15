import flex2.compiler.io.InMemoryFile;
import flex2.compiler.swc.*;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Method;

/** Direct exercise of SwcFile's lazy VirtualFile resolution. */
public class SwcFileProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        SwcDynamicArchive archive = new SwcDynamicArchive(bos, "swcfile-probe.swc");
        archive.putFile("lib/a.txt", "aaa".getBytes("UTF-8"), 111L);
        archive.putFile("lib/d.txt", "ddd".getBytes("UTF-8"), 222L);
        Swc swc = new Swc(archive);
        final SwcFile file = new SwcFile("lib/a.txt", 111L, swc, archive);

        call("accessors", () -> {
            file.getName(); file.getNameForReporting(); file.getSwc();
            file.isDirectory(); file.isTextBased(); file.getLastModified();
            file.hashCode(); file.toString();
            SwcFile.getSwcLocation("loc$lib/a.txt");
            SwcFile.getSwcLocation("plain.txt");
            SwcFile.getFilePath("loc$lib/a.txt");
            SwcFile.getFilePath("plain.txt");
        });

        call("lazy-file", () -> {
            file.getURL(); file.getParent(); file.size(); file.getMimeType();
            file.getInputStream().close();
            file.close();
        });

        call("resolve", () -> {
            file.resolve("d.txt");
            file.resolve("../other.txt");
            file.resolve("swcfile-probe.swc$lib/d.txt");
        });

        call("equals", () -> {
            file.equals(file);
            file.equals(new SwcFile("lib/a.txt", 111L, swc, archive));
            file.equals("not a swc file");
        });

        call("toByteArray-unsupported", () -> file.toByteArray());

        call("missing-file", () -> {
            SwcFile missing = new SwcFile("lib/missing.txt", 0L, swc, archive);
            missing.size();
        });

        call("private-createVirtualFile", () -> {
            Method m = SwcFile.class.getDeclaredMethod("createVirtualFile");
            m.setAccessible(true);
            m.invoke(new SwcFile("lib/d.txt", 222L, swc, archive));
        });

        archive.close();
        System.out.println("swc file probe done");
    }
}
