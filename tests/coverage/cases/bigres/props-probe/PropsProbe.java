import java.io.*;
import java.util.Properties;
import flex2.compiler.util.OrderedProperties;

/** Direct probe: OrderedProperties escape/store2 (via store), load round-trip,
 * getProperties/removeProperties pattern branches. */
public class PropsProbe
{
    public static void main(String[] args) throws Exception
    {
        OrderedProperties p = new OrderedProperties();
        p.setProperty("plain", "value");
        p.setProperty("key with spaces", "spaced value");
        p.setProperty("key=equals", "v=1");
        p.setProperty("key:colon", "v:2");
        p.setProperty("key#hash", "v#3");
        p.setProperty("key!bang", "v!4");
        p.setProperty("uni\u00e9key", "caf\u00e9 \u4e2d\u6587");
        p.setProperty("back\\slash", "ends with \\");
        p.setProperty("tab\tkey", "tab\tvalue");
        p.setProperty("new\nline", "line\nbreak");
        p.setProperty("", "empty key");
        p.setProperty("emptyval", "");
        p.setProperty("prefix.one", "1");
        p.setProperty("prefix.two", "2");
        p.setProperty("other.three", "3");
        p.setProperty("trailingspace ", " lead");
        p.setProperty("  leading", "trail ");

        StringWriter sw = new StringWriter();
        p.store(sw, "bigres header");
        String stored = sw.toString();
        System.out.println("stored-lines=" + stored.split("\n").length);

        OrderedProperties q = new OrderedProperties();
        q.load(new StringReader(stored.replaceFirst("^#.*\n", "")));
        System.out.println("roundtrip-plain=" + q.getProperty("plain"));
        System.out.println("roundtrip-uni=" + q.getProperty("uni\u00e9key"));

        // getProperties patterns: exact hit, exact miss, prefix*, *suffix, *, mid*, empty-ish
        String[][] checks = {
            {"plain", "1"}, {"missing", "0"}, {"prefix.*", "2"}, {"*.three", "1"},
            {"*", String.valueOf(q.size())}, {"*x", "2"}, {"pre*one", "1"},
            {"nomatch*", "0"}, {"*", "x"},
        };
        for (String[] c : checks)
        {
            Properties sub = q.getProperties(c[0]);
            System.out.println("getProperties(" + c[0] + ")=" + sub.size());
        }

        OrderedProperties r = new OrderedProperties(q);
        r.removeProperties("prefix.*");
        r.removeProperties("plain");
        r.removeProperties("absent*");
        System.out.println("after-remove-size=" + r.size());

        // store(OutputStream) overload and copy-constructor empty
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        new OrderedProperties().store(bos, null);
        p.store(bos, null);
        System.out.println("bytes=" + bos.size());
    }
}
