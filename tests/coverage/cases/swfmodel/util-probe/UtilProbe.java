import flash.util.Base64;
import flash.util.ExceptionUtil;
import flash.util.FileUtils;
import flash.util.StringUtils;
import java.io.*;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;

/** Exercise the flash.util helper classes under JaCoCo. */
public class UtilProbe {
    interface Op { void run() throws Exception; }
    static void safe(Op op) { try { op.run(); } catch (Throwable ignored) { } }

    static class Wrapped extends RuntimeException {
        Throwable cause;
        Wrapped(Throwable c) { cause = c; }
        public Throwable getRootCause() { return cause; }
    }

    static void write(File f, byte[] b) throws IOException {
        f.getParentFile().mkdirs();
        try (OutputStream o = new FileOutputStream(f)) { o.write(b); }
    }

    public static void main(String[] args) throws Exception {
        // Reachable no-arg constructors and the Base64 synthetic accessor.
        new ExceptionUtil(); new StringUtils(); new Base64();
        safe(() -> {
            java.lang.reflect.Method acc = Base64.class.getDeclaredMethod("access$100");
            acc.setAccessible(true);
            acc.invoke(null);
        });

        File dir = new File("util-work");
        dir.mkdirs();
        File plain = new File(dir, "plain.txt");
        write(plain, "hello world\n".getBytes(StandardCharsets.UTF_8));
        File utf8 = new File(dir, "utf8.txt");
        write(utf8, new byte[]{(byte) 0xEF, (byte) 0xBB, (byte) 0xBF, 'O', 'K'});
        File utf16 = new File(dir, "utf16.txt");
        write(utf16, new byte[]{(byte) 0xFF, (byte) 0xFE, 'A', 0, 'B', 0});
        File target = new File(dir, "target.txt");

        // FileUtils: canonical/paths/existence/streams/rename/class output.
        FileUtils.canonicalPath((String) null);
        FileUtils.canonicalPath("util-work/plain.txt");
        FileUtils.canonicalPath(plain);
        FileUtils.canonicalFile(plain);
        FileUtils.getTheRealPathBecauseCanonicalizeDoesNotFixCase(plain);
        FileUtils.getTheRealPathBecauseCanonicalizeDoesNotFixCase(new File("nope.txt"));
        FileUtils.readFile(plain, "UTF-8");
        FileUtils.readFile("util-work/utf8.txt", null);
        FileUtils.getAbsoluteFile(null);
        FileUtils.getAbsoluteFile(plain);
        FileUtils.getCanonicalFile(plain);
        FileUtils.getParentFile(plain);
        FileUtils.getParentFile(new File("root"));
        FileUtils.listFiles(dir);
        FileUtils.listFiles(dir, (d, n) -> n.endsWith(".txt"));
        FileUtils.listFiles(new File("no-such-dir"));
        FileUtils.toURL(plain);
        FileUtils.toURL(dir);
        FileUtils.addPathComponents("/a//", "//b", '/');
        FileUtils.addPathComponents(null, null, '/');
        FileUtils.toByteArray(new ByteArrayInputStream(new byte[]{1, 2, 3}));
        FileUtils.toByteArray(new ByteArrayInputStream(new byte[]{1, 2, 3}), 2);
        safe(() -> FileUtils.toByteArray(new InputStream() {
            public int read() throws IOException { throw new IOException("boom"); }
            public int read(byte[] b, int off, int len) throws IOException { throw new IOException("boom"); }
            public void close() throws IOException { throw new IOException("close"); }
        }));
        FileUtils.isAbsolute(plain); FileUtils.exists(plain);
        FileUtils.isFile(plain); FileUtils.isDirectory(dir);
        safe(() -> FileUtils.writeClassToFile("util-work/gen", "a.b", "Gen", "class Gen {}"));
        write(target, "old".getBytes(StandardCharsets.UTF_8));
        FileUtils.renameFile(plain, target);
        FileUtils.renameFile(new File("missing.txt"), target);

        // consumeBOM: UTF-8, UTF-16 (both alwaysConsume settings), no BOM/default encoding.
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf8), "UTF-8"));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf16), "UTF-8"));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf16), "UTF-8", true));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf16), "UTF-8", false));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(plain), "ISO-8859-1"));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(plain), ""));
        System.setProperty("flex.platform.CLR", "true");
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf8), "UTF-8"));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf16), "UTF-8", false));
        safe(() -> FileUtils.consumeBOM(new FileInputStream(utf16), "UTF-8", true));
        System.clearProperty("flex.platform.CLR");

        // StringUtils: split, escape, wildcard, whitespace and hex helpers.
        StringUtils.split("a,b,,c", ",");
        StringUtils.split("a,b,c,d", ",", 2);
        StringUtils.replaceFirst("abcabc", "b", "X");
        StringUtils.splitPath("/a:/b;/c");
        StringUtils.concat(new String[]{"a"}, new String[]{"b", "c"});
        StringUtils.replaceAll("a1b2", "[0-9]", "#");
        StringUtils.substitute("a-b-c", "-", "+");
        StringUtils.substitute("abc", "x", "y");
        StringUtils.substitute("abc", null, "y");
        StringUtils.substitute("abc", "", "y");
        StringUtils.substitute("abc", "b", null);
        StringUtils.findNthUnescaped('|', 2, "a|b\\|c|d");
        StringUtils.findNextUnescaped('|', 5, "a|b\\|c|d");
        StringUtils.findNextUnescaped('|', 99, "abc");
        StringUtils.cleanupEscapedChar('|', "a\\|b\\|c");
        StringUtils.cleanupEscapedCharForXML('"', "a\\\"b\\\"c");
        StringUtils.cleanupEscapedChar('|', null);
        StringUtils.findClosingToken('(', ')', "a(b(c)d)e", 1);
        StringUtils.findClosingToken('(', ')', "a(\\)b)", 1);
        StringUtils.findClosingToken('[', ']', "no closing", 0);
        StringUtils.findMatchWithWildcard("hello.txt", "*.txt");
        StringUtils.findMatchWithWildcard("aXb", "a?b");
        StringUtils.findMatchWithWildcard("abc", "abcd");
        StringUtils.findMatchWithWildcard("", "*");
        StringUtils.findMatchWithWildcard((String) null, "*");
        StringUtils.findMatchWithWildcard("abc".toCharArray(), new char[0]);
        StringUtils.countLines("a\nb\nc\n");
        StringUtils.entitizeHtml("<a>b&c");
        StringUtils.entitizeHtml(null);
        StringUtils.formatHtml("a\nb\n");
        StringUtils.formatString("a\"\\\b\t\f\r\n\u0001z");
        StringUtils.formatString("\\u0041 and plain");
        safe(() -> StringUtils.unformatString("\\u0041-\\u00zz\\q"));
        StringUtils.unformatString("\\u0041-\\u0043\\q\\u");
        StringUtils.collapseWhitespace("  a \t\n b  ", ' ');
        StringUtils.isEnumerationToken("a, b ,c", "b", ",");

        // ExceptionUtil: wrappers and stack helpers.
        Throwable root = new IllegalArgumentException("root");
        Wrapped wrapped = new Wrapped(root);
        ExceptionUtil.wrappedException(new InvocationTargetException(root));
        ExceptionUtil.wrappedException(wrapped);
        ExceptionUtil.wrappedException(root);
        ExceptionUtil.baseException(wrapped);
        ExceptionUtil.toString(root);
        ExceptionUtil.getStackTraceUpTo(root, "flash.util");
        Throwable inUtil = new IllegalArgumentException("in-util");
        inUtil.setStackTrace(new StackTraceElement[]{
                new StackTraceElement("UtilProbe", "main", "UtilProbe.java", 1),
                new StackTraceElement("flash.util.Foo", "bar", "Foo.java", 2)});
        ExceptionUtil.getStackTraceUpTo(inUtil, "flash.util");
        ExceptionUtil.getStackTraceLines(root, 2);
        ExceptionUtil.getCallAt(root, 0);
        ExceptionUtil.getCallAt(root, 100);
        ExceptionUtil.exceptionToString(wrapped);
        safe(() -> {
            Method stack = ExceptionUtil.class.getDeclaredMethod(
                    "printExceptionStack", Throwable.class, PrintWriter.class, int.class);
            stack.setAccessible(true);
            stack.invoke(null, wrapped, new PrintWriter(new StringWriter()), 1);
        });

        // Base64: all encoder/decoder arms.
        Base64.Encoder enc = new Base64.Encoder(64);
        byte[] three = new byte[]{1, 2, 3};
        enc.encode(three); enc.encode(three, 1, 1);
        String e1 = enc.drain();
        enc.encode(new byte[0]);
        enc.flush();
        Base64.Encoder wrappedEnc = new Base64.Encoder(64, 4);
        wrappedEnc.encode(new byte[]{9, 8, 7, 6, 5});
        String e2 = wrappedEnc.flush();
        Base64.Encoder noWrap = new Base64.Encoder(64, -1);
        noWrap.encode(new byte[]{1}); noWrap.flush();
        noWrap.encode(new byte[]{1, 2}); noWrap.flush();

        Base64.Decoder dec = new Base64.Decoder();
        dec.decode(e1); dec.drain();
        dec.decode(e2); dec.flush();
        Base64.Decoder padded = new Base64.Decoder();
        padded.decode("QUJD"); padded.flush();       // 3 bytes
        padded.reset(); padded.decode("QUI=");      // padding at work[2]
        padded.reset(); padded.decode("QQ==");      // padding at work[1]
        padded.reset(); padded.decode("QUJD???QQ==");
        padded.reset(); padded.decode("QUJD");
        // A trailing partial block makes Decoder.flush() throw IllegalStateException.
        safe(() -> { Base64.Decoder bad = new Base64.Decoder(); bad.decode("QQ"); bad.flush(); });
        Base64.Decoder grow = new Base64.Decoder();
        StringBuilder big = new StringBuilder();
        for (int i = 0; i < 200; i++) big.append("QUJD");
        grow.decode(big.toString()); grow.flush();

        StringUtils.hexDump(new byte[]{0, 15, 16, 'A', (byte) 0xFF});
        StringUtils.hexDump(new byte[0]);
        System.out.println("UtilProbe done: e1=" + e1.length() + " e2=" + e2.length());
    }
}
