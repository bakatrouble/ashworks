import flash.localization.*;
import java.util.*;

public class L10nBundleProbe {
    public static class Msg {
        public String id = "welcome";
        public String name = "Grace";
        public int count = 7;
    }
    public static void main(String[] args) {
        ResourceBundleLocalizer rb = new ResourceBundleLocalizer();
        Map<String,Object> p = new HashMap<String,Object>();
        p.put("name", "Ada"); p.put("count", "3"); p.put("literal", "X");
        String[] ids = {"com.example.Messages.welcome", "com.example.Messages.bye",
                        "com.example.Messages.nested", "com.example.Messages.missing",
                        "welcome", "com.example.Missing.welcome"};
        for (Locale l : new Locale[]{new Locale("en","US"), new Locale("fr","FR"),
                                     new Locale("de","DE","POSIX"), new Locale("en")}) {
            for (String id : ids) {
                ILocalizedText t = rb.getLocalizedText(l, id);
                if (t != null) {
                    String s = t.format(p);
                    if (s != null) System.out.println(l + " " + id + " = " + s);
                }
            }
        }
        LocalizationManager lm = new LocalizationManager();
        lm.addLocalizer(new XLRLocalizer("xlr"));
        lm.addLocalizer(rb);
        lm.setLocale(new Locale("en", "US", "POSIX"));
        for (String id : ids) {
            System.out.println("lm: " + lm.getLocalizedTextString(id, p));
        }
        System.out.println("lm-default: " + lm.getLocalizedTextString("com.example.Messages.welcome"));
        System.out.println("lm-object: " + lm.getLocalizedTextString(new Msg()));
        System.out.println("lm-locale-object: " + lm.getLocalizedTextString(new Locale("fr","FR"), new Msg()));
        // replaceInlineReferences nested/escaped/no-params/unterminated branches.
        System.out.println("nested: " + lm.getLocalizedTextString(
            new Locale("en","US"), "com.example.Messages.nested", p));
        System.out.println("no-params: " + lm.getLocalizedTextString(
            new Locale("en","US"), "com.example.Messages.welcome", null));
        System.out.println("bundle-probe-done");
    }
}
