package flex2.compiler.mxml.dom;

import java.lang.reflect.Method;
import java.net.URL;

public class CompresXercesProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    public static void main(String[] args) throws Exception {
        final XercesClassLoader loader = new XercesClassLoader(new URL[0], CompresXercesProbe.class.getClassLoader());
        final Method load = XercesClassLoader.class.getDeclaredMethod("loadClass", String.class, boolean.class);
        load.setAccessible(true);
        call("load-java", () -> System.out.println("c=" + load.invoke(loader, "java.lang.String", true)));
        call("load-xerces", () -> System.out.println("c=" + load.invoke(loader, "org.apache.xerces.parsers.SAXParser", true)));
        call("load-xerces-nonresolve", () -> System.out.println("c=" + load.invoke(loader, "org.apache.xerces.parsers.DOMParser", false)));
        call("load-missing", () -> System.out.println("c=" + load.invoke(loader, "no.such.CompresClass", true)));
        call("resource", () -> System.out.println("r=" + loader.getResource("java/lang/String.class")));
    }
}
