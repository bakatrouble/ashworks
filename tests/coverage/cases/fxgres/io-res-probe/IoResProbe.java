import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.lang.reflect.Field;
import java.net.MalformedURLException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

import flex2.compiler.io.DeletedFile;
import flex2.compiler.io.FileUtil;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.NetworkFile;
import flex2.compiler.io.VirtualZipFile;
import flex2.compiler.io.ZipFileHolder;
import flex2.compiler.swc.zip.ZipFile;

/** Residual flex2.compiler.io arms (fxgres): LocalFile URL/resolve (incl.
 *  traced arm and MalformedURLException catch via a File subclass),
 *  DeletedFile/NetworkFile/InMemoryFile surfaces, VirtualZipFile over a
 *  staged zip, and FileUtil read/write/BOM/canonical arms. */
public class IoResProbe {
    interface TR { void run() throws Throwable; }

    static void t(TR r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void setField(Object target, Class<?> cls, String name, Object value) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    static class BadUrlFile extends File {
        BadUrlFile(String path) { super(path); }
        @Override public java.net.URL toURL() throws MalformedURLException {
            throw new MalformedURLException("bad");
        }
    }

    static class BadCanonicalFile extends File {
        BadCanonicalFile(String path) { super(path); }
        @Override public String getCanonicalPath() throws IOException {
            throw new IOException("nope");
        }
        @Override public File getCanonicalFile() throws IOException {
            throw new IOException("nope");
        }
    }

    public static void main(String[] args) throws Exception {
        // Enable Trace.pathResolver before flash.util.Trace class loads.
        System.setProperty("trace.pathResolver", "true");

        // ---- stage fixtures ----
        File dir = new File("io-fixture-dir");
        dir.mkdirs();
        File child = new File(dir, "child.txt");
        try (FileOutputStream fos = new FileOutputStream(child)) {
            fos.write("hello\nworld\n".getBytes(StandardCharsets.UTF_8));
        }
        File bomFile = new File("io-fixture-bom.txt");
        try (FileOutputStream fos = new FileOutputStream(bomFile)) {
            fos.write(new byte[]{(byte) 0xEF, (byte) 0xBB, (byte) 0xBF});
            fos.write("bom-content".getBytes(StandardCharsets.UTF_8));
        }
        File zipPath = new File("io-fixture.zip");
        try (ZipOutputStream zos = new ZipOutputStream(new FileOutputStream(zipPath))) {
            zos.putNextEntry(new ZipEntry("pkg/"));
            zos.closeEntry();
            zos.putNextEntry(new ZipEntry("pkg/inner.txt"));
            zos.write("inner-bytes".getBytes(StandardCharsets.UTF_8));
            zos.closeEntry();
            zos.putNextEntry(new ZipEntry("top.txt"));
            zos.write("top-bytes".getBytes(StandardCharsets.UTF_8));
            zos.closeEntry();
        }

        // ---- LocalFile ----
        LocalFile lfDir = new LocalFile(dir);
        t(lfDir::getName);
        t(lfDir::getNameForReporting);
        t(lfDir::getURL);
        t(lfDir::getParent);
        t(lfDir::isDirectory);
        t(lfDir::size);
        t(lfDir::getMimeType);
        t(lfDir::getLastModified);
        t(lfDir::isTextBased);
        t(lfDir::toString);
        t(lfDir::hashCode);
        t(() -> { try { lfDir.getInputStream().close(); } catch (Throwable ignored) { } });
        t(() -> { try { lfDir.toByteArray(); } catch (Throwable ignored) { } });
        t(() -> lfDir.resolve("child.txt"));          // directory arm (+ traced log)
        LocalFile lfChild = new LocalFile(child);
        t(() -> lfChild.resolve("sibling.txt"));      // file/parent arm (missing -> null)
        t(() -> lfDir.resolve("missing.txt"));        // not-exists arm
        t(() -> lfChild.equals(lfChild));
        t(() -> lfChild.equals(new LocalFile(child)));
        t(() -> lfChild.equals("x"));
        t(() -> lfChild.equals(null));
        lfDir.close();
        LocalFile badUrl = new LocalFile(new BadUrlFile(child.getPath()));
        t(badUrl::getURL);                            // MalformedURLException catch arm

        // ---- DeletedFile ----
        DeletedFile df = new DeletedFile("gone.txt");
        t(df::getName);
        t(df::getNameForReporting);
        t(df::getURL);
        t(df::getParent);
        t(df::size);
        t(df::isDirectory);
        t(df::getMimeType);                           // lazy mime arm + cached arm
        t(df::getMimeType);
        t(() -> { try { df.getInputStream(); } catch (Throwable ignored) { } });
        t(() -> { try { df.toByteArray(); } catch (Throwable ignored) { } }); // UnsupportedOperationException
        t(df::getLastModified);
        t(() -> df.resolve("x"));
        t(df::isTextBased);
        t(df::hashCode);
        t(() -> df.equals(df));
        t(() -> df.equals(new DeletedFile("gone.txt")));
        t(() -> df.equals(new DeletedFile("other.txt")));
        t(() -> df.equals(null));
        df.close();

        // ---- NetworkFile (file: URL) ----
        NetworkFile nf = new NetworkFile(child.toURI().toURL());
        t(nf::getName);
        t(nf::getNameForReporting);
        t(nf::getURL);
        t(nf::getParent);
        t(nf::isDirectory);
        t(nf::size);
        t(nf::getMimeType);
        t(nf::getLastModified);
        t(nf::isTextBased);
        t(() -> { try { nf.getInputStream().close(); } catch (Throwable ignored) { } });
        t(() -> { try { nf.toByteArray(); } catch (Throwable ignored) { } }); // UnsupportedOperationException
        t(() -> nf.resolve("x"));
        t(nf::hashCode);
        t(() -> nf.equals(nf));
        t(() -> { try { nf.equals(new NetworkFile(child.toURI().toURL())); } catch (Throwable ignored) { } });
        t(() -> nf.equals(null));
        nf.close();

        // ---- InMemoryFile ----
        InMemoryFile im1 = new InMemoryFile("data".getBytes(StandardCharsets.UTF_8),
            "mem.txt", "text/plain", 42L);
        InMemoryFile im2 = new InMemoryFile(new ByteArrayInputStream(
            "data".getBytes(StandardCharsets.UTF_8)), "mem.txt", "text/plain", 42L);
        InMemoryFile im3 = new InMemoryFile(new ByteArrayInputStream(
            "data".getBytes(StandardCharsets.UTF_8)), 4L, "mem.txt", "text/plain", 42L);
        for (InMemoryFile im : new InMemoryFile[]{im1, im2, im3}) {
            t(im::getName);
            t(im::getNameForReporting);
            t(im::getURL);
            t(im::getParent);
            t(im::isDirectory);
            t(im::size);
            t(im::getMimeType);
            t(im::getLastModified);
            t(im::isTextBased);
            t(im::toString);
            t(im::hashCode);
            t(() -> im.resolve("x"));
            t(() -> { try { im.getInputStream().close(); } catch (Throwable ignored) { } });
            t(() -> { try { im.toByteArray(); } catch (Throwable ignored) { } });
        }
        t(() -> im1.equals(im1));                     // identity arm
        t(() -> im1.equals(im2));                     // equal-fields arm
        t(() -> im1.equals(new InMemoryFile("xx".getBytes(StandardCharsets.UTF_8),
            "mem.txt", "text/plain", 42L)));          // differing length arm
        t(() -> im1.equals(null));
        im1.close();

        // ---- VirtualZipFile over staged zip ----
        ZipFileHolder holder = new ZipFileHolder(null, zipPath.getAbsolutePath());
        t(holder::getZipFile);                        // lazy open arm
        t(holder::getPath);
        VirtualZipFile vzTop = new VirtualZipFile(holder, "text/plain",
            zipPath.getAbsolutePath() + "$top.txt", "top.txt");
        t(vzTop::getName);
        t(vzTop::getNameForReporting);
        t(vzTop::getMimeType);
        t(vzTop::getParent);
        t(vzTop::isDirectory);
        t(vzTop::isTextBased);
        t(vzTop::getURL);
        t(vzTop::size);
        t(vzTop::getLastModified);
        t(vzTop::hashCode);
        t(() -> vzTop.equals(vzTop));
        t(() -> vzTop.equals(new VirtualZipFile(holder, "text/plain", "x", "top.txt")));
        t(() -> { try { vzTop.toByteArray(); } catch (Throwable ignored) { } }); // readBytes success arm
        t(() -> { try { vzTop.getInputStream().close(); } catch (Throwable ignored) { } });
        VirtualZipFile vzInner = new VirtualZipFile(holder, "text/plain",
            zipPath.getAbsolutePath() + "$pkg/inner.txt", "pkg/inner.txt");
        t(() -> vzInner.resolve("sibling.txt"));      // slash-prefix resolve (missing)
        t(() -> vzInner.resolve("../top.txt"));       // slash-prefix resolve (present-ish)
        t(() -> vzTop.resolve("pkg/inner.txt"));      // no-slash resolve (present)
        t(() -> vzTop.resolve("nope.txt"));           // no-slash resolve (missing)

        // Invalid-handle retry arm: close the underlying ZipFile's RAF so the
        // first readBytes throws IOException; toByteArray then refreshes the
        // holder (close + lazy reopen) and reads successfully.
        t(() -> {
            try {
                VirtualZipFile retry = new VirtualZipFile(holder, "text/plain",
                    zipPath.getAbsolutePath() + "$top.txt", "top.txt");
                ZipFile zf = holder.getZipFile();
                Field raf = ZipFile.class.getDeclaredField("archive");
                raf.setAccessible(true);
                RandomAccessFile r = (RandomAccessFile) raf.get(zf);
                if (r != null) { r.close(); }
                retry.toByteArray();
            } catch (Throwable ignored) { }
        });
        holder.close();

        // ---- FileUtil ----
        t(() -> FileUtil.readFile(child));
        t(() -> FileUtil.readFile(new File("no-such-file-xyz.txt")));   // FNF catch arm
        t(() -> FileUtil.readLine(child.getPath(), 1));
        t(() -> FileUtil.readLine(child.getPath(), 2));
        t(() -> FileUtil.readLine(child.getPath(), 99));
        t(() -> FileUtil.readLine("no-such-file-xyz.txt", 1));
        t(() -> FileUtil.readBytes(child.getPath(), 1));
        t(() -> FileUtil.readBytes(child.getPath(), 2));
        t(() -> FileUtil.readBytes("no-such-file-xyz.txt", 1));
        t(() -> FileUtil.writeFile("io-out.txt", "written"));
        t(() -> FileUtil.writeBinaryFile("io-out.bin", new byte[]{1, 2, 3}));
        t(() -> FileUtil.writeBinaryFile(new File("io-out2.bin"),
            new ByteArrayInputStream("stream-data".getBytes(StandardCharsets.UTF_8))));
        t(() -> FileUtil.createTempFile(new ByteArrayInputStream(new byte[]{9})));
        t(() -> FileUtil.getCanonicalPath(child.getPath()));
        t(() -> FileUtil.getCanonicalPath(child));
        t(() -> FileUtil.getCanonicalFile(child));
        t(() -> FileUtil.getCanonicalPath(new BadCanonicalFile(child.getPath()))); // catch arm
        t(() -> FileUtil.getCanonicalFile(new BadCanonicalFile(child.getPath()))); // catch arm
        t(() -> FileUtil.openFile(child.getPath()));
        t(() -> FileUtil.openFile(child.getPath(), true));
        t(() -> FileUtil.openFile(dir, "child.txt"));
        t(() -> FileUtil.openStream(child).close());
        t(() -> FileUtil.openStream(child.getPath()).close());
        t(() -> FileUtil.isSubdirectoryOf(child, Arrays.asList(dir)));
        t(() -> FileUtil.isSubdirectoryOf(dir.getPath(),
            new flex2.compiler.io.VirtualFile[]{lfDir}));
        t(() -> FileUtil.getExceptionMessage(new IOException("m")));
        t(() -> FileUtil.getExceptionMessage(new RuntimeException((String) null), false));
        t(() -> FileUtil.getExceptionMessage(new RuntimeException((String) null), true));
        t(() -> FileUtil.getExceptionMessage(new RuntimeException((String) null)));

        // BOMInputStream via openStream(InputStream): non-BOM prefix bytes are
        // replayed, then the delegate stream takes over.
        t(() -> {
            InputStream in = FileUtil.openStream(
                new ByteArrayInputStream("streamABC".getBytes(StandardCharsets.UTF_8)));
            in.read();                                  // bom replay (single)
            byte[] buf = new byte[16];
            in.read(buf, 0, 2);                         // bom replay (bulk, partial)
            in.read(buf, 0, 16);                        // delegate read
            in.read();                                  // delegate single / EOF
            try { in.skip(1); } catch (UnsupportedOperationException expected) { }
            try { in.mark(1); } catch (UnsupportedOperationException expected) { }
            try { in.reset(); } catch (UnsupportedOperationException expected) { }
            in.markSupported();
            in.available();
            in.close();
        });
        t(() -> {                                       // UTF-8 BOM passthrough arm
            InputStream in = FileUtil.openStream(bomFile.getAbsolutePath());
            byte[] buf = new byte[16];
            while (in.read(buf) != -1) { }
            in.close();
        });
        t(() -> {                                       // tiny stream (<3 bytes) read arm
            InputStream in = FileUtil.openStream(new ByteArrayInputStream(new byte[]{65}));
            in.read(new byte[4], 0, 4);
            in.close();
        });
        // FileUtil utility-class constructor
        t(() -> {
            java.lang.reflect.Constructor<FileUtil> c =
                FileUtil.class.getDeclaredConstructor();
            c.setAccessible(true);
            c.newInstance();
        });

        // LocalFilePathResolver.resolve tail (line 78 in seed list)
        t(() -> {
            flex2.compiler.common.LocalFilePathResolver r =
                flex2.compiler.common.LocalFilePathResolver.getSingleton();
            r.resolve(child.getAbsolutePath());       // exists+absolute+traced arm
            r.resolve("relative/nope.txt");           // relative arm
        });

        System.out.println("IoResProbe done");
    }
}
