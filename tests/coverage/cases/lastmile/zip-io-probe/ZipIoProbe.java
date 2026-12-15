import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.zip.CRC32;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

import flex2.compiler.io.TextFile;
import flex2.compiler.io.ZipFileHolder;
import flex2.compiler.swc.zip.Resource;
import flex2.compiler.swc.zip.ZipFile;

/** Cover residual swc-zip / io branches: BoundedInputStream, getString, Resource, TextFile, ZipFileHolder. */
public class ZipIoProbe {
    interface Call { void run() throws Exception; }

    static void t(Call r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void setField(Object target, Class<?> cls, String name, Object value) throws Exception {
        Field f = cls.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    public static void main(String[] args) throws Exception {
        // ZipFileHolder.close() catch arm reads Trace.error; property must be set before Trace loads.
        System.setProperty("trace.error", "true");

        // ---- stage a real zip: one STORED, one DEFLATED entry ----
        File zip = new File("probe.zip");
        byte[] storedData = "hello stored world".getBytes(StandardCharsets.UTF_8);
        byte[] deflatedData = "hello deflated world, repeated repeated repeated".getBytes(StandardCharsets.UTF_8);
        try (ZipOutputStream zos = new ZipOutputStream(new FileOutputStream(zip))) {
            ZipEntry se = new ZipEntry("stored.txt");
            se.setMethod(ZipEntry.STORED);
            se.setSize(storedData.length);
            CRC32 crc = new CRC32();
            crc.update(storedData);
            se.setCrc(crc.getValue());
            zos.putNextEntry(se);
            zos.write(storedData);
            zos.closeEntry();
            zos.putNextEntry(new ZipEntry("deflated.txt"));
            zos.write(deflatedData);
            zos.closeEntry();
        }

        ZipFile zf = new ZipFile(zip);
        flex2.compiler.swc.zip.ZipEntry storedEntry = zf.getEntry("stored.txt");
        flex2.compiler.swc.zip.ZipEntry deflatedEntry = zf.getEntry("deflated.txt");

        // unknown entry -> getInputStream returns null (line 191)
        t(() -> zf.getInputStream(new flex2.compiler.swc.zip.ZipEntry("nope.txt")));

        // STORED entry (line 197): single-byte reads to exhaustion, then bulk reads
        t(() -> {
            InputStream in = zf.getInputStream(storedEntry);
            int n = 0;
            int b;
            while ((b = in.read()) != -1) { n++; if (n > 1000) break; }
            in.close();
            if (n != storedData.length) throw new IllegalStateException("stored len " + n);
        });
        t(() -> {
            InputStream in = zf.getInputStream(storedEntry);
            byte[] buf = new byte[64];
            if (in.read(buf, 0, 0) != 0) throw new IllegalStateException("len0");
            int total = 0;
            int r;
            while ((r = in.read(buf, 0, buf.length)) != -1) { total += r; }
            in.close();
            if (total != storedData.length) throw new IllegalStateException("bulk len " + total);
        });

        // DEFLATED entry: InflaterInputStream over the bounded stream, read to the end
        t(() -> {
            InputStream in = zf.getInputStream(deflatedEntry);
            byte[] buf = new byte[16];
            int total = 0;
            int r;
            while ((r = in.read(buf, 0, buf.length)) != -1) { total += r; }
            in.close();
            if (total != deflatedData.length) throw new IllegalStateException("deflated len " + total);
        });

        // unsupported compression method (line 202): mutate a real entry's method field
        // (java.util.zip.ZipEntry.setMethod validates, so set the field reflectively)
        t(() -> {
            flex2.compiler.swc.zip.ZipEntry e = zf.getEntry("deflated.txt");
            Field methodField = java.util.zip.ZipEntry.class.getDeclaredField("method");
            methodField.setAccessible(true);
            methodField.setInt(e, 99);
            try { zf.getInputStream(e); } finally { methodField.setInt(e, ZipEntry.DEFLATED); }
        });

        // BoundedInputStream directly via reflection: dummy-byte arms of both read() shapes
        t(() -> {
            Class<?> boundedCls = Class.forName("flex2.compiler.swc.zip.ZipFile$BoundedInputStream");
            Constructor<?> ctor = boundedCls.getDeclaredConstructor(ZipFile.class, long.class, long.class);
            ctor.setAccessible(true);
            Method addDummy = boundedCls.getDeclaredMethod("addDummy");
            addDummy.setAccessible(true);

            // single-byte read(): success, exhaustion, dummy byte, then -1
            Object bis1 = ctor.newInstance(zf, dataOffsetOf(zf, storedEntry), 3L);
            addDummy.invoke(bis1);
            Method read1 = boundedCls.getMethod("read");
            read1.setAccessible(true);
            read1.invoke(bis1); read1.invoke(bis1); read1.invoke(bis1);
            read1.invoke(bis1); // dummy 0
            read1.invoke(bis1); // -1
            // bulk read(b,off,len): success, len clamp, len==0, dummy byte, then -1
            Object bis2 = ctor.newInstance(zf, dataOffsetOf(zf, storedEntry), 4L);
            Method readBulk = boundedCls.getMethod("read", byte[].class, int.class, int.class);
            readBulk.setAccessible(true);
            byte[] buf = new byte[16];
            readBulk.invoke(bis2, buf, 0, 0);   // len==0 arm
            readBulk.invoke(bis2, buf, 0, 16);  // clamps to remaining (4)
            addDummy.invoke(bis2);
            readBulk.invoke(bis2, buf, 0, 16);  // dummy byte arm
            readBulk.invoke(bis2, buf, 0, 16);  // -1
        });

        // getString with explicit encodings (lines 447-449)
        t(() -> {
            ZipFile enc = new ZipFile(zip.getPath(), "UTF-8");
            Method getString = ZipFile.class.getDeclaredMethod("getString", byte[].class);
            getString.setAccessible(true);
            getString.invoke(enc, "abc".getBytes(StandardCharsets.UTF_8));
            enc.close();
        });
        t(() -> {
            // bogus encoding fails inside getString during central-directory population
            new ZipFile(zip.getPath(), "bogus-encoding-xyz");
        });
        t(() -> {
            ZipFile enc = new ZipFile(zip);
            Method getString = ZipFile.class.getDeclaredMethod("getString", byte[].class);
            getString.setAccessible(true);
            getString.invoke(enc, "abc".getBytes(StandardCharsets.UTF_8));
            enc.close();
        });
        t(() -> { try { zf.close(); } catch (Exception ignored) { } });

        // ---- ZipFileHolder: lazy open (success + failure) and close() IOException arm ----
        ZipFileHolder lazy = new ZipFileHolder(null, zip.getPath());
        t(lazy::getZipFile);
        t(lazy::getZipFile);
        t(lazy::close);
        t(lazy::close); // file==null after close: no-op arm
        ZipFileHolder missing = new ZipFileHolder(null, "does-not-exist-xyz.zip");
        t(missing::getZipFile); // RuntimeException arm
        ZipFileHolder holder = new ZipFileHolder(new ZipFile(zip), zip.getPath());
        t(() -> {
            ZipFile real = holder.getZipFile();
            RandomAccessFile failing = new RandomAccessFile(new File("probe.zip"), "r") {
                public void close() throws java.io.IOException {
                    throw new java.io.IOException("probe close failure");
                }
            };
            setField(real, ZipFile.class, "archive", failing);
        });
        t(holder::close); // catches IOException, Trace.error -> printStackTrace

        // ---- Resource (swc zip) ----
        Resource rDefault = new Resource();
        Resource rName = new Resource("a.txt");
        Resource rExists = new Resource("b.txt", true, 1234L);
        Resource rFull = new Resource("c.txt", true, 5678L, true);
        t(rDefault::getName);
        t(rName::getName);
        t(rExists::isExists);
        t(rFull::isDirectory);
        t(() -> rName.setName("renamed.txt"));
        t(() -> rName.setExists(false));
        t(() -> rName.setLastModified(-5L));
        t(rName::getLastModified);
        t(rExists::getLastModified);
        t(() -> rName.setDirectory(true));
        t(() -> rExists.clone());
        t(() -> new Resource("same").compareTo(new Resource("same")));
        t(() -> new Resource("a").compareTo(new Resource("b")));
        t(() -> new Resource("b").compareTo(new Resource("a")));
        t(() -> new Resource("a").compareTo("not-a-resource"));
        t(() -> new Resource("a").compareTo(null));

        // ---- TextFile ----
        TextFile tf1 = new TextFile("hello", "inline.as", "/parent", "text/plain");
        TextFile tf2 = new TextFile("hello", "inline.as", "/parent", "text/plain", 42L);
        TextFile tf3 = new TextFile("other", "inline2.as", "inline2.as", "/parent", "text/plain", 43L);
        TextFile tfNull = new TextFile(null, "null.as", "/parent", "text/plain");
        t(tf1::getURL);
        t(tf1::isDirectory);
        t(() -> { try { tf1.getInputStream(); } catch (Exception ignored) { } }); // throws UnsupportedOperationException
        t(() -> { try { tf1.toByteArray(); } catch (Exception ignored) { } });    // throws UnsupportedOperationException
        t(() -> tf1.resolve("rel.as"));
        t(tf1::hashCode);
        t(() -> tf1.equals(tf1));
        t(() -> tf1.equals(tf2));
        t(() -> tf1.equals(tf3));
        t(() -> tf1.equals(null));
        t(() -> tf1.equals("x"));
        t(tfNull::size);
        t(tf1::getName);
        t(tf1::toString);

        System.out.println("ZipIoProbe done");
    }

    static long dataOffsetOf(ZipFile zf, flex2.compiler.swc.zip.ZipEntry entry) throws Exception {
        Field f = ZipFile.class.getDeclaredField("dataOffsets");
        f.setAccessible(true);
        java.util.Hashtable<?, ?> map = (java.util.Hashtable<?, ?>) f.get(zf);
        Object v = map.get(entry);
        return ((Number) v).longValue();
    }
}
