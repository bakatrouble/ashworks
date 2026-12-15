import flash.swf.TagEncoder;
import flash.swf.tools.SwfxParser;
import org.xml.sax.Attributes;
import org.xml.sax.helpers.AttributesImpl;

/** Direct exercise of the stock SwfxParser SAX handler methods under JaCoCo. */
public class SwfxHandlerProbe {
    static AttributesImpl a(String... kv) {
        AttributesImpl x = new AttributesImpl();
        for (int i = 0; i < kv.length; i += 2) x.addAttribute("", kv[i], kv[i], "CDATA", kv[i + 1]);
        return x;
    }
    static void call(SwfxParser p, String name, Attributes attrs) {
        try {
            SwfxParser.class.getMethod(name, attrs == null ? new Class[0] : new Class[]{Attributes.class})
                .invoke(p, attrs == null ? new Object[0] : new Object[]{attrs});
            System.out.println("ok " + name);
        } catch (Throwable t) {
            System.out.println("skip " + name + " " + t.getClass().getSimpleName()
                + " " + (t.getCause() == null ? t.getMessage() : t.getCause().getMessage()));
        }
    }
    public static void main(String[] args) throws Exception {
        TagEncoder enc = new TagEncoder();
        SwfxParser p = new SwfxParser(enc, new String[]{"."});
        call(p, "swf", a("version","7","framerate","24","size","10000x7500"));
        call(p, "ProductInfo", a("product","1","edition","2","majorVersion","4","build","16","compileDate","20171115"));
        call(p, "ProductInfo", null);
        call(p, "FileAttributes", a("hasMetadata","false","actionScript3","true","useNetwork","true"));
        call(p, "FileAttributes", null);
        call(p, "EnableTelemetry", a());
        call(p, "EnableTelemetry", null);
        call(p, "ScriptLimits", a("maxRecursionLimit","1000","scriptTimeLimit","60"));
        call(p, "ScriptLimits", null);
        call(p, "SetBackgroundColor", a("color","#336699"));
        call(p, "SetBackgroundColor", null);
        call(p, "ShowFrame", a());
        call(p, "ShowFrame", null);
        call(p, "FrameLabel", a("label","start","anchor","true"));
        call(p, "FrameLabel", null);
        call(p, "ExportAssets", a());
        call(p, "Export", a("idref","1","name","symbolOne"));
        call(p, "Export", null);
        call(p, "ExportAssets", null);
        call(p, "ImportAssets", a("url","other.swf"));
        call(p, "Import", a("id","1","name","importedOne"));
        call(p, "Import", null);
        call(p, "ImportAssets", null);
        call(p, "JPEGTables", a());
        call(p, "JPEGTables", null);
        call(p, "swf", null);
        enc.writeTo(new java.io.BufferedOutputStream(new java.io.FileOutputStream("handler.swf")));
        System.out.println("handler probe done");
    }
}
