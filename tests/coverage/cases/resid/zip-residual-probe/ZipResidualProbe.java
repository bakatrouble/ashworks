import flex2.compiler.swc.zip.AsiExtraField;
import flex2.compiler.swc.zip.ExtraFieldUtils;
import flex2.compiler.swc.zip.UnrecognizedExtraField;
import flex2.compiler.swc.zip.ZipEntry;
import flex2.compiler.swc.zip.ZipExtraField;
import flex2.compiler.swc.zip.ZipShort;
import java.lang.reflect.Method;
import java.util.zip.CRC32;

/** Residual swc zip paths: ZipEntry, AsiExtraField and ExtraFieldUtils. */
public class ZipResidualProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static void invoke(Object target, String name, Class<?> type, Object value) throws Exception {
        Method m = target.getClass().getDeclaredMethod(name, type);
        m.setAccessible(true);
        m.invoke(target, value);
    }

    public static void main(String[] args) throws Exception {
        call("zipentry-attributes", () -> {
            ZipEntry e = new ZipEntry("a.txt");
            e.setInternalAttributes(7); e.getInternalAttributes();
            e.setExternalAttributes(0x81A40000L); e.getExternalAttributes();
            e.setUnixMode(0644); e.getUnixMode(); e.getPlatform();
            invoke(e, "setPlatform", int.class, 0); e.getPlatform();
            invoke(e, "setName", String.class, "renamed.txt"); e.getName();
            e.isDirectory();
            e.setComment("c"); e.setMethod(java.util.zip.ZipEntry.DEFLATED);
            e.setTime(1200000000000L); e.setSize(12); e.setCrc(12345L);
            e.setComprSize(9); e.getCompressedSize();
        });

        call("zipentry-extra", () -> {
            AsiExtraField asi = new AsiExtraField();
            asi.setMode(0644); asi.setUserId(501); asi.setGroupId(20);
            asi.setLinkedFile("target.txt");
            ZipEntry e = new ZipEntry("e.txt");
            e.addExtraField(asi);
            ZipExtraField[] fields = e.getExtraFields();
            e.getLocalFileDataExtra(); e.getCentralDirectoryExtra();
            e.setExtraFields(fields);
            e.setExtra(new byte[0]);
            e.addExtraField(new UnrecognizedExtraField());
            e.removeExtraField(asi.getHeaderId());
        });

        call("zipentry-copy-clone", () -> {
            java.util.zip.ZipEntry jdk = new java.util.zip.ZipEntry("jdk.txt");
            jdk.setComment("c"); jdk.setMethod(java.util.zip.ZipEntry.STORED);
            jdk.setTime(1200000000000L); jdk.setSize(4); jdk.setCompressedSize(4);
            jdk.setCrc(12345L);
            jdk.setExtra(ExtraFieldUtils.mergeLocalFileDataData(
                new ZipExtraField[] { new AsiExtraField() }));
            ZipEntry a = new ZipEntry(jdk);
            ZipEntry b = new ZipEntry(a);
            b.clone();
            b.getName(); b.getInternalAttributes(); b.getExternalAttributes();
            b.getExtraFields();
        });

        call("asi-modes", () -> {
            AsiExtraField field = new AsiExtraField();
            field.getHeaderId(); field.getLocalFileDataLength();
            field.getCentralDirectoryLength();
            field.getMode(); field.getUserId(); field.getGroupId();
            field.isLink(); field.isDirectory();
            field.setDirectory(true); field.isDirectory();
            field.setLinkedFile("link"); field.isLink(); field.getLinkedFile();
            field.setDirectory(false); field.getMode();
            Method gm = AsiExtraField.class.getDeclaredMethod("getMode", int.class);
            gm.setAccessible(true);
            gm.invoke(field, 0777);
            field.getLocalFileDataData(); field.getCentralDirectoryData();
        });

        call("asi-parse-good", () -> {
            AsiExtraField src = new AsiExtraField();
            src.setMode(0644); src.setUserId(7); src.setGroupId(8);
            src.setLinkedFile("t");
            byte[] data = src.getLocalFileDataData();
            AsiExtraField parsed = new AsiExtraField();
            parsed.parseFromLocalFileData(data, 0, data.length);
            parsed.getLinkedFile(); parsed.getMode(); parsed.isDirectory();
        });

        call("asi-parse-empty-link", () -> {
            AsiExtraField parsed = new AsiExtraField();
            byte[] data = parsed.getLocalFileDataData();
            parsed.parseFromLocalFileData(data, 0, data.length);
            parsed.getLinkedFile(); parsed.isLink();
        });

        call("asi-parse-bad-crc", () -> {
            AsiExtraField parsed = new AsiExtraField();
            byte[] data = parsed.getLocalFileDataData();
            data[0] ^= 0x01;
            parsed.parseFromLocalFileData(data, 0, data.length);
        });

        call("extrafield-create-unknown", () -> {
            ZipExtraField f = ExtraFieldUtils.createExtraField(new ZipShort(0x9999));
            f.getHeaderId(); f.getLocalFileDataLength(); f.getCentralDirectoryLength();
        });

        call("extrafield-parse", () -> {
            AsiExtraField asi = new AsiExtraField();
            asi.setMode(0644);
            byte[] data = ExtraFieldUtils.mergeLocalFileDataData(new ZipExtraField[] { asi });
            ExtraFieldUtils.parse(data);
            ExtraFieldUtils.parse(new byte[0]);
        });

        call("extrafield-parse-bad-length", () -> {
            ExtraFieldUtils.parse(new byte[] { 0x75, 0x6e, 0x00, 0x20, 1, 2 });
        });

        call("extrafield-parse-trailing", () -> {
            ExtraFieldUtils.parse(new byte[] { 1, 2, 3 });
        });

        call("extrafield-merge-central", () -> {
            AsiExtraField asi = new AsiExtraField();
            asi.setMode(0755); asi.setLinkedFile("dst");
            UnrecognizedExtraField unknown = new UnrecognizedExtraField();
            unknown.setHeaderId(new ZipShort(0xCAFE));
            unknown.setLocalFileDataData(new byte[] { 9, 8, 7 });
            unknown.setCentralDirectoryData(new byte[] { 6, 5 });
            ZipExtraField[] fields = new ZipExtraField[] { asi, unknown };
            ExtraFieldUtils.mergeCentralDirectoryData(fields);
            ExtraFieldUtils.mergeLocalFileDataData(fields);
        });

        System.out.println("zip probe done");
    }
}
