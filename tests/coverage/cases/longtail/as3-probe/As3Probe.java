import flex2.compiler.Source;
import flex2.compiler.as3.MetaDataParser;
import flex2.compiler.as3.managed.ManagedClassInfo;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.mxml.AbstractSyntaxTreeLogAdapter;
import flex2.compiler.mxml.SourceCodeBuffer;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.QName;
import macromedia.asc.util.ContextStatics;

import java.lang.reflect.Method;
import java.util.HashSet;
import java.util.Set;

/** Cover residual AS3/MXML helper methods reachable from the Java API. */
public class As3Probe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }
    static void inv(Method m, Object target, Object... args) {
        try { m.invoke(target, args); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) throws Exception {
        // SourceCodeBuffer.write overloads
        SourceCodeBuffer buf = new SourceCodeBuffer();
        SourceCodeBuffer sized = new SourceCodeBuffer(32);
        t(() -> buf.write('a'));
        t(() -> buf.write(new char[]{'a', 'b', 'c'}, 0, 3));
        t(() -> buf.write("text"));
        t(() -> buf.write("more text", 1, 4));
        t(() -> sized.write('z'));
        t(() -> sized.write(new char[]{'x', 'y'}, 0, 2));
        t(() -> sized.write("sized"));
        t(() -> sized.write("sized", 1, 3));

        // AbstractSyntaxTreeLogAdapter overloads
        AbstractSyntaxTreeLogAdapter adapter = new AbstractSyntaxTreeLogAdapter(new ConsoleLogger());
        t(() -> adapter.logWarning("path", 1, "warn", 1));
        t(() -> adapter.logWarning("path", 1, 2, "warn", "line"));
        t(() -> adapter.logWarning("path", 1, 2, "warn", "line", 1));
        t(() -> adapter.logError("path", 1, "err", 1));
        t(() -> adapter.logError("path", 1, 2, "err", "line"));
        t(() -> adapter.logError("path", 1, 2, "err", "line", 1));

        // MetaDataParser.parse
        ContextStatics statics = new ContextStatics();
        InMemoryFile vf = new InMemoryFile("[Bindable] public var x:int;".getBytes(),
                                           "meta.as", "text/plain", 0L);
        Source source = new Source(vf, "meta.as", "meta", null, false, false);
        t(() -> MetaDataParser.parse(statics, source, 1, "Bindable"));
        t(() -> MetaDataParser.parse(statics, source, 1, "Event(name=\"foo\")"));
        t(() -> MetaDataParser.parse(statics, source, 1, "bogus("));

        // ManagedClassInfo public API
        ManagedClassInfo mci = new ManagedClassInfo(null, null, "C");
        QName q = new QName("", "prop");
        t(() -> mci.setPropertyMode(q, 1));
        t(() -> mci.hasExplicitMode(q));
        t(() -> mci.getPropertyMode(q));
        Set<String> transientProps = new HashSet<String>();
        transientProps.add("skip");
        t(() -> mci.setTransientProperties(transientProps));
        t(() -> mci.isTransientProperty("skip"));
        t(() -> mci.isTransientProperty("other"));
        t(() -> mci.setNeedsToImplementIEventDispatcher(true));
        t(() -> mci.setNeedsToImplementIManaged(true));
        t(mci::needsAdditionalInterfaces);
        t(mci::getNeedsToImplementIEventDispatcher);
        t(mci::getNeedsToImplementIManaged);
        t(() -> mci.isAssociative(null));
        t(() -> mci.removeOriginalMetaData(null));

        // EmbedExtension.generate (instance via public constructor)
        flex2.compiler.as3.EmbedExtension embed = new flex2.compiler.as3.EmbedExtension(
            new flex2.compiler.Transcoder[0], "gen", false);
        Method gen = flex2.compiler.as3.EmbedExtension.class.getDeclaredMethod(
            "generate", flex2.compiler.CompilationUnit.class,
            flex2.compiler.as3.reflect.TypeTable.class);
        gen.setAccessible(true);
        t(() -> inv(gen, embed, null, null));

        // WebServiceBuilder.addRequest (package-private class/ctor via reflection)
        Class<?> wsClass = Class.forName("flex2.compiler.mxml.builder.WebServiceBuilder");
        java.lang.reflect.Constructor<?> wsCtor = wsClass.getDeclaredConstructor(
            flex2.compiler.CompilationUnit.class,
            flex2.compiler.mxml.reflect.TypeTable.class,
            flex2.compiler.mxml.MxmlConfiguration.class,
            flex2.compiler.mxml.rep.MxmlDocument.class);
        wsCtor.setAccessible(true);
        Object ws = null;
        try { ws = wsCtor.newInstance(null, null, null, null); } catch (Throwable ignored) { }
        Method addRequest = wsClass.getDeclaredMethod("addRequest",
            flex2.compiler.mxml.rep.Model.class, flex2.compiler.mxml.dom.Node.class);
        addRequest.setAccessible(true);
        Object wsRef = ws;
        t(() -> inv(addRequest, wsRef, null, null));

        System.out.println("As3Probe done");
    }
}
