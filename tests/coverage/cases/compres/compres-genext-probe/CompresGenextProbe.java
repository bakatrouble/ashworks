import flex2.compiler.SymbolTable;
import flex2.compiler.as3.binding.ClassInfo;
import flex2.compiler.as3.genext.GenerativeClassInfo;
import flex2.compiler.as3.managed.ManagedClassInfo;
import flex2.compiler.as3.reflect.NodeMagic;
import flex2.compiler.common.Configuration;
import flex2.compiler.util.QName;
import flex2.compiler.util.MultiName;
import macromedia.asc.parser.*;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import java.util.*;
import java.lang.reflect.*;

public class CompresGenextProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    static final String SOURCE =
        "package probe { public class GI {\n" +
        "  public static var a:mx.controls.Button;\n" +
        "  public static var v:Vector.<mx.controls.Button>;\n" +
        "  public static var hidden:String;\n" +
        "  public static function get prop():String { return hidden; }\n" +
        "  public static function set prop(value:String):void { hidden = value; }\n" +
        "} }\n";
    static ClassDefinitionNode findClass(Node n, Set<Node> seen) {
        if (n == null || !seen.add(n)) return null;
        if (n instanceof ClassDefinitionNode) return (ClassDefinitionNode) n;
        if (n instanceof StatementListNode) {
            StatementListNode sl = (StatementListNode) n;
            for (int i = 0; sl.items != null && i < sl.items.size(); i++) {
                ClassDefinitionNode c = findClass(sl.items.get(i), seen);
                if (c != null) return c;
            }
        }
        if (n instanceof PackageDefinitionNode) return findClass(((PackageDefinitionNode) n).statements, seen);
        if (n instanceof ProgramNode) {
            ProgramNode p = (ProgramNode) n;
            for (int i = 0; p.clsdefs != null && i < p.clsdefs.size(); i++) {
                ClassDefinitionNode c = findClass(p.clsdefs.get(i), seen);
                if (c != null) return c;
            }
            return findClass(p.statements, seen);
        }
        return null;
    }
    static class StubClassInfo extends ClassInfo {
        StubClassInfo() { super("probe.GI"); }
        @Override public MultiName getMultiName(String name) { return super.getMultiName(name); }
        @Override public Set getImports() { return new LinkedHashSet<>(Arrays.asList("mx.core.UIComponent", "flash.display.Sprite")); }
    }
    static class VectorStub extends StubClassInfo {
        @Override public MultiName getMultiName(String name) {
            return new MultiName(new String[]{"__AS3__.vec"}, "Vector.<mx.controls.Button>");
        }
    }
    static class MultiStub extends StubClassInfo {
        @Override public MultiName getMultiName(String name) {
            return new MultiName(new String[]{"a", "b"}, "name");
        }
    }
    public static void main(String[] args) {
        final Context cx = new Context(new ContextStatics());
        final ProgramNode prog = new Parser(cx, new InputBuffer(SOURCE, "GI.as"), "GI.as", false).parseProgram();
        final ClassDefinitionNode cls = findClass(prog, Collections.newSetFromMap(new IdentityHashMap<Node, Boolean>()));
        System.out.println("class=" + (cls == null ? "null" : NodeMagic.getClassName(cls)));
        call("accessors", () -> {
            ManagedClassInfo info = new ManagedClassInfo(cx, new SymbolTable(new Configuration()), "probe.GI");
            info.addAccessorVariable((VariableDefinitionNode) cls.statements.items.get(0), false);
            info.addAccessorVariable((VariableDefinitionNode) cls.statements.items.get(1), true);
            info.addAccessorFunction((FunctionDefinitionNode) cls.statements.items.get(3), true, true);
            info.addAccessorFunction((FunctionDefinitionNode) cls.statements.items.get(4), true, false);
            System.out.println("has=" + info.hasAccessor("a") + " mangled="
                + flex2.compiler.as3.genext.GenerativeClassInfo.mangledName("a"));
            GenerativeClassInfo.AccessorInfo ai = info.getAccessor("a");
            System.out.println("attrs=" + ai.getAttributes());
            GenerativeClassInfo.GetterSetterInfo gsi = (GenerativeClassInfo.GetterSetterInfo) info.getAccessor("prop");
            System.out.println("getter=" + gsi.getGetterPosition() + " gm=" + gsi.getGetterMetaData()
                + " sm=" + gsi.getSetterMetaData());
            info.removeAccessor(new QName("a"));
            System.out.println("after=" + info.hasAccessor("a"));
            info.setClassInfo(new StubClassInfo());
            System.out.println("imports=" + info.getImports());
            info.setClassInfo(new VectorStub());
            System.out.println("vector imports=" + info.getImports());
            info.setClassInfo(new MultiStub());
            System.out.println("multi imports=" + info.getImports());
            System.out.println("accessors=" + info.getAccessors().size());
        });
    }
}
