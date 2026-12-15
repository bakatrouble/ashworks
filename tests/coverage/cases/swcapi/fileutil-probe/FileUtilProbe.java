import flex2.compiler.io.FileUtil;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import java.io.*;
import java.util.*;

/** Direct exercise of flex2.compiler.io.FileUtil static paths. */
public class FileUtilProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        final File dir = new File("fileutil-probe/nested");
        dir.mkdirs();
        final File text = new File(dir, "text.txt");
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(text), "UTF-8"));
        pw.println("alpha"); pw.println("beta"); pw.println("gamma"); pw.close();
        final File bom = new File("fileutil-probe/bom.txt");
        FileOutputStream fos = new FileOutputStream(bom);
        fos.write(new byte[]{ (byte)0xef, (byte)0xbb, (byte)0xbf });
        fos.write("utf8-bom".getBytes("UTF-8")); fos.close();

        call("open-paths", () -> {
            FileUtil.openFile("fileutil-probe/plain.txt");
            FileUtil.openFile("fileutil-probe/made.txt", true);
            FileUtil.openFile(new File("fileutil-probe"), "nested/text.txt");
        });

        call("streams", () -> {
            FileUtil.openStream(text).close();
            FileUtil.openStream(text.getAbsolutePath()).close();
            FileUtil.openStream(new ByteArrayInputStream(new byte[]{(byte)0xef, (byte)0xbb, (byte)0xbf, 65})).close();
            FileUtil.openStream(new ByteArrayInputStream("plain".getBytes("UTF-8"))).close();
        });

        call("read", () -> {
            FileUtil.readFile(text).length();
            FileUtil.readFile(new File("fileutil-probe/does-not-exist"));
            FileUtil.readLine(text.getAbsolutePath(), 2);
            FileUtil.readLine(text.getAbsolutePath(), 99);
            FileUtil.readBytes(text.getAbsolutePath(), 1);
        });

        call("canonical", () -> {
            FileUtil.getCanonicalPath("fileutil-probe/../fileutil-probe");
            FileUtil.getCanonicalPath(text);
            FileUtil.getCanonicalFile(text).getName();
        });

        call("write", () -> {
            FileUtil.writeFile("fileutil-probe/written.txt", "hello\n");
            FileUtil.writeBinaryFile("fileutil-probe/bin.dat", new byte[]{1, 2, 3});
            FileUtil.writeBinaryFile(new File("fileutil-probe/bin2.dat"),
                                     new ByteArrayInputStream(new byte[]{4, 5, 6}));
            FileUtil.streamOutput(new ByteArrayInputStream(new byte[]{7}), new ByteArrayOutputStream());
            FileUtil.createTempFile(new ByteArrayInputStream(new byte[]{8})).delete();
        });

        call("subdirectory", () -> {
            FileUtil.isSubdirectoryOf(text, Arrays.asList(new File("fileutil-probe")));
            FileUtil.isSubdirectoryOf("fileutil-probe", new VirtualFile[]{new LocalFile(dir)});
            FileUtil.isSubdirectoryOf("elsewhere", new VirtualFile[]{new LocalFile(dir)});
        });

        call("exception-message", () -> {
            FileUtil.getExceptionMessage(new IOException("plain"));
            FileUtil.getExceptionMessage(new RuntimeException());
            FileUtil.getExceptionMessage(new RuntimeException(), false);
            FileUtil.getExceptionMessage(new IOException("with stack"), true);
        });

        System.out.println("file util probe done");
    }
}
