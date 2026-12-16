import flex2.compiler.io.DeletedFile;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.NetworkFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.io.VirtualZipFile;
import flex2.compiler.io.ZipFileHolder;
import flex2.compiler.swc.zip.ZipFile;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Cover residual VirtualFile implementations via their public API. */
public class IoProbe {
    static void surface(String label, VirtualFile v) {
        t(v::getName);
        t(v::getNameForReporting);
        t(v::getURL);
        t(v::getParent);
        t(v::size);
        t(v::isDirectory);
        t(v::getMimeType);
        t(v::isTextBased);
        t(v::getLastModified);
        t(() -> { try { InputStream in = v.getInputStream(); if (in != null) in.close(); } catch (Exception e) { } });
        t(() -> { try { v.toByteArray(); } catch (Exception e) { } });
        t(() -> v.resolve("rel.as"));
        t(v::close);
        t(v::hashCode);
        t(() -> v.equals(v));
        t(() -> v.equals(null));
        t(v::toString);
    }
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) throws Exception {
        // DeletedFile
        DeletedFile d1 = new DeletedFile("deleted.as");
        DeletedFile d2 = new DeletedFile("deleted.as");
        DeletedFile d3 = new DeletedFile("other.as");
        surface("deleted", d1);
        t(() -> d1.equals(d2));
        t(() -> d1.equals(d3));

        // InMemoryFile - all three constructors
        byte[] data = "hello in-memory".getBytes(StandardCharsets.UTF_8);
        InMemoryFile m1 = new InMemoryFile(data, "mem.as", "text/plain", 123L);
        InMemoryFile m2 = new InMemoryFile(data.clone(), "mem.as", "text/plain", 123L);
        InMemoryFile m3 = new InMemoryFile(new ByteArrayInputStream(data), "stream.as", "text/plain", 456L);
        InMemoryFile m4 = new InMemoryFile(new ByteArrayInputStream(data), 99L, "sized.as", "text/plain", 789L);
        surface("memory", m1);
        surface("stream", m3);
        surface("sized", m4);
        t(() -> m1.equals(m2));
        t(() -> m1.equals(m3));
        t(() -> m1.equals(null));

        // NetworkFile over a real file: URL
        File tmp = new File("netfile.txt");
        try (FileOutputStream fos = new FileOutputStream(tmp)) {
            fos.write("network data".getBytes(StandardCharsets.UTF_8));
        }
        URL url = tmp.toURI().toURL();
        NetworkFile n1 = new NetworkFile(url);
        NetworkFile n2 = new NetworkFile(url);
        surface("network", n1);
        t(() -> n1.equals(n2));
        t(() -> n1.equals(d1));

        // VirtualZipFile over a real staged zip
        File zipFile = new File("probe.zip");
        try (ZipOutputStream zos = new ZipOutputStream(new FileOutputStream(zipFile))) {
            zos.putNextEntry(new ZipEntry("entry.txt"));
            zos.write("zipped data".getBytes(StandardCharsets.UTF_8));
            zos.closeEntry();
        }
        ZipFileHolder holder = new ZipFileHolder(new ZipFile(zipFile), zipFile.getPath());
        VirtualZipFile z1 = new VirtualZipFile(holder, "text/plain", "zipvf", "entry.txt");
        VirtualZipFile z2 = new VirtualZipFile(holder, "text/plain", "zipvf", "entry.txt");
        surface("zip", z1);
        t(() -> z1.equals(z2));
        t(() -> z1.equals(d1));
        t(() -> holder.close());

        System.out.println("IoProbe done");
    }
}
