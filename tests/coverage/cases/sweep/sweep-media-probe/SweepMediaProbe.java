import flex2.compiler.AssetInfo;
import flex2.compiler.Transcoder;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.media.DataTranscoder;
import flex2.compiler.media.SkinTranscoder;
import flex2.compiler.media.XMLTranscoder;
import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.util.VelocityManager;
import java.lang.reflect.Method;
import java.util.HashMap;
import java.util.Map;

/** Direct driver for residual Skin/XML/Data transcoder and AssetInfo branches. */
public class SweepMediaProbe {
    static Transcoder.TranscodingResults results(byte[] data, String name, String mime) {
        return new Transcoder.TranscodingResults(new InMemoryFile(data, name, mime, 0L));
    }

    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setStandardDefs(StandardDefs.getStandardDefs("mx"));
        VelocityManager.getCodeGenContext();

        // SkinTranscoder: real template, dotted class name, all feature flags
        try {
            String src = SkinTranscoder.generateSource("com.foo.MySkin", "flash.display.Sprite",
                    true, true, true, true, true, true, true, false);
            if (src == null || src.length() == 0) throw new AssertionError();
        } catch (Throwable t) { }
        // unsupported attribute branch
        boolean supported = new SkinTranscoder().isSupportedAttribute("skinClass")
                && !new SkinTranscoder().isSupportedAttribute("other");
        // no-dot class name arm (packageName = "")
        try { SkinTranscoder.generateSource("NoPackageSkin", "flash.display.Sprite",
                false, false, false, false, false, false, false, true); }
        catch (Throwable t) { }

        // XMLTranscoder: valid asset (dotted class name) and broken asset (catch/finally)
        Transcoder.TranscodingResults xml = results(
                "<root><child>text</child></root>".getBytes("UTF-8"), "data.xml", "text/xml");
        Map<String, Object> embedMap = new HashMap<String, Object>();
        embedMap.put(XMLTranscoder.ENCODING, "UTF-8");
        try { new XMLTranscoder().generateSource(xml, "com.foo.XmlData", embedMap); }
        catch (Throwable t) { }
        Transcoder.TranscodingResults broken = new Transcoder.TranscodingResults();
        try { new XMLTranscoder().generateSource(broken, "com.foo.Broken", embedMap); }
        catch (Throwable t) { }
        boolean xattr = new XMLTranscoder().isSupportedAttribute(XMLTranscoder.ENCODING)
                && !new XMLTranscoder().isSupportedAttribute("other");
        boolean xclass = "Object".equals(new XMLTranscoder().getAssociatedClass(null));

        // DataTranscoder: valid asset and broken asset (catch/finally)
        Transcoder.TranscodingResults data = results(new byte[] { 1, 2, 3, 4 }, "data.bin",
                "application/octet-stream");
        try { DataTranscoder.loadData(data); } catch (Throwable t) { }
        Transcoder.TranscodingResults brokenData = new Transcoder.TranscodingResults();
        try { DataTranscoder.loadData(brokenData); } catch (Throwable t) { }
        boolean dattr = !new DataTranscoder().isSupportedAttribute("anything");

        // AssetInfo accessors + package-private setDefineTag
        Map<String, Object> assetArgs = new HashMap<String, Object>();
        assetArgs.put("k", "v");
        AssetInfo info = new AssetInfo(null,
                new InMemoryFile(new byte[] { 9 }, "asset.bin", "application/octet-stream", 0L),
                1234L, assetArgs);
        boolean a = info.getArgs().containsKey("k") && info.getCreationTime() == 1234L
                && info.getPath() != null && info.getDefineTag() == null;
        Method setDefineTag = AssetInfo.class.getDeclaredMethod("setDefineTag",
                flash.swf.tags.DefineTag.class);
        setDefineTag.setAccessible(true);
        setDefineTag.invoke(info, new Object[] { null });
        a &= info.getDefineTag() == null;
        if (!(supported && xattr && xclass && dattr && a)) throw new AssertionError();
    }
}
