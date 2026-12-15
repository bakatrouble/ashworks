import flex2.compiler.AssetInfo;
import flex2.compiler.Assets;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.media.SVGTranscoder;
import flex2.linker.LinkerAPI;
import flash.fonts.FontDescription;
import flash.fonts.FontManager;
import flash.swf.tags.DefineFont3;
import flash.swf.tags.DefineSprite;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Cover residual FontManager/Assets/SVGTranscoder/LinkerAPI methods. */
public class CompilerMiscProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }
    static void inv(Method m, Object target, Object... args) {
        try { m.invoke(target, args); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) throws Exception {
        // ---- FontManager ----
        Map<String, Object> settings = new HashMap<String, Object>();
        List<String> classes = new ArrayList<String>(Arrays.asList(
            "no.such.FontManager", null, "flash.fonts.JREFontManager"));
        FontManager fm = FontManager.create(classes, settings);
        t(() -> FontManager.create(null, settings));
        t(() -> FontManager.create(new ArrayList<String>(), settings, null));
        if (fm != null) {
            t(() -> fm.getUnicodeRanges("U+0020-007E, U+00A0-00FF"));
            t(() -> fm.getUnicodeRanges("U+00??"));
            t(() -> fm.getUnicodeRanges("U+0020-U+007E"));
            t(() -> fm.getUnicodeRanges("U+0041"));
            t(() -> fm.getUnicodeRanges("U+0123456789ABCDEF"));
            t(() -> fm.getUnicodeRanges("U+0020"));
            t(() -> fm.getUnicodeRanges("bogus value"));
            t(() -> fm.getUnicodeRanges(null));
            t(() -> fm.createDefineFont(3, new FontDescription()));
            t(() -> fm.loadDefineFont(new DefineFont3()));
        }
        t(() -> FontManager.throwFontNotFound("alias", "Family", 0, null));
        t(() -> FontManager.throwFontNotFound("alias", "Family", 1, null));
        t(() -> FontManager.throwFontNotFound("alias", "Family", 2, null));
        t(() -> FontManager.throwFontNotFound("alias", "Family", 3, "loc"));

        // ---- Assets ----
        Assets assets = new Assets();
        InMemoryFile path = new InMemoryFile(new byte[]{1}, "a.png", "image/png", 100L);
        AssetInfo ai = new AssetInfo(new DefineSprite(), path, 200L,
                                     new HashMap<String, Object>());
        assets.add("a", ai);
        assets.add("s", new DefineSprite());
        t(assets::isUpdated);
        Assets other = new Assets();
        other.add("b", ai);
        t(() -> assets.addAll(other));
        t(() -> assets.addAll(null));
        t(assets::size);
        t(assets::count);

        // ---- SVGTranscoder (private methods via reflection) ----
        SVGTranscoder svg = new SVGTranscoder(false);
        t(() -> svg.isSupportedAttribute("scale9Top"));
        t(() -> svg.isSupportedAttribute("scale9Left"));
        Method isGzip = SVGTranscoder.class.getDeclaredMethod(
            "isGZIPCompressed", BufferedInputStream.class);
        isGzip.setAccessible(true);
        t(() -> inv(isGzip, null, new BufferedInputStream(
            new ByteArrayInputStream(new byte[]{0x1f, (byte) 0x8b, 8, 0}))));
        t(() -> inv(isGzip, null, new BufferedInputStream(
            new ByteArrayInputStream(new byte[]{'<', 's', 'v', 'g'}))));
        Method readUByte = SVGTranscoder.class.getDeclaredMethod(
            "readUByte", java.io.InputStream.class);
        readUByte.setAccessible(true);
        t(() -> inv(readUByte, null, new ByteArrayInputStream(new byte[]{0x41})));
        t(() -> inv(readUByte, null, new ByteArrayInputStream(new byte[0])));
        Method svgMethod = SVGTranscoder.class.getDeclaredMethod(
            "svg", flex2.compiler.io.VirtualFile.class, String.class, Map.class);
        svgMethod.setAccessible(true);
        byte[] svgBytes = ("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" "
            + "height=\"20\"><rect x=\"0\" y=\"0\" width=\"10\" height=\"10\"/>"
            + "</svg>").getBytes(StandardCharsets.UTF_8);
        InMemoryFile svgFile = new InMemoryFile(svgBytes, "a.svg", "image/svg+xml", 0L);
        Map<String, Object> svgArgs = new HashMap<String, Object>();
        t(() -> inv(svgMethod, svg, svgFile, "svgSymbol", svgArgs));

        // ---- LinkerAPI ----
        Method genReports = LinkerAPI.class.getDeclaredMethod(
            "generateReports", flex2.linker.LinkerConfiguration.class,
            flex2.linker.SimpleMovie.class);
        genReports.setAccessible(true);
        t(() -> inv(genReports, null, null, null));
        t(() -> { try {
            LinkerAPI.linkConsole(new ArrayList<flex2.compiler.CompilationUnit>(),
                                  null, new flex2.compiler.common.Configuration());
        } catch (Exception e) { } });

        System.out.println("CompilerMiscProbe done");
    }
}
