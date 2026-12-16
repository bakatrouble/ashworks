package flex2.compiler.mxml.dom;

import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.mxml.analyzer.HTTPServiceAnalyzer;
import flex2.compiler.mxml.analyzer.RemoteObjectAnalyzer;
import flex2.compiler.mxml.analyzer.WebServiceAnalyzer;
import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.mxml.rep.DocumentInfo;
import flex2.compiler.mxml.rep.MxmlDocument;
import java.lang.reflect.Method;

public class CompresAnalyzerProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static void protectedCall(Object target, String name) throws Exception {
        Method m = target.getClass().getDeclaredMethod(name);
        m.setAccessible(true);
        System.out.println(name + "=" + m.invoke(target));
    }
    public static void main(String[] args) {
        StandardDefs defs = StandardDefs.getStandardDefs("4.0");
        DocumentInfo info = new DocumentInfo("Compres.mxml", defs);
        info.setVersion(4);
        info.setLanguageNamespace("http://ns.adobe.com/mxml/2009");
        flex2.compiler.Source source = new flex2.compiler.Source(
            new flex2.compiler.io.LocalFile(new java.io.File("Compres.mxml")),
            "", "Compres", null, false, true);
        flex2.compiler.CompilationUnit unit = source.newCompilationUnit(null,
            new flex2.compiler.CompilerContext());
        unit.setStandardDefs(defs);
        flex2.compiler.mxml.reflect.TypeTable tt = new flex2.compiler.mxml.reflect.TypeTable(
            new flex2.compiler.SymbolTable(new Configuration()),
            new flex2.compiler.util.NameMappings(), defs, null);
        MxmlDocument doc = new MxmlDocument(unit, tt, info,
            new CompilerConfiguration(new Configuration()));
        CompilerConfiguration cfg = new CompilerConfiguration(new Configuration());
        final WebServiceAnalyzer ws = new WebServiceAnalyzer(unit, cfg, doc);
        final RemoteObjectAnalyzer ro = new RemoteObjectAnalyzer(unit, cfg, doc);
        final HTTPServiceAnalyzer hs = new HTTPServiceAnalyzer(unit, cfg, doc);
        call("error-ctors", () -> {
            System.out.println("ws=" + new WebServiceAnalyzer.OperationRequiresName()
                + " " + new WebServiceAnalyzer.RequestRequiresFormat());
            System.out.println("ro=" + new RemoteObjectAnalyzer.MethodRequiresName()
                + " " + new RemoteObjectAnalyzer.ArgumentsNoAttributes());
            System.out.println("hs=" + new HTTPServiceAnalyzer.RequestNoAttributes());
        });
        call("doc-accessors", () -> {
            protectedCall(ws, "getDocumentVersion");
            protectedCall(ws, "getLanguageNamespace");
            protectedCall(ro, "getDocumentVersion");
            protectedCall(ro, "getLanguageNamespace");
            protectedCall(hs, "getDocumentVersion");
            protectedCall(hs, "getLanguageNamespace");
        });
        call("ws-analyze", () -> {
            OperationNode op = new OperationNode("", "operation", 0);
            ws.analyze(op);
            RequestNode req = new RequestNode("", "request", 0);
            req.addAttribute("", "foo", "x", 0);
            req.addAttribute("", "bar", "y", 0);
            ws.analyze(req);
        });
        call("ro-analyze", () -> {
            MethodNode method = new MethodNode("", "method", 0);
            ro.analyze(method);
            ArgumentsNode argsNode = new ArgumentsNode("", "arguments", 0);
            argsNode.addAttribute("", "foo", "x", 0);
            ro.analyze(argsNode);
        });
        call("hs-analyze", () -> {
            RequestNode req = new RequestNode("", "request", 0);
            req.addAttribute("", "foo", "x", 0);
            hs.analyze(req);
        });
    }
}
