import flex2.compiler.as3.reflect.As3Class;
import flex2.compiler.as3.reflect.NodeMagic;
import flex2.compiler.as3.AbstractSyntaxTreeUtil;
import flex2.compiler.as3.InheritanceEvaluator;
import flex2.compiler.as3.HostComponentExtension;
import flex2.compiler.as3.binding.TypeAnalyzer;
import flex2.compiler.as3.managed.ManagedSecondPassEvaluator;
import flex2.compiler.SymbolTable;
import flex2.compiler.common.Configuration;
import macromedia.asc.parser.*;
import java.util.*;
import java.lang.reflect.*;

public class As3ReflectProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static void invoke(Object t, Class<?> k, String n, Class<?>[] ty, Object... a) throws Exception {
        Method m = k.getDeclaredMethod(n, ty); m.setAccessible(true); m.invoke(t, a);
    }
    public static void main(String[] args) {
        final NodeFactory nf = new NodeFactory(null);
        call("nodemagic-ctor", () -> new NodeMagic());
        call("nodemagic-normalize", () -> System.out.println("n=" + NodeMagic.normalizeClassName("a.b.C")));
        call("nodemagic-metadata", () -> NodeMagic.getMetaData(null));
        call("nodemagic-qname", () -> NodeMagic.getQName(null));
        call("nodemagic-imports", () -> NodeMagic.getImports(null));
        call("nodemagic-fnname", () -> NodeMagic.getFunctionTypeName(null));
        call("nodemagic-fnparam", () -> NodeMagic.getFunctionParamTypeName(null, 0));
        call("nodemagic-vartype", () -> NodeMagic.getVariableTypeName((VariableBindingNode) null));
        call("nodemagic-lookup", () -> NodeMagic.lookupType(null));
        call("nodemagic-typeid", () -> invoke(null, NodeMagic.class, "typeNameFromIdentifier",
                new Class<?>[]{IdentifierNode.class}, (Object) null));
        call("nodemagic-unqualified", () -> NodeMagic.getUnqualifiedFunctionName(null));
        call("nodemagic-addimport", () -> NodeMagic.addImport(null, null, "a.b.C"));
        call("nodemagic-checkident", () -> invoke(null, NodeMagic.class, "checkForIdentifier",
                new Class<?>[]{List.class, Object.class}, new ArrayList(), null));
        call("nodemagic-metadonly", () -> NodeMagic.metaDataOnly(null, null, null, null));
        call("as3class", () -> {
            As3Class c = new As3Class(null, null);
            c.freeze();
            System.out.println("n=" + c.getName());
        });
        call("as3class-methods", () -> {
            As3Class c = new As3Class(null, null);
            c.getMethod((String[]) null, "x", true);
            c.getVariable((String[]) null, "x", true);
            c.getInterfaceNames();
            c.getMetaData("x", true);
            c.isAssignableTo("x");
            c.isSubclassOf("x");
        });
        call("as3class-convert", () -> invoke(null, As3Class.class, "convertNamespaces",
                new Class<?>[]{String[].class}, (Object) new String[]{"public", "internal"}));
        call("ast-ident", () -> AbstractSyntaxTreeUtil.generateIdentifier(nf, "x", true));
        call("ast-member", () -> AbstractSyntaxTreeUtil.generateMemberExpression(nf, "x", 0));
        call("ast-variable", () -> AbstractSyntaxTreeUtil.generateVariable(null, null, "x", "String", false, null));
        call("ast-applytype", () -> AbstractSyntaxTreeUtil.generateApplyTypeExpr(nf, "Vector", 1));
        call("ast-private-doc", () -> AbstractSyntaxTreeUtil.generatePrivateDocComment(nf));
        call("ast-classdef", () -> AbstractSyntaxTreeUtil.generateClassDefinition(null, "C", null, null, null));
        call("ast-program", () -> AbstractSyntaxTreeUtil.generateProgram(null, null, "prog", null, 0));
        call("ast-parse", () -> AbstractSyntaxTreeUtil.parse(null, new HashSet<String>(), "var x:int", 0, false));
        call("inheritance", () -> {
            InheritanceEvaluator e = new InheritanceEvaluator();
            e.evaluate(null, (ClassDefinitionNode) null);
            e.evaluate(null, (BinaryClassDefNode) null);
            e.evaluate(null, (InterfaceDefinitionNode) null);
            e.evaluate(null, (BinaryInterfaceDefinitionNode) null);
            e.getInheritance();
        });
        call("typeanalyzer", () -> {
            TypeAnalyzer ta = new TypeAnalyzer(new SymbolTable(new Configuration()));
            ta.analyzeClass(null, null);
            ta.analyzeInterface(null, null, null);
            ta.evaluate(null, (MetaDataNode) null);
        });
        call("managed2", () -> {
            ManagedSecondPassEvaluator e = new ManagedSecondPassEvaluator(null, null, null, "", false, false);
            e.evaluate(null, (ClassDefinitionNode) null);
            e.evaluate(null, (FunctionDefinitionNode) null);
            e.evaluate(null, (VariableDefinitionNode) null);
            invoke(e, ManagedSecondPassEvaluator.class, "getTemplateVars", new Class<?>[0]);
            invoke(e, ManagedSecondPassEvaluator.class, "getTemplateName", new Class<?>[0]);
            invoke(e, ManagedSecondPassEvaluator.class, "getTemplatePath", new Class<?>[0]);
            invoke(e, ManagedSecondPassEvaluator.class, "getGeneratedSuffix", new Class<?>[0]);
        });
        call("hostcomponent", () -> {
            HostComponentExtension h = new HostComponentExtension(true);
            h.parse1(null, null); h.parse2(null, null);
            h.analyze1(null, null); h.analyze2(null, null);
            h.analyze3(null, null); h.analyze4(null, null); h.generate(null, null);
        });
        call("bytecode", () -> {
            flex2.compiler.as3.BytecodeEmitter b = new flex2.compiler.as3.BytecodeEmitter(null, null, false, false);
            invoke(b, flex2.compiler.as3.BytecodeEmitter.class, "DebugFile",
                    new Class<?>[]{String.class}, "Probe.as");
            invoke(b, flex2.compiler.as3.BytecodeEmitter.class, "DebugLine",
                    new Class<?>[]{macromedia.asc.util.ByteList.class, int.class}, new macromedia.asc.util.ByteList(), 1);
            invoke(b, flex2.compiler.as3.BytecodeEmitter.class, "calculateLineNumber",
                    new Class<?>[]{int.class}, 1);
            invoke(b, flex2.compiler.as3.BytecodeEmitter.class, "addMetadata",
                    new Class<?>[]{ArrayList.class}, new ArrayList());
        });
    }
}
