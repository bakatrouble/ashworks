import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;

import flex2.compiler.as3.managed.ManagedClassInfo;
import flex2.compiler.as3.reflect.Variable;
import flex2.compiler.common.PathResolver;
import flex2.compiler.common.SinglePathResolver;
import flex2.compiler.io.InMemoryFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.swc.Digest;
import flex2.compiler.swc.SwcPathResolver;
import flex2.compiler.util.LineNumberMap;
import flex2.compiler.util.MimeMappings;
import flex2.compiler.util.MultiName;
import flex2.compiler.util.MultiNameMap;
import flex2.compiler.util.QName;
import flex2.compiler.util.QNameSet;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.util.URLPathResolver;

import macromedia.asc.parser.Evaluator;
import macromedia.asc.parser.LiteralBooleanNode;
import macromedia.asc.parser.MetaDataEvaluator;
import macromedia.asc.semantics.Builder;
import macromedia.asc.semantics.MetaData;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.Slot;
import macromedia.asc.semantics.TypeValue;
import macromedia.asc.semantics.Value;
import macromedia.asc.semantics.VariableSlot;
import macromedia.asc.util.Context;

public class MrGraphProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static class BogusBuilder extends Builder {
        BogusBuilder() { super(); }
        public void build(Context cx, ObjectValue ob) { }
    }

    public static void main(String[] args) throws Exception {
        // Must precede any class that loads flash.util.Trace at <clinit>.
        System.setProperty("trace.pathResolver", "true");

        // ---- ASC graph (macromedia.asc.util.graph) ----
        t(() -> {
            macromedia.asc.util.graph.Vertex<String> a = new macromedia.asc.util.graph.Vertex<String>(null);
            macromedia.asc.util.graph.Vertex<String> b = new macromedia.asc.util.graph.Vertex<String>(null);
            macromedia.asc.util.graph.Vertex<String> c = new macromedia.asc.util.graph.Vertex<String>("c");
            macromedia.asc.util.graph.Vertex<String> d = new macromedia.asc.util.graph.Vertex<String>("c");
            a.equals(b);
            a.equals("nope");
            a.equals(null);
            c.equals(d);
            c.equals(a);
            macromedia.asc.util.graph.Vertex<String> tail = new macromedia.asc.util.graph.Vertex<String>("t");
            macromedia.asc.util.graph.Vertex<String> head = new macromedia.asc.util.graph.Vertex<String>("h");
            Object w = new Object();
            macromedia.asc.util.graph.Edge<Object> e1 = new macromedia.asc.util.graph.Edge<Object>(tail, head, w);
            macromedia.asc.util.graph.Edge<Object> e2 = new macromedia.asc.util.graph.Edge<Object>(tail, head, w);
            e1.equals(e2);
            e1.equals("nope");
            e1.equals(null);
            macromedia.asc.util.graph.DependencyGraph<Object> dg =
                new macromedia.asc.util.graph.DependencyGraph<Object>();
            dg.put("a", new Object());
            dg.size();
            dg.keySet();
            dg.addDependency("a", "b");
            dg.addDependency("a", "b");
            dg.getRoot();
            new macromedia.asc.util.graph.Algorithms();
        });

        // ---- flex graph (flex2.compiler.util.graph) ----
        t(() -> {
            flex2.compiler.util.graph.Vertex<String, Object> tail =
                new flex2.compiler.util.graph.Vertex<String, Object>("t");
            flex2.compiler.util.graph.Vertex<String, Object> head =
                new flex2.compiler.util.graph.Vertex<String, Object>("h");
            Object w = new Object();
            flex2.compiler.util.graph.Edge<String, Object> e1 =
                new flex2.compiler.util.graph.Edge<String, Object>(tail, head, w);
            flex2.compiler.util.graph.Edge<String, Object> e2 =
                new flex2.compiler.util.graph.Edge<String, Object>(tail, head, w);
            e1.equals(e2);
            e1.equals("nope");
            flex2.compiler.util.graph.DependencyGraph<Object> dg =
                new flex2.compiler.util.graph.DependencyGraph<Object>();
            dg.dependencyExists("missing", "also-missing");
            dg.addDependency("a", "b");
            dg.dependencyExists("a", "b");
            dg.dependencyExists("a", "zzz");
        });

        // ---- semantics QName.hashCode + MetaData.getValue(int) ----
        t(() -> {
            ObjectValue ns = new ObjectValue();
            macromedia.asc.semantics.QName q = new macromedia.asc.semantics.QName(ns, "name");
            q.hashCode();
        });
        t(() -> {
            MetaData md = new MetaData();
            md.values = new Value[] {
                new MetaDataEvaluator.KeylessValue("keyless"),
                new MetaDataEvaluator.KeyValuePair("k", "v"),
                null
            };
            md.getValue(0);
            md.getValue(1);
            md.getValue(2);
            try { md.getValue(9); } catch (ArrayIndexOutOfBoundsException expected) { }
            try { md.getValue(-1); } catch (ArrayIndexOutOfBoundsException expected) { }
        });

        // ---- LiteralBooleanNode voidResult + evaluate(false feature) ----
        t(() -> {
            LiteralBooleanNode node = new LiteralBooleanNode(true);
            node.voidResult();
            InvocationHandler h = (proxy, method, margs) -> {
                if ("checkFeature".equals(method.getName())) return Boolean.FALSE;
                Class<?> rt = method.getReturnType();
                if (rt == boolean.class) return Boolean.FALSE;
                if (rt == int.class) return Integer.valueOf(0);
                return null;
            };
            Evaluator ev = (Evaluator) Proxy.newProxyInstance(
                MrGraphProbe.class.getClassLoader(), new Class<?>[] { Evaluator.class }, h);
            node.evaluate(null, ev);
        });

        // ---- reflect Variable.getDeclaringClassName ----
        t(() -> {
            BogusBuilder builder = new BogusBuilder();
            builder.classname = new macromedia.asc.semantics.QName(new ObjectValue(), "DeclaringClass");
            ObjectValue declaredBy = new ObjectValue();
            declaredBy.builder = builder;
            Slot slot = new VariableSlot((TypeValue) null, 1, 0);
            slot.declaredBy = declaredBy;
            Variable var = new Variable(slot, new ObjectValue(), "field");
            var.getDeclaringClassName();
        });

        // ---- ManagedClassInfo transient branch ----
        t(() -> {
            ManagedClassInfo info = new ManagedClassInfo(null, null, "ProbeClass");
            info.isTransientProperty("x");
            info.setTransientProperties(new HashSet<Object>(Arrays.asList("x")));
            info.isTransientProperty("x");
            info.isTransientProperty("y");
        });

        // ---- LineNumberMap.Range.compareTo(non-Range) via reflection ----
        t(() -> {
            try {
                LineNumberMap map = new LineNumberMap("old");
                Class<?> rangeCls = Class.forName("flex2.compiler.util.LineNumberMap$Range");
                Constructor<?> rc = rangeCls.getDeclaredConstructor(
                    LineNumberMap.class, int.class, int.class);
                rc.setAccessible(true);
                Object range = rc.newInstance(map, Integer.valueOf(1), Integer.valueOf(2));
                Method cmp = rangeCls.getMethod("compareTo", Object.class);
                try { cmp.invoke(range, "not-a-range"); }
                catch (java.lang.reflect.InvocationTargetException expected) { }
                map.put(1, 10, 5);
                map.get(12);
            } catch (Throwable ignored) { }
        });

        // ---- MultiNameMap / QNameSet ----
        t(() -> {
            MultiNameMap mm = new MultiNameMap();
            MultiName mn = new MultiName(new String[] { "" }, "local");
            QName qn = new QName("", "local");
            mm.put(mn, qn);
            mm.get(mn);
            mm.entrySet();
            mm.values();
            mm.keySet();
            new QNameSet();
            new QNameSet(4);
        });

        // ---- MimeMappings thread-local branches + array-valued findExtension ----
        t(() -> {
            ThreadLocalToolkit.setMimeMappings(new MimeMappings());
            MimeMappings.getMimeType("probe.as");
            MimeMappings.getExtension("text/plain");
            MimeMappings.getExtension("application/x-shockwave-flash");
            MimeMappings.getExtension("no/such-type");
            new MimeMappings().findExtension("application/x-shockwave-flash");
        });

        // ---- PathResolver: null path, single-resolver resolve, remove ----
        t(() -> {
            PathResolver pr = new PathResolver();
            SinglePathResolver spr = (SinglePathResolver) (String p) ->
                new InMemoryFile(new byte[0], "resolved.txt", "text/plain", 0L);
            pr.resolve((SinglePathResolver) null, null);
            pr.resolve(spr, "resolved.txt");
            pr.resolve((SinglePathResolver) null, "resolved.txt");
            pr.addSinglePathResolver(spr);
            pr.resolve("resolved.txt");
            pr.removeSinglePathResolver(spr);
        });

        // ---- URLPathResolver (traced branch) + SwcPathResolver (traced branch) ----
        t(() -> {
            URLPathResolver.getSingleton().resolve("file:/nonexistent-probe.txt");
            URLPathResolver.getSingleton().resolve("ht!tp://bad url");
        });
        t(() -> {
            try {
                Constructor<?> gc = Class.forName("flex2.compiler.swc.SwcGroup")
                    .getDeclaredConstructor(Map.class);
                gc.setAccessible(true);
                Object group = gc.newInstance(new HashMap<String, Object>());
                Method getFiles = group.getClass().getMethod("getFiles");
                @SuppressWarnings("unchecked")
                Map<String, VirtualFile> files = (Map<String, VirtualFile>) getFiles.invoke(group);
                files.put("foo.css", new InMemoryFile(new byte[0], "foo.css", "text/css", 0L));
                SwcPathResolver resolver = new SwcPathResolver(
                    (flex2.compiler.swc.SwcGroup) group);
                resolver.resolve("foo.css");
                resolver.resolve("missing.css");
            } catch (Throwable ignored) { }
        });

        // ---- Digest unsupported algorithm catch ----
        t(() -> {
            Digest d = new Digest();
            d.setType("NO-SUCH-ALGORITHM");
            d.computeDigest(new byte[] { 1, 2, 3 });
            Digest ok = new Digest();
            ok.computeDigest(new byte[] { 1, 2, 3 });
        });

        System.out.println("MrGraphProbe done");
    }
}
