import flash.localization.*;
import java.util.*;

public class L10nXlrProbe {
    public static void main(String[] args) {
        XLRLocalizer xlr = new XLRLocalizer("xlr");
        Map<String,Object> p = new HashMap<String,Object>();
        p.put("name", "Ada"); p.put("count", "3"); p.put("flag", "yes");
        Locale[] locales = {
            new Locale("en", "US"), new Locale("en"), new Locale("fr", "FR"),
            new Locale("de", "DE", "POSIX"), Locale.ROOT
        };
        String[] ids = {"com.example.greet", "com.example.plural",
                        "com.example.choose", "com.example.cdata",
                        "com.example.plain", "com.example.missing"};
        for (Locale l : locales) {
            for (String id : ids) {
                ILocalizedText t = xlr.getLocalizedText(l, id);
                if (t != null) {
                    String s = t.format(p);
                    if (s != null) System.out.println(l + " " + id + " = " + s);
                }
            }
        }
        // Prefix stripping via '$' / '.' in the file id (checkPrefix recursion).
        xlr.getLocalizedText(new Locale("en", "US"), "com$example$greet");
        System.out.println("xlr-probe-done");
    }
}
