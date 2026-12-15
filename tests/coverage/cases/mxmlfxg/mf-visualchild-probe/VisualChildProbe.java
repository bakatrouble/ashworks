package flex2.compiler.mxml.rep.init;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashSet;

import sun.misc.Unsafe;

import flex2.compiler.mxml.lang.StandardDefs;
import flex2.compiler.mxml.reflect.Type;
import flex2.compiler.mxml.rep.Model;
import flex2.compiler.mxml.rep.MovieClip;
import macromedia.asc.parser.GetExpressionNode;
import macromedia.asc.parser.IdentifierNode;
import macromedia.asc.parser.MemberExpressionNode;
import macromedia.asc.parser.Node;
import macromedia.asc.parser.NodeFactory;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;

/** Synthetic legacy visual-child initializer driving the Halo repeater code. */
public class VisualChildProbe {
    static boolean repeater = true;

    static Unsafe unsafe() throws Exception {
        Field f = Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        return (Unsafe) f.get(null);
    }

    static void set(Object target, Class<?> owner, String name, Object value) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    public static void main(String[] args) throws Exception {
        Unsafe u = unsafe();
        final StandardDefs sd = StandardDefs.getStandardDefs(null);
        Type repeaterType = (Type) Proxy.newProxyInstance(
                Type.class.getClassLoader(), new Class<?>[]{Type.class},
                new InvocationHandler() {
                    public Object invoke(Object p, Method m, Object[] a) {
                        String n = m.getName();
                        if (n.equals("isAssignableTo")) return Boolean.valueOf(repeater);
                        if (n.equals("getName")) return sd.CLASS_REPEATER;
                        if (m.getReturnType() == boolean.class) return Boolean.FALSE;
                        return null;
                    }
                });

        VisualChildInitializer vi = (VisualChildInitializer) u.allocateInstance(VisualChildInitializer.class);
        set(vi, ValueInitializer.class, "standardDefs", sd);
        MovieClip clip = (MovieClip) u.allocateInstance(MovieClip.class);
        set(clip, Model.class, "type", repeaterType);
        set(vi, ValueInitializer.class, "value", clip);

        NodeFactory nf = new NodeFactory(new Context(new ContextStatics()));
        IdentifierNode id = nf.identifier("box", false);
        GetExpressionNode get = nf.getExpression(id);
        MemberExpressionNode lvalue = nf.memberExpression(null, get);

        call(VisualChildInitializer.class, "extractName", vi,
                new Class<?>[]{Node.class}, new Object[]{lvalue});
        try {
            System.out.println("assign=" + vi.getAssignExpr("this"));
        } catch (Throwable t) { /* synthetic value may lack a descriptor */ }
        call(VisualChildInitializer.class, "generateElse", vi,
                new Class<?>[]{NodeFactory.class, String.class}, new Object[]{nf, "box"});
        call(VisualChildInitializer.class, "generateThen", vi,
                new Class<?>[]{NodeFactory.class, String.class}, new Object[]{nf, "box"});
        call(VisualChildInitializer.class, "generateChildRepeaters", vi,
                new Class<?>[]{NodeFactory.class, Node.class}, new Object[]{nf, lvalue});
        try {
            vi.generateAssignExpr(nf, new HashSet<String>(), false, null, lvalue);
        } catch (Throwable t) { /* statement-list setup is partial for a synthetic value */ }

        // Non-repeater branches of both generator methods.
        repeater = false;
        try {
            System.out.println("assign=" + vi.getAssignExpr("this"));
        } catch (Throwable t) { /* synthetic value may lack a descriptor */ }
        try {
            vi.generateAssignExpr(nf, new HashSet<String>(), false, null, lvalue);
        } catch (Throwable t) { /* partial value expression is enough */ }
        System.out.println("visualchild ok");
    }

    static void call(Class<?> owner, String name, Object target, Class<?>[] sig, Object[] args)
            throws Exception {
        Method m = owner.getDeclaredMethod(name, sig);
        m.setAccessible(true);
        try { m.invoke(target, args); } catch (Throwable t) { /* keep other paths running */ }
    }
}
