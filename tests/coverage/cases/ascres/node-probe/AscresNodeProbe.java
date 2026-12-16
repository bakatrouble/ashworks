import macromedia.asc.parser.*;
import macromedia.asc.semantics.ReferenceValue;
import macromedia.asc.semantics.Value;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

/** Residual macromedia.asc.parser node paths: evaluate() delegation for the
 *  node types the mxmlc pipeline never evaluates directly, plus their
 *  toString/voidResult/canonical-string residuals. A Proxy Evaluator returns
 *  a sentinel Value and toggles checkFeature, so both evaluate branches run
 *  without a full FlowAnalyzer. */
public class AscresNodeProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static final boolean[] feature = { true };
    static final Value SENTINEL = new Value() {};

    static Evaluator fakeEvaluator() {
        InvocationHandler h = (proxy, method, a) -> {
            if (method.getName().equals("checkFeature")) return feature[0];
            if (method.getName().equals("evaluate")) return SENTINEL;
            Class<?> r = method.getReturnType();
            if (r == boolean.class) return false;
            if (r == int.class) return 0;
            return null;
        };
        return (Evaluator) Proxy.newProxyInstance(
            AscresNodeProbe.class.getClassLoader(), new Class<?>[] { Evaluator.class }, h);
    }

    static void evalBoth(String label, Context cx, Evaluator ev, Node n) {
        feature[0] = true;
        Object v = n.evaluate(cx, ev);
        feature[0] = false;
        Object v2 = n.evaluate(cx, ev);
        feature[0] = true;
        System.out.println(label + " eval=" + (v == SENTINEL) + "/" + (v2 == null) + " str=" + n.toString());
    }

    public static void main(String[] args) throws Exception {
        final Context cx = new Context(new ContextStatics());
        final Evaluator ev = fakeEvaluator();
        final IdentifierNode id = new IdentifierNode("id", 0);
        final LiteralNumberNode num = new LiteralNumberNode("42");
        final LiteralStringNode str = new LiteralStringNode("s");

        call("box-node", () -> {
            BoxNode b = new BoxNode(num, null);
            evalBoth("box", cx, ev, b);
            System.out.println("box isLitInt=" + b.isLiteralInteger());
            b.voidResult();
            BoxNode b2 = new BoxNode(id, null);
            evalBoth("box2", cx, ev, b2);
            System.out.println("box2 isLitInt=" + b2.isLiteralInteger());
            b2.voidResult();
        });

        call("rest-pragma-paren", () -> {
            evalBoth("rest", cx, ev, new RestExpressionNode(id));
            ListNode list = new ListNode(null, id, 0);
            evalBoth("pragma", cx, ev, new PragmaNode(list));
            ParenExpressionNode pe = new ParenExpressionNode(id, 0);
            evalBoth("paren", cx, ev, pe);
            pe.voidResult();
            ParenListExpressionNode ple = new ParenListExpressionNode(new ListNode(null, id, 0));
            evalBoth("parenlist", cx, ev, ple);
            ple.voidResult();
            System.out.println("parenlist isList=" + ple.isListExpression());
            ParenListExpressionNode ple2 = new ParenListExpressionNode(id);
            System.out.println("parenlist2 isList=" + ple2.isListExpression());
        });

        call("type-expression", () -> {
            TypeExpressionNode t = new TypeExpressionNode(id, true, true);
            evalBoth("typexpr", cx, ev, t);
            t.voidResult();
            System.out.println("hasAttr=" + t.hasAttribute("id") + " side=" + t.hasSideEffect() + " lval=" + t.isLValue());
            System.out.println("debugstr=" + t.toString());
            System.out.println("canon=" + t.toCanonicalString(cx, new StringBuilder()));
            TypeExpressionNode empty = new TypeExpressionNode(null, false, false);
            System.out.println("canon-empty=" + empty.toCanonicalString(cx, new StringBuilder()).length());
        });

        call("comment-package", () -> {
            CommentNode c = new CommentNode("// hi", 1);
            System.out.println("comment=" + c.toString() + " type=" + c.getType());
            PackageNameNode p1 = new PackageNameNode((LiteralStringNode) null, 0);
            evalBoth("pkgname-null", cx, ev, p1);
            PackageNameNode p2 = new PackageNameNode(str, 0);
            evalBoth("pkgname-url", cx, ev, p2);
        });

        call("function-signature", () -> {
            ParameterListNode params = new ParameterListNode(null, new ParameterNode(0, id, null, null), 0);
            FunctionSignatureNode sig = new FunctionSignatureNode(params, id);
            evalBoth("sig-result", cx, ev, sig);
            System.out.println("sig size=" + sig.size());
            System.out.println("sig canon=" + sig.toCanonicalString(cx, new StringBuilder()));
            ListNode inits = new ListNode(null, id, 0);
            FunctionSignatureNode ctorSig = new FunctionSignatureNode(params, inits);
            evalBoth("sig-ctor", cx, ev, ctorSig);
            System.out.println("ctor canon=" + ctorSig.toCanonicalString(cx, new StringBuilder()));
            FunctionSignatureNode noParams = new FunctionSignatureNode(null, (Node) null);
            System.out.println("sig noparams canon=" + noParams.toCanonicalString(cx, new StringBuilder())
                + " size=" + noParams.size());
            noParams.void_anno = true;
            System.out.println("sig void canon=" + noParams.toCanonicalString(cx, new StringBuilder()));
        });

        call("parameter-list-canonical", () -> {
            ParameterNode pNum = new ParameterNode(0, new IdentifierNode("a", 0), id, new LiteralNumberNode("3"));
            ParameterNode pStr = new ParameterNode(0, new IdentifierNode("b", 0), id, new LiteralStringNode("x<y"));
            ParameterNode pNull = new ParameterNode(0, new IdentifierNode("c", 0), id, new LiteralNullNode());
            ParameterNode pBool = new ParameterNode(0, new IdentifierNode("d", 0), id, new LiteralBooleanNode(true));
            ParameterNode pOther = new ParameterNode(0, new IdentifierNode("e", 0), id, id);
            ParameterNode pNone = new ParameterNode(0, new IdentifierNode("f", 0), null, null);
            RestParameterNode pRest = new RestParameterNode(new ParameterNode(0, new IdentifierNode("g", 0), id, null));
            ParameterListNode pl = new ParameterListNode(null, pNum, 0);
            pl.items.add(pStr); pl.items.add(pNull); pl.items.add(pBool);
            pl.items.add(pOther); pl.items.add(pNone); pl.items.add(pRest);
            evalBoth("paramlist", cx, ev, pl);
            try {
                pNum.ref = new ReferenceValue(cx, null, "a", cx.publicNamespace());
            } catch (Throwable t) { System.out.println("ref setup skip " + t); }
            System.out.println("canon=" + pl.toCanonicalString(cx, new StringBuilder()));
            // typed parameters: typeref set so param_types branch runs getRefName
            try {
                ReferenceValue tv = new ReferenceValue(cx, null, "int", cx.publicNamespace());
                pNum.typeref = tv;
            } catch (Throwable t) { System.out.println("typeref setup skip " + t); }
            System.out.println("canon2=" + pl.toCanonicalString(cx, new StringBuilder()));
        });

        call("member-expression", () -> {
            GetExpressionNode get = new GetExpressionNode(new IdentifierNode("field", 0));
            evalBoth("getexpr", cx, ev, get);
            System.out.println("get isLValue=" + get.isLValue());
            MemberExpressionNode m = new MemberExpressionNode(id, get, 0);
            evalBoth("member", cx, ev, m);
            m.setOrigToken(7);
            System.out.println("origToken=" + m.getOrigToken() + " isLabel=" + m.isLabel() + " isLValue=" + m.isLValue());
            MemberExpressionNode bare = new MemberExpressionNode(null, get, 0);
            System.out.println("bare isLabel=" + bare.isLabel() + " hasAttr=" + bare.hasAttribute("field"));
            m.voidResult();
        });

        call("expression-statement", () -> {
            ExpressionStatementNode es = new ExpressionStatementNode(id);
            evalBoth("exprstmt", cx, ev, es);
            es.expectedType(null);
            System.out.println("debugstr=" + es.toString());
            System.out.println("killbits=" + es.getKillBits() + " genbits=" + es.getGenBits());
            // getKillBits ref/slot branch (line 76): ref with a slot whose defBits is null.
            ExpressionStatementNode es2 = new ExpressionStatementNode(id);
            es2.ref = new ReferenceValue(cx, null, "_cv", cx.publicNamespace());
            es2.ref.slot = new macromedia.asc.semantics.VariableSlot(cx.objectType(), 1, 0);
            System.out.println("killbits-ref=" + es2.getKillBits());
        });

        call("use-pragmas", () -> {
            evalBoth("usepragma", cx, ev, new UsePragmaNode(id, num));
            UsePrecisionNode up = new UsePrecisionNode(id, new LiteralNumberNode("12"));
            evalBoth("useprecision", cx, ev, up);
            System.out.println("precision=" + up.precision);
            UsePrecisionNode up2 = new UsePrecisionNode(id, id);
            evalBoth("useprecision-default", cx, ev, up2);
            System.out.println("precision2=" + up2.precision);
            UseNumericNode un = new UseNumericNode(id, num, 3);
            evalBoth("usenumeric", cx, ev, un);
            UseNumericNode un0 = new UseNumericNode(id, num, 0);
            System.out.println("numeric0=" + un0.toString() + " numeric3=" + un.toString());
            UseRoundingNode ur = new UseRoundingNode(id, new IdentifierNode("HALF_UP", 0));
            evalBoth("userounding", cx, ev, ur);
            System.out.println("rounding=" + ur.toString());
            // every mode-string branch of the UseRoundingNode constructor (41-59)
            for (String mode : new String[] { "HALF_EVEN", "DOWN", "FLOOR", "UP", "CEILING", "HALF_DOWN", "OTHER" }) {
                UseRoundingNode u = new UseRoundingNode(id, new IdentifierNode(mode, 0));
                System.out.println("mode " + mode + "=" + u.mode + " " + u.toString());
            }
        });

        call("parameter-nodes", () -> {
            evalBoth("paramnode", cx, ev, new ParameterNode(0, id, null, null));
            evalBoth("restparam", cx, ev, new RestParameterNode(new ParameterNode(0, id, null, null)));
        });

        // Value base-class residuals via a plain anonymous subclass (no overrides).
        call("value-base", () -> {
            Value v = new Value() {};
            System.out.println("bool=" + v.booleanValue() + " has=" + v.hasValue()
                + " isref=" + v.isReference() + " str=[" + v.toString() + "]"
                + " typeid=" + v.getTypeId() + " printable=[" + v.getPrintableName() + "]"
                + " getType=" + v.getType(cx) + " getValueIsSelf=" + (v.getValue(cx) == v));
        });

        System.out.println("ascres node probe done");
    }
}
