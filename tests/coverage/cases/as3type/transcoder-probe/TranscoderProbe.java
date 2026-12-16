import flex2.compiler.media.AbstractTranscoder;
import flex2.compiler.media.SoundTranscoder;
import flex2.compiler.Transcoder;
import flash.swf.tags.DefineTag;
import flash.swf.tags.DefineSound;
import java.util.*;
import java.lang.reflect.*;

public class TranscoderProbe {
    static class ProbeTranscoder extends AbstractTranscoder {
        ProbeTranscoder() { super(new String[]{"application/x-probe"}, DefineSound.class, false); }
        public Transcoder.TranscodingResults doTranscode(flex2.compiler.common.PathResolver p,
                flex2.compiler.SymbolTable s, Map<String, Object> a, String m, boolean d) { return null; }
        public boolean isSupportedAttribute(String name) { return "source".equals(name); }
    }
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        final ProbeTranscoder t = new ProbeTranscoder();
        call("isSupported", () -> System.out.println("sup=" + t.isSupported("application/x-probe")));
        call("resolve", () -> t.resolve(null, "missing.png"));
        call("resolveSource", () -> t.resolveSource(null, new HashMap<String, Object>()));
        call("getAssociatedClass", () -> System.out.println("cls=" + t.getAssociatedClass(new DefineSound())));
        call("generateSource", () -> t.generateSource(new Transcoder.TranscodingResults(),
                "pkg.Name", new HashMap<String, Object>()));
        call("generateSource4", () -> t.generateSource(new Transcoder.TranscodingResults(),
                "pkg.Name", new HashMap<String, Object>(), new HashMap()));
        call("clear", () -> t.clear());
        call("sound-supported", () -> System.out.println("sup=" + new SoundTranscoder().isSupportedAttribute("source")));
        call("countFrames", () -> {
            Method m = SoundTranscoder.class.getDeclaredMethod("countFrames", byte[].class);
            m.setAccessible(true);
            byte[] frame = new byte[1024];
            System.out.println("frames=" + m.invoke(null, (Object) frame));
        });
        call("readFully", () -> {
            Method m = SoundTranscoder.class.getDeclaredMethod("readFully", java.io.InputStream.class, int.class);
            m.setAccessible(true);
            byte[] out = (byte[]) m.invoke(null, new java.io.ByteArrayInputStream(new byte[16]), 16);
            System.out.println("read=" + out.length);
        });
    }
}
