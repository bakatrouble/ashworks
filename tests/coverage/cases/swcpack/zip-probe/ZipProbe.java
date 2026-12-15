import flex2.compiler.swc.zip.*;
import java.io.*;
import java.util.zip.CRC32;

/** Direct exercise of the SWC zip writer/entry/extra-field API under JaCoCo. */
public class ZipProbe {
    private static java.util.zip.ZipEntry plainEntry() {
        java.util.zip.ZipEntry e = new java.util.zip.ZipEntry("plain.txt");
        e.setMethod(java.util.zip.ZipEntry.DEFLATED);
        return e;
    }

    public static void main(String[] args) throws Exception {
        AsiExtraField aef = new AsiExtraField();
        aef.setMode(0100644);
        aef.setUserId(1000);
        aef.setGroupId(1000);
        aef.setDirectory(false);
        aef.getHeaderId();
        aef.getLocalFileDataLength();
        aef.getCentralDirectoryLength();
        byte[] loc = aef.getLocalFileDataData();
        byte[] cen = aef.getCentralDirectoryData();
        aef.getMode(); aef.getUserId(); aef.getGroupId();
        aef.isLink(); aef.isDirectory();
        aef.parseFromLocalFileData(loc, 0, loc.length);
        aef.setLinkedFile("target.txt");
        aef.getLinkedFile(); aef.isLink();
        aef.getLocalFileDataData(); aef.getCentralDirectoryData();
        aef.setDirectory(true); aef.isDirectory();
        aef.setMode(0120755);

        UnrecognizedExtraField uef = new UnrecognizedExtraField();
        uef.setHeaderId(new ZipShort(0x9999));
        uef.setLocalFileDataData(new byte[]{1, 2, 3});
        uef.setCentralDirectoryData(new byte[]{4, 5});
        uef.getHeaderId(); uef.getLocalFileDataLength(); uef.getCentralDirectoryLength();
        uef.getLocalFileDataData(); uef.getCentralDirectoryData();
        uef.parseFromLocalFileData(new byte[]{7, 8}, 0, 2);

        ZipExtraField[] fields = {aef, uef};
        byte[] mergedLoc = ExtraFieldUtils.mergeLocalFileDataData(fields);
        byte[] mergedCen = ExtraFieldUtils.mergeCentralDirectoryData(fields);
        ZipExtraField[] parsed = ExtraFieldUtils.parse(mergedLoc);
        for (ZipExtraField f : parsed) {
            f.getHeaderId(); f.getLocalFileDataLength(); f.getCentralDirectoryLength();
        }
        ExtraFieldUtils.createExtraField(new ZipShort(0x5455));

        ZipLong zl = new ZipLong(123456L);
        zl.getBytes(); zl.getValue(); zl.hashCode(); zl.equals(new ZipLong(123456L));
        new ZipLong(new byte[]{1, 2, 3, 4});
        new ZipLong(new byte[]{0, 1, 2, 3, 4}, 1);
        new ZipShort(42).getBytes(); new ZipShort(new byte[]{1, 2}).getValue();

        ZipEntry ze = new ZipEntry("dir/file.txt");
        ze.setMethod(ZipEntry.DEFLATED);
        ze.setUnixMode(0100755); ze.getUnixMode(); ze.getPlatform();
        ze.setInternalAttributes(1); ze.getInternalAttributes();
        ze.setExternalAttributes(2L); ze.getExternalAttributes();
        ze.addExtraField(aef);
        ze.getExtraFields();
        ze.setExtra(ze.getLocalFileDataExtra());
        ze.getCentralDirectoryExtra(); ze.getLocalFileDataExtra();
        ze.removeExtraField(aef.getHeaderId());
        ze.isDirectory(); ze.getName();
        ze.setComprSize(10); ze.getCompressedSize();
        ze.clone(); new ZipEntry(ze);
        new ZipEntry(plainEntry());

        File file = new File("probe-stored.zip");
        ZipOutputStream zos = new ZipOutputStream(file);
        zos.setEncoding("UTF-8"); zos.setComment("probe"); zos.setLevel(9);
        zos.setMethod(ZipOutputStream.DEFLATED);
        zos.putNextEntry(new ZipEntry("deflated.txt"));
        zos.write("hello deflated world".getBytes("UTF-8"));
        zos.write('!');
        zos.closeEntry();
        zos.setMethod(ZipOutputStream.STORED);
        byte[] data = "stored data".getBytes("UTF-8");
        CRC32 crc = new CRC32(); crc.update(data);
        ZipEntry stored = new ZipEntry("stored.txt");
        stored.setMethod(ZipEntry.STORED);
        stored.setSize(data.length); stored.setCompressedSize(data.length);
        stored.setCrc(crc.getValue());
        zos.putNextEntry(stored);
        zos.write(data, 0, data.length);
        zos.closeEntry();
        zos.finish(); zos.close();

        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        ZipOutputStream zos2 = new ZipOutputStream(bos);
        zos2.putNextEntry(new ZipEntry("a.txt"));
        zos2.write("x".getBytes("UTF-8"));
        zos2.closeEntry();
        zos2.close();

        ZipFile zf = new ZipFile(file);
        zf.getEncoding();
        java.util.Enumeration<ZipEntry> en = zf.getEntries();
        while (en.hasMoreElements()) {
            ZipEntry e = en.nextElement();
            e.getName();
            InputStream in = zf.getInputStream(e);
            while (in.read() != -1) { }
            in.close();
        }
        zf.getEntry("stored.txt");
        zf.close();
        System.out.println("zip probe done, bytes=" + bos.size());
    }
}
