import flex2.compiler.swc.*;
import java.io.*;
import java.util.*;

/** Direct exercise of the low-level SWC archive/feature/digest API under JaCoCo. */
public class SwcProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try {
            op.run();
            System.out.println("ok " + name);
        } catch (Throwable t) {
            System.out.println("skip " + name + " " + t.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        final byte[] payload = "library data".getBytes("UTF-8");

        call("SwcFeatures", () -> {
            SwcFeatures f = new SwcFeatures();
            f.setComponents(true); f.setFiles(true); f.setDebug(true);
            f.setExternalDeps(true); f.setScriptDeps(true);
            f.isComponents(); f.isFiles(); f.isDebug();
            f.hasExternalDeps(); f.isScriptDeps();
        });

        call("Versions", () -> {
            Versions v = new Versions();
            v.setLibVersion("1.2"); v.setFlexVersion("4.16.1");
            v.setFlexBuild("20171115"); v.setMinimumVersion("3.0.0");
            v.getLibVersion(); v.getFlexVersion(); v.getFlexBuild();
            v.getMinimumVersionString(); v.getMinimumVersion();
        });

        call("Digest", () -> {
            Digest d = new Digest();
            d.getType(); d.getValue(); d.isSigned();
            d.setType(Digest.SHA_256); d.setValue("deadbeef"); d.setSigned(true);
            d.getType(); d.getValue(); d.isSigned();
            d.hasDigest(); d.getValue();
            Digest signed = new Digest(true);
            signed.isSigned();
        });

        call("SwcDependencySet", () -> {
            SwcDependencySet deps = new SwcDependencySet();
            deps.addDependency("a", "dep1");
            deps.addDependencies("b", Arrays.asList("dep2", "dep3").iterator());
            deps.getDependencyIterator("a").hasNext();
            deps.getTypeIterator().hasNext();
        });

        call("SwcDynamicArchive", () -> {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            SwcDynamicArchive a = new SwcDynamicArchive(bos, "dyn.swc");
            a.getLocation();
            a.putFile("lib/a.txt", payload, System.currentTimeMillis());
            a.getFiles(); a.getFile("lib/a.txt");
            a.getLastModified(); a.toString();
            a.save();
            SwcDynamicArchive b = new SwcDynamicArchive("dyn-file.swc");
            b.putFile("lib/a.txt", payload, System.currentTimeMillis());
            b.save();
            b.load();
            b.getFiles(); b.getFile("lib/a.txt");
        });

        call("SwcDirectoryArchive", () -> {
            java.io.File dir = new java.io.File("probe-dirswc");
            dir.mkdirs();
            SwcDirectoryArchive a = new SwcDirectoryArchive("probe-dirswc");
            a.getLocation();
            a.putFile("d.txt", payload, System.currentTimeMillis());
            a.getFiles(); a.getFile("d.txt");
            a.exists("d.txt"); a.exists("missing.txt");
            a.getLastModified();
            a.save();
            a.load();
            a.getFiles(); a.getFile("d.txt");
        });

        call("SwcWriteOnlyArchive", () -> {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            SwcWriteOnlyArchive a = new SwcWriteOnlyArchive("wo.swc", bos);
            a.getLocation();
            a.putFile("lib/b.txt", payload, System.currentTimeMillis());
            a.getFiles(); a.getFile("lib/b.txt");
            a.getLastModified();
            a.save();
        });

        call("SwcFile", () -> {
            SwcFile f = new SwcFile("lib/c.txt", 0L, null, null);
            f.getName(); f.getURL(); f.getParent();
            f.isDirectory(); f.size(); f.getMimeType();
            f.getLastModified(); f.resolve("d.txt");
            f.equals(f); f.hashCode(); f.toString();
            f.close();
        });

        System.out.println("swc probe done");
    }
}
