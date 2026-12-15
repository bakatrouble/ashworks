import flex2.compiler.swc.zip.ZipEntry;
import flex2.compiler.swc.zip.ZipOutputStream;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Method;
import java.util.Calendar;
import java.util.GregorianCalendar;
import java.util.zip.CRC32;

/** Residual ZipOutputStream branches not entered by the basic compc export. */
public class ZipResidualProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static Object dosTime(String name, Class<?> type, Object value) throws Exception {
        Method m = ZipOutputStream.class.getDeclaredMethod("toDosTime", type);
        m.setAccessible(true);
        return m.invoke(null, value);
    }

    public static void main(String[] args) throws Exception {
        call("dos-time-old", () -> {
            Calendar old = new GregorianCalendar(1970, Calendar.JANUARY, 1);
            dosTime("calendar", Calendar.class, old);
            dosTime("millis", long.class, 0L);
            dosTime("date", java.util.Date.class, new java.util.Date(0L));
        });

        call("empty-finish-close", () -> {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            ZipOutputStream zos = new ZipOutputStream(out);
            zos.closeEntry();
            zos.finish();
            zos.close();
            zos.close();
        });

        call("deflate-and-level-change", () -> {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            ZipOutputStream zos = new ZipOutputStream(out);
            zos.setComment("residual");
            zos.setEncoding("UTF-8");
            zos.setLevel(1);
            zos.setMethod(ZipOutputStream.DEFLATED);
            ZipEntry e = new ZipEntry("a.txt");
            e.setTime(1200000000000L);
            zos.putNextEntry(e);
            zos.write(new byte[64], 0, 0);
            zos.write('x');
            zos.write(new byte[]{1, 2, 3}, 1, 2);
            zos.setLevel(9);
            ZipEntry second = new ZipEntry("b.txt");
            zos.putNextEntry(second);
            zos.write("second".getBytes("UTF-8"));
            zos.closeEntry();
            zos.finish();
        });

        call("stored-size-missing", () -> {
            ZipOutputStream zos = new ZipOutputStream(new ByteArrayOutputStream());
            ZipEntry e = new ZipEntry("stored.txt");
            e.setMethod(ZipOutputStream.STORED);
            e.setCrc(new CRC32().getValue());
            zos.putNextEntry(e);
        });

        call("stored-crc-missing", () -> {
            ZipOutputStream zos = new ZipOutputStream(new ByteArrayOutputStream());
            ZipEntry e = new ZipEntry("stored.txt");
            e.setMethod(ZipOutputStream.STORED);
            e.setSize(4);
            zos.putNextEntry(e);
        });

        call("stored-bad-crc", () -> {
            ZipOutputStream zos = new ZipOutputStream(new ByteArrayOutputStream());
            ZipEntry e = new ZipEntry("stored.txt");
            e.setMethod(ZipOutputStream.STORED);
            e.setSize(4);
            e.setCrc(1234L);
            zos.putNextEntry(e);
            zos.write("abcd".getBytes("UTF-8"));
            zos.closeEntry();
        });

        call("stored-valid-copies", () -> {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            ZipOutputStream zos = new ZipOutputStream(out);
            zos.setMethod(ZipOutputStream.STORED);
            byte[] data = "stored".getBytes("UTF-8");
            CRC32 crc = new CRC32(); crc.update(data);
            ZipEntry e = new ZipEntry("stored.txt");
            e.setSize(data.length); e.setCrc(crc.getValue()); e.setTime(1200000000000L);
            zos.putNextEntry(e);
            zos.write(data);
            zos.closeEntry();
            zos.setMethod(ZipOutputStream.DEFLATED);
            zos.putNextEntry(new ZipEntry("default-method.txt"));
            zos.write(data);
            zos.closeEntry();
            zos.close();
        });

        call("bad-encoding", () -> {
            ZipOutputStream zos = new ZipOutputStream(new ByteArrayOutputStream());
            zos.setEncoding("definitely-not-a-charset");
            zos.putNextEntry(new ZipEntry("encoded/ä.txt"));
        });

        call("write-bad-range", () -> {
            ZipOutputStream zos = new ZipOutputStream(new ByteArrayOutputStream());
            zos.putNextEntry(new ZipEntry("b.txt"));
            zos.write(new byte[]{1, 2}, 5, 1);
        });

        System.out.println("zip residual probe done");
    }
}
