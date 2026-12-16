import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

import javax.imageio.ImageIO;

import flash.graphics.images.JPEGImage;

import flex2.compiler.Transcoder;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.media.DataTranscoder;
import flex2.compiler.media.JPEGTranscoder;
import flex2.compiler.media.LosslessImageTranscoder;
import flex2.compiler.media.PBJTranscoder;
import flex2.compiler.media.XMLTranscoder;

public class MrMediaProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    /** InMemoryFile whose stream factory is swapped per test. */
    static class StreamFile extends InMemoryFile {
        private InputStream stream;
        StreamFile(byte[] data, String name) {
            super(data, name, "application/octet-stream", 0L);
            this.stream = new ByteArrayInputStream(data);
        }
        void setStream(InputStream s) { this.stream = s; }
        public InputStream getInputStream() { return stream; }
    }

    static class CloseCountingStream extends FilterInputStream {
        private int closes = 0;
        CloseCountingStream(InputStream in) { super(in); }
        public void close() throws IOException {
            closes++;
            if (closes > 1) throw new RuntimeException("second close");
            super.close();
        }
    }

    static class CloseThrowsIoStream extends FilterInputStream {
        CloseThrowsIoStream(InputStream in) { super(in); }
        public void close() throws IOException { throw new IOException("close failed"); }
    }

    static class CloseThrowsRuntimeStream extends FilterInputStream {
        CloseThrowsRuntimeStream(InputStream in) { super(in); }
        public void close() throws IOException { throw new RuntimeException("close failed"); }
    }

    static byte[] makeImageBytes(String format) throws IOException {
        BufferedImage img = new BufferedImage(2, 2, BufferedImage.TYPE_INT_RGB);
        img.setRGB(0, 0, 0xFF0000);
        ByteArrayOutputStream baos = new ByteArrayOutputStream();
        ImageIO.write(img, format, baos);
        return baos.toByteArray();
    }

    public static void main(String[] args) throws Exception {
        // PBJTranscoder.isSupportedAttribute always false
        t(() -> new PBJTranscoder().isSupportedAttribute("source"));

        // JPEGImage.dispose IOException catch (synthetic ctor: no read/close before dispose)
        t(() -> {
            byte[] jpeg = makeImageBytesQuiet("jpeg");
            JPEGImage img = new JPEGImage(
                new CloseThrowsIoStream(new ByteArrayInputStream(jpeg)), jpeg.length);
            img.dispose();
        });

        // JPEGTranscoder: image reads fine, dispose close (#2) throws Runtime -> finally catch(Throwable)
        t(() -> {
            byte[] jpeg = makeImageBytesQuiet("jpeg");
            StreamFile f = new StreamFile(jpeg, "photo.jpg");
            f.setStream(new CloseCountingStream(new ByteArrayInputStream(jpeg)));
            try {
                new JPEGTranscoder().getImage(f, new HashMap<String, Object>());
            } catch (Throwable expected) { }
        });

        // LosslessImageTranscoder: compression + non-numeric quality -> InvalidQuality
        t(() -> {
            byte[] png = makeImageBytesQuiet("png");
            InMemoryFile f = new InMemoryFile(png, "x.png", "image/png", 0L);
            Map<String, Object> m = new HashMap<String, Object>();
            m.put(LosslessImageTranscoder.COMPRESSION, "true");
            m.put(LosslessImageTranscoder.QUALITY, "abc");
            try {
                new LosslessImageTranscoder().getImage(f, m);
            } catch (Throwable expected) { }
        });

        // XMLTranscoder.generateSource: unreadable source + close-throws arms
        t(() -> {
            StreamFile bad = new StreamFile(new byte[0], "x.xml");
            bad.setStream(new InputStream() {
                public int read() throws IOException { throw new IOException("read failed"); }
            });
            Transcoder.TranscodingResults res = new Transcoder.TranscodingResults(bad);
            try { new XMLTranscoder().generateSource(res, "pkg.Foo", new HashMap<String, Object>()); }
            catch (Throwable expected) { }
        });
        t(() -> {
            byte[] xml = "<x/>".getBytes(java.nio.charset.StandardCharsets.UTF_8);
            StreamFile ok = new StreamFile(xml, "x.xml");
            ok.setStream(new CloseThrowsRuntimeStream(new ByteArrayInputStream(xml)));
            Transcoder.TranscodingResults res = new Transcoder.TranscodingResults(ok);
            try { new XMLTranscoder().generateSource(res, "pkg.Foo", new HashMap<String, Object>()); }
            catch (Throwable expected) { }
        });

        // DataTranscoder.loadData: unreadable source + close-throws arms
        t(() -> {
            StreamFile bad = new StreamFile(new byte[] { 1, 2, 3, 4 }, "data.bin");
            bad.setStream(new InputStream() {
                public int read() throws IOException { throw new IOException("read failed"); }
            });
            Transcoder.TranscodingResults res = new Transcoder.TranscodingResults(bad);
            try { DataTranscoder.loadData(res); }
            catch (Throwable expected) { }
        });
        t(() -> {
            byte[] data = new byte[] { 1, 2, 3, 4 };
            StreamFile ok = new StreamFile(data, "data.bin");
            ok.setStream(new CloseThrowsRuntimeStream(new ByteArrayInputStream(data)));
            Transcoder.TranscodingResults res = new Transcoder.TranscodingResults(ok);
            try { DataTranscoder.loadData(res); }
            catch (Throwable expected) { }
        });

        System.out.println("MrMediaProbe done");
    }

    static byte[] makeImageBytesQuiet(String format) {
        try { return makeImageBytes(format); }
        catch (IOException e) { throw new RuntimeException(e); }
    }
}
