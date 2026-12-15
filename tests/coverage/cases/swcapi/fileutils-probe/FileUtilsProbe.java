import flash.util.FileUtils;
import java.io.*;
import java.net.URL;
import java.util.*;

/** Direct exercise of flash.util.FileUtils static paths. */
public class FileUtilsProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static File write(File f, String text) throws IOException {
        f.getParentFile().mkdirs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(f), "UTF-8"));
        pw.print(text); pw.close();
        return f;
    }

    public static void main(String[] args) throws Exception {
        final File dir = new File("fileutils-probe/nested");
        dir.mkdirs();
        final File text = write(new File(dir, "text.txt"), "alpha\nbeta\n");
        final File utf8 = new File("fileutils-probe/utf8.txt");
        FileOutputStream f8 = new FileOutputStream(utf8);
        f8.write(new byte[]{(byte)0xef, (byte)0xbb, (byte)0xbf});
        f8.write("utf8".getBytes("UTF-8")); f8.close();
        final File utf16 = new File("fileutils-probe/utf16.txt");
        FileOutputStream f16 = new FileOutputStream(utf16);
        f16.write(new byte[]{(byte)0xff, (byte)0xfe});
        f16.write("utf16".getBytes("UTF-16LE")); f16.close();

        call("paths", () -> {
            FileUtils.canonicalPath("fileutils-probe/../fileutils-probe");
            FileUtils.canonicalPath(dir);
            FileUtils.canonicalFile(dir);
            FileUtils.getTheRealPathBecauseCanonicalizeDoesNotFixCase(dir);
            FileUtils.getAbsoluteFile(dir);
            FileUtils.getCanonicalFile(dir);
            FileUtils.getParentFile(text);
            FileUtils.addPathComponents("a/b", "c.txt", '/');
            FileUtils.addPathComponents("a/b/", "../c.txt", '/');
            URL url = FileUtils.toURL(text);
            url.toString();
        });

        call("predicates", () -> {
            FileUtils.isAbsolute(dir);
            FileUtils.exists(text);
            FileUtils.exists(new File("fileutils-probe/missing.txt"));
            FileUtils.isFile(text);
            FileUtils.isDirectory(dir);
            int all = FileUtils.listFiles(dir).length;
            int txt = FileUtils.listFiles(dir, new FilenameFilter() {
                public boolean accept(File d, String n) { return n.endsWith(".txt"); }
            }).length;
            System.out.println("listed " + all + "/" + txt);
        });

        call("read", () -> {
            FileUtils.readFile(text, "UTF-8").length();
            FileUtils.readFile(text.getAbsolutePath(), "UTF-8").length();
        });

        call("bom", () -> {
            FileInputStream a = new FileInputStream(utf8);
            FileUtils.consumeBOM(a, "UTF-8"); a.close();
            FileInputStream b = new FileInputStream(utf16);
            FileUtils.consumeBOM(b, "UTF-16", false); b.close();
            FileInputStream c = new FileInputStream(utf16);
            FileUtils.consumeBOM(c, "UTF-16", true); c.close();
            FileInputStream d = new FileInputStream(text);
            FileUtils.consumeBOM(d, "UTF-8", false); d.close();
            FileInputStream e = new FileInputStream(text);
            FileUtils.consumeBOM(e, null, false); e.close();
        });

        call("byte-arrays", () -> {
            int all = FileUtils.toByteArray(new FileInputStream(text)).length;
            int head = FileUtils.toByteArray(new FileInputStream(text), 3).length;
            int big = FileUtils.toByteArray(new ByteArrayInputStream(new byte[4096]), 4096).length;
            System.out.println("bytes " + all + "/" + head + "/" + big);
        });

        call("write-class", () -> FileUtils.writeClassToFile("fileutils-probe/classes", "a.b", "Generated", "class Generated {}"));

        call("rename-missing", () -> FileUtils.renameFile(new File("fileutils-probe/no-source.txt"), new File("fileutils-probe/no-target.txt")));

        call("rename-existing-target", () -> {
            File from = write(new File("fileutils-probe/rename-from.txt"), "from");
            File to = write(new File("fileutils-probe/rename-to.txt"), "to");
            boolean ok = FileUtils.renameFile(from, to);
            System.out.println("rename-existing-target ok=" + ok);
        });

        call("rename-plain", () -> {
            File from = write(new File("fileutils-probe/rename2-from.txt"), "from2");
            File to = new File("fileutils-probe/rename2-to.txt");
            boolean ok = FileUtils.renameFile(from, to);
            System.out.println("rename-plain ok=" + ok);
        });

        call("rename-cross-device-copy", () -> {
            File from = write(new File("fileutils-probe/cross-from.txt"), "cross-device-payload");
            File to = new File("/tmp/opencode/swcapi-rename-" + System.currentTimeMillis() + ".txt");
            boolean ok = FileUtils.renameFile(from, to);
            System.out.println("rename-cross-device ok=" + ok);
            to.delete();
        });

        call("rename-to-directory", () -> {
            File from = write(new File("fileutils-probe/dir-from.txt"), "dir");
            boolean ok = FileUtils.renameFile(from, dir);
            System.out.println("rename-to-directory ok=" + ok);
        });

        System.out.println("file utils probe done");
    }
}
