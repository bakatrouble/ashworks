import flash.fonts.CachedFontManager;
import flash.fonts.JREFontManager;
import flash.fonts.FontDescription;
import flash.swf.tags.DefineFont;
import flash.swf.tags.DefineFont3;
import java.util.*;
import java.lang.reflect.*;

public class CachedFontProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static Object invoke(Object target, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = CachedFontManager.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }
    public static void main(String[] args) {
        final JREFontManager fm = new JREFontManager();
        call("initialize", () -> fm.initialize(new HashMap<String, Object>()));
        call("createDefineFont", () -> fm.createDefineFont(0, new FontDescription()));
        final DefineFont3 df3 = new DefineFont3();
        call("loadDefineFont3", () -> invoke(fm, "loadDefineFont3",
                new Class<?>[]{DefineFont3.class, Object.class}, df3, null));
        call("loadDefineFont", () -> fm.loadDefineFont(df3, null));
        call("getFontCache", () -> System.out.println("cache=" + invoke(fm, "getFontCache", new Class<?>[0])));
        call("getFontFileCache", () -> System.out.println("filecache=" + invoke(fm, "getFontFileCache", new Class<?>[0])));
    }
}
