import macromedia.asc.parser.InputBuffer;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;

/** Drive ASC InputBuffer's decoding, character-class, escape and line helpers. */
public class InputBufferProbe {
    static class FailStream extends InputStream {
        public int available() { return 8; }
        public int read() throws IOException { throw new IOException("boom"); }
        public int read(byte[] b, int off, int len) throws IOException { throw new IOException("boom"); }
    }

    static class EmptySubclass extends InputBuffer {
        EmptySubclass() { super(); }
    }

    static void markAll(InputBuffer ib, String text) {
        ib.nextchar();
        ib.textMark();
        for (int i = 1; i < text.length(); i++) {
            ib.nextchar();
        }
    }

    public static void main(String[] args) throws Exception {
        // createBuffer through the InputStream constructor
        new InputBuffer(new ByteArrayInputStream(new byte[0]), "UTF8", "empty");
        byte[] utf8bom = new byte[] {(byte) 0xef, (byte) 0xbb, (byte) 0xbf, 'a', 'b', 'c'};
        new InputBuffer(new ByteArrayInputStream(utf8bom), null, "utf8bom");
        byte[] utf16le = new byte[] {(byte) 0xff, (byte) 0xfe, 0, 'A', 0, 'B'};
        new InputBuffer(new ByteArrayInputStream(utf16le), "UTF8", "utf16le");
        byte[] utf16be = new byte[] {(byte) 0xfe, (byte) 0xff, 0, 'A', 0, 'B'};
        new InputBuffer(new ByteArrayInputStream(utf16be), "UTF8", "utf16be");
        new InputBuffer(new ByteArrayInputStream("abc".getBytes("UTF8")), null, "noencoding");
        new InputBuffer(new ByteArrayInputStream("abc".getBytes("UTF8")), "bad charset!", "badcharset");
        new InputBuffer(new FailStream(), "UTF8", "ioerror");

        new InputBuffer("", "empty-string");
        new InputBuffer("abc", "fragment", 10, 5);
        new EmptySubclass();

        // javaTypeOfToCharacterClass: every Unicode category that occurs in the BMP
        for (int cp = 0; cp < 65536; cp++) {
            char c = (char) cp;
            InputBuffer ib = new InputBuffer(String.valueOf(c), "one");
            ib.nextcharClass(c, false);
        }

        // unicode escape branch of nextcharClass
        InputBuffer esc = new InputBuffer("\\u0041rest", "esc");
        esc.nextchar();
        esc.nextcharClass('\\', true);
        InputBuffer escBad = new InputBuffer("\\uZZZZrest", "escBad");
        escBad.nextchar();
        escBad.nextcharClass('\\', false);
        InputBuffer escPartial = new InputBuffer("\\u00G1rest", "escPartial");
        escPartial.nextchar();
        escPartial.nextcharClass('\\', true);

        // escapeString: quoted, newline, tab, backspace, formfeed, vertical tab,
        // hex (valid/invalid), unicode (valid/invalid), escaped backslash, unknown escape
        String es = "a\\'b\\\"c\\r\\nd\\ne\\tf\\rg\\bh\\fi\\vj\\x41k\\xZZl\\u0041m\\uZZZZn\\\\o\\qp";
        InputBuffer ib = new InputBuffer(es, "escapes");
        System.out.println(ib.source());
        markAll(ib, es);
        System.out.println(ib.copyReplaceStringEscapes(true));
        System.out.println(ib.copyReplaceStringEscapes(false));

        String plain = "no escapes here";
        InputBuffer ibp = new InputBuffer(plain, "plain");
        markAll(ibp, plain);
        System.out.println(ibp.copyReplaceStringEscapes(true));

        // escapeUnicode: valid, invalid and partially valid unicode escapes
        String us = "XX\\u0041YY\\uZZZZZZ\\u00G1END";
        InputBuffer ibu = new InputBuffer(us, "unicode");
        System.out.println(ibu.substringReplaceUnicodeEscapes(0, us.length()));
        System.out.println(ibu.substringReplaceUnicodeEscapes(2, 8));
        System.out.println(ibu.substringReplaceUnicodeEscapes(9, 15));
        System.out.println(ibu.substringReplaceUnicodeEscapes(0, 1));
        System.out.println(ibu.substringReplaceUnicodeEscapes(3, 3));
        markAll(ibu, us);
        System.out.println(ibu.copyReplaceUnicodeEscapes(true));
        System.out.println(ibu.copyReplaceUnicodeEscapes(false));

        // line/position helpers
        InputBuffer lines = new InputBuffer("one\r\ntwo\nthree\n", "lines");
        lines.getLnNum(0); lines.getLnNum(5); lines.getLnNum(20);
        lines.getLineStartPos(0); lines.getLineStartPos(5);
        lines.getColPos(6); lines.getLineText(6);
        lines.positionOfNext(); lines.positionOfMark(); lines.markLength();
        lines.retract(); lines.textPos(); lines.clearUnusedBuffers();
        System.out.println(InputBuffer.getLinePointer(0) + InputBuffer.getLinePointer(1)
            + InputBuffer.getLinePointer(3) + InputBuffer.getLinePointer(8));
    }
}
