import macromedia.asc.parser.MetaDataNode;
import macromedia.asc.parser.LiteralArrayNode;
import macromedia.asc.parser.ArgumentListNode;
import macromedia.asc.semantics.MetaData;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.ObjectValueWrapper;
import macromedia.asc.semantics.QName;
import macromedia.asc.semantics.TypeValue;
import macromedia.asc.semantics.VariableSlot;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.ByteList;
import macromedia.asc.util.Namespaces;
import static macromedia.asc.parser.Tokens.*;

/** Residual macromedia.asc.semantics paths: Slot dispatch/implicit/version,
 *  VariableSlot method-name/decl-style stubs, TypeValue printable/copy and
 *  redefinition, ObjectValueWrapper value delegation (each call isolated so
 *  one failure cannot mask the rest, unlike the earlier resid probe). */
public class AscresSlotProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static class DummyBuilder extends macromedia.asc.semantics.Builder {
        public void build(Context c, ObjectValue o) {}
    }

    public static void main(String[] args) throws Exception {
        final Context cx = new Context(new ContextStatics());
        final TypeValue intType = cx.intType();

        call("variable-slot", () -> {
            VariableSlot vs = new VariableSlot(intType, 1, 7);
            System.out.println("varindex=" + vs.getVarIndex());
            vs.setVarIndex(9);
            System.out.println("varindex2=" + vs.getVarIndex());
            vs.setMethodName("myMethod");
            System.out.println("methodName=" + vs.getMethodName());
            VariableSlot bare = new VariableSlot(intType, 2, 0);
            System.out.println("bareMethodName=[" + bare.getMethodName() + "]");
            System.out.println("declStyles=" + vs.getDeclStyles());
            vs.addDeclStyle(1);
            vs.setMethodID(-1);
            System.out.println("methodID=" + vs.getMethodID());
            System.out.println("initValue=" + vs.getInitializerValue() + " value=" + vs.getValue());
        });
        call("variable-slot-setdeclstyles-throws", () -> {
            new VariableSlot(intType, 3, 0).setDeclStyles(new ByteList());
        });
        call("variable-slot-setmethodid-throws", () -> {
            new VariableSlot(intType, 4, 0).setMethodID(5);
        });

        call("slot-version", () -> {
            VariableSlot vs = new VariableSlot(intType, 5, 0);
            vs.setVersion((byte) 3);
            System.out.println("version=" + vs.getVersion());
            vs.setBaseNode(new macromedia.asc.parser.IdentifierNode("base", 0));
            System.out.println("baseNode=" + vs.getBaseNode());
        });
        call("slot-implicit-default", () -> {
            VariableSlot vs = new VariableSlot(intType, 13, 0);
            vs.implicit(999, 5); // switch default (line 222)
            System.out.println("implies default=" + vs.implies(cx, 999)); // line 238
        });
        call("slot-binary-dispatch-null", () -> {
            VariableSlot vs = new VariableSlot(intType, 14, 0);
            vs.overload(intType, cx.stringType(), 501);
            System.out.println("null dispatch=" + vs.dispatch(cx, null, cx.stringType())); // internalError line 322
        });
        call("methodslot-initializer", () -> {
            macromedia.asc.semantics.MethodSlot ms = new macromedia.asc.semantics.MethodSlot(intType, 1);
            ms.setValue(new ObjectValue());
            System.out.println("methodslot init=" + ms.getInitializerValue());
        });

        call("slot-implicit-implies", () -> {
            VariableSlot vs = new VariableSlot(intType, 6, 0);
            vs.implicit(EMPTY_TOKEN, 11);
            vs.implicit(NEW_TOKEN, 22);
            System.out.println("implies call=" + vs.implies(cx, EMPTY_TOKEN)
                + " construct=" + vs.implies(cx, NEW_TOKEN));
            VariableSlot bare = new VariableSlot(intType, 7, 0);
            System.out.println("bare implies=" + bare.implies(cx, EMPTY_TOKEN) + "/" + bare.implies(cx, NEW_TOKEN));
        });

        call("slot-unary-dispatch", () -> {
            VariableSlot vs = new VariableSlot(intType, 8, 0);
            System.out.println("empty dispatch=" + vs.dispatch(cx, intType));
            vs.overload(intType, 101);
            System.out.println("equal dispatch=" + vs.dispatch(cx, intType));
            // Compatible-but-not-equal candidates: three distinct named types
            // sharing type_id 77, so isCompatible (type_id bitwise AND) holds
            // while equals (by name) does not. One candidate returns its index
            // (found branch); two candidates collapse to 0.
            TypeValue tA = TypeValue.defineTypeValue(cx, new DummyBuilder(),
                new QName(cx.publicNamespace(), "DispA"), 77);
            TypeValue tB = TypeValue.defineTypeValue(cx, new DummyBuilder(),
                new QName(cx.publicNamespace(), "DispB"), 77);
            TypeValue tC = TypeValue.defineTypeValue(cx, new DummyBuilder(),
                new QName(cx.publicNamespace(), "DispC"), 77);
            VariableSlot single = new VariableSlot(intType, 10, 0);
            single.overload(tA, 301);
            System.out.println("single compat=" + single.dispatch(cx, tC));
            VariableSlot compat = new VariableSlot(intType, 9, 0);
            compat.overload(tA, 201);
            compat.overload(tB, 202);
            System.out.println("two compat=" + compat.dispatch(cx, tC));
        });

        call("slot-binary-dispatch", () -> {
            TypeValue strType = cx.stringType();
            VariableSlot vs = new VariableSlot(intType, 11, 0);
            vs.overload(intType, strType, 401);
            System.out.println("binary hit=" + vs.dispatch(cx, intType, strType));
            System.out.println("binary miss=" + vs.dispatch(cx, strType, intType));
            System.out.println("binary miss again=" + vs.dispatch(cx, strType, intType));
            System.out.println("binary newtype=" + vs.dispatch(cx, cx.booleanType(), intType));
        });

        call("slot-metadata", () -> {
            VariableSlot vs = new VariableSlot(intType, 12, 0);
            vs.addMetadata((MetaData) null);
            MetaDataNode mn = new MetaDataNode(new LiteralArrayNode(new ArgumentListNode(null, 0)));
            mn.setId("Bindable");
            vs.addMetadata(mn);
            System.out.println("metadata=" + vs.getMetadata());
            MetaData md = new MetaData();
            vs.addMetadata(md);
            System.out.println("metadata2 size=" + vs.getMetadata().size());
        });

        call("typevalue-printable-copy", () -> {
            QName qn = new QName(cx.publicNamespace(), "ProbeType");
            TypeValue tv = TypeValue.defineTypeValue(cx, new DummyBuilder(), qn, 0);
            System.out.println("printable=" + tv.getPrintableName());
            // redefine same fullname: exercises defineTypeValue lines 84/88
            // (clearing default/explicit typeinfos of the existing type).
            tv.getDefaultTypeInfo();
            System.out.println("isDynamic=" + tv.isDynamic());
            try { tv.getTypeInfo(true); tv.getTypeInfo(false); } catch (Throwable t) { System.out.println("explicit TI skip"); }
            // getTypeInfo(false) needs a prototype; seed the private field directly
            // so the redefinition clearInstance branch (line 84) executes.
            try {
                java.lang.reflect.Field f = TypeValue.class.getDeclaredField("explicit_nonnullable_typeinfo");
                f.setAccessible(true);
                f.set(tv, new macromedia.asc.semantics.TypeInfo(tv, false, false));
            } catch (Throwable t) { System.out.println("seed explicit TI skip " + t); }
            TypeValue again = TypeValue.defineTypeValue(cx, new DummyBuilder(), qn, 0);
            System.out.println("redefined printable=" + again.getPrintableName());
        });
        // copyType() dereferences the (null) prototype of a bare defineTypeValue
        // type and throws; the call lines still execute.
        call("typevalue-copy", () -> {
            QName qn = new QName(cx.publicNamespace(), "ProbeType2");
            TypeValue tv = TypeValue.defineTypeValue(cx, new DummyBuilder(), qn, 0);
            System.out.println("copy=" + tv.copyType().getPrintableName());
        });

        call("typevalue-parameterized", () -> {
            // Vector.<int>-style parameterized name through the public factory.
            macromedia.asc.util.ObjectList<macromedia.asc.semantics.TypeValue> targs =
                new macromedia.asc.util.ObjectList<macromedia.asc.semantics.TypeValue>();
            targs.push_back(intType);
            macromedia.asc.semantics.ParameterizedName pname =
                new macromedia.asc.semantics.ParameterizedName(
                    cx.publicNamespace(), "Vector", targs);
            TypeValue tv = TypeValue.getTypeValue(cx, pname);
            System.out.println("param type=" + tv);
            // resolve() first: indexed_type is set and resolved=false, so the
            // parameterized branch (366-370) runs instantiateParameterizedType.
            java.lang.reflect.Method r = TypeValue.class.getDeclaredMethod("resolve", Context.class);
            r.setAccessible(true);
            System.out.println("resolve=" + r.invoke(tv, cx));
            java.lang.reflect.Method m = TypeValue.class.getDeclaredMethod(
                "instantiateParameterizedType", Context.class,
                macromedia.asc.semantics.ParameterizedName.class);
            m.setAccessible(true);
            Object inst = m.invoke(null, cx, pname); // now resolved: line 389 early return
            System.out.println("instantiated=" + inst);
            System.out.println("resolve again=" + r.invoke(tv, cx)); // already-resolved line 362
        });

        // ObjectValueWrapper: one isolated call per method (the resid probe
        // chained them in one lambda, so an early throw masked the rest).
        final ObjectValueWrapper w = new ObjectValueWrapper(new ObjectValue());
        call("ovw-setpackage", () -> { w.setPackage(true); System.out.println("isPackage=" + w.isPackage()); });
        call("ovw-setvalue", () -> { w.setValue("hello"); System.out.println("value=" + w.getValue() + " has=" + w.hasValue()); });
        call("ovw-boolean", () -> System.out.println("bool=" + w.booleanValue()));
        call("ovw-canearlybind", () -> System.out.println("early=" + w.canEarlyBind()));
        call("ovw-getnames", () -> System.out.println("names=" + w.getNames()));
        call("ovw-isfinal", () -> System.out.println("final=" + w.isFinal()));
        call("ovw-isinterface", () -> System.out.println("iface=" + w.isInterface()));
        call("ovw-getimplicit", () -> System.out.println("implicit=" + w.getImplicitIndex(cx, 0, 0)));
        call("ovw-getoverload1", () -> System.out.println("overload=" + w.getOverloadIndex(cx, 0, null)));
        call("ovw-getoverload2", () -> System.out.println("overload2=" + w.getOverloadIndex(cx, 0, null, null)));
        call("ovw-definenames", () -> { w.defineNames(cx, 0, "x", null, 0); System.out.println("defined"); });
        call("ovw-proto-type", () -> System.out.println("proto=" + w.proto() + " type=" + w.getType(cx) + " dyn=" + w.isDynamic()));

        // ObjectValue init-only-view residuals (hasName/hasNameUnqualified/
        // hasNames early returns, setInitOnly, getNamesAndCreate, addSlot,
        // compareTo, isConfigNS).
        call("objectvalue-residuals", () -> {
            ObjectValue ov = new ObjectValue();
            ov.setInitOnly(true);
            System.out.println("initOnly=" + ov.isInitOnly()
                + " hasName=" + ov.hasName(cx, GET_TOKEN, "x", null)
                + " hasUnqual=" + ov.hasNameUnqualified(cx, "x", GET_TOKEN)
                + " hasNames=" + ov.hasNames(cx, GET_TOKEN, "x", null)
                + " hasNameSet=" + ov.hasName(cx, SET_TOKEN, "x", null));
            ov.setInitOnly(false);
            System.out.println("namesCreated=" + (ov.getNamesAndCreate() != null));
            ov.addSlot(new VariableSlot(intType, 1, 0));
            System.out.println("isConfigNS=" + ov.isConfigNS());
            ObjectValue a = new ObjectValue("aaa", (TypeValue) null);
            ObjectValue b = new ObjectValue("zzz", (TypeValue) null);
            System.out.println("cmp a<b=" + a.compareTo(b) + " b>a=" + b.compareTo(a) + " self=" + a.compareTo(a)
                + " other=" + a.compareTo("not-an-objectvalue")); // line 810 else branch
            // get() protected-qualifier base walk (line 493)
            ObjectValue base = new ObjectValue();
            base.getNamesAndCreate();
            ObjectValue child = new ObjectValue();
            child.setProtectedNamespaces(cx.publicNamespace(), cx.publicNamespace());
            child.addBaseObj(base);
            try { System.out.println("child get=" + child.get(cx, "missing", cx.publicNamespace())); }
            catch (Throwable t) { System.out.println("child get skip " + t.getClass().getSimpleName()); }
            ObjectValue.ObjectValueCompare cmp = new ObjectValue.ObjectValueCompare();
            System.out.println("cmpCompare=" + cmp.compare(a, b) + " eqSelf=" + cmp.equals(cmp)
                + " eqOther=" + cmp.equals(new ObjectValue.ObjectValueCompare()) + " eqStr=" + cmp.equals("x"));
        });

        // ObjectValueWrapper over a real slotted object (valid slot indexes so
        // getOverloadIndex/defineNames reach their return lines).
        call("ovw-real-slots", () -> {
            ObjectValue.init();
            macromedia.asc.embedding.avmplus.InstanceBuilder ib =
                new macromedia.asc.embedding.avmplus.InstanceBuilder(
                    new QName(cx.publicNamespace(), "WrapFoo"));
            ObjectValue ob = new ObjectValue();
            ib.build(cx, ob);
            Namespaces nss = new Namespaces();
            nss.push_back(cx.publicNamespace());
            int vid = ib.ExplicitVar(cx, ob, "wvar", nss, intType, -1);
            ObjectValueWrapper rw = new ObjectValueWrapper(ob);
            System.out.println("rw get=" + rw.get(cx, "wvar", cx.publicNamespace())
                + " has=" + rw.hasName(cx, GET_TOKEN, "wvar", cx.publicNamespace())
                + " hasUnqual=" + rw.hasNameUnqualified(cx, "wvar", GET_TOKEN)
                + " names=" + rw.getNamesAndCreate());
            System.out.println("rw slot=" + rw.getSlot(cx, vid)
                + " idx=" + rw.getSlotIndex(cx, GET_TOKEN, "wvar", cx.publicNamespace())
                + " implicit=" + rw.getImplicitIndex(cx, vid, EMPTY_TOKEN)
                + " overload=" + rw.getOverloadIndex(cx, vid, intType)
                + " overload2=" + rw.getOverloadIndex(cx, vid, intType, intType));
            rw.defineName(cx, GET_TOKEN, "wvar2", cx.publicNamespace(), vid);
            rw.defineNames(cx, GET_TOKEN, "wvar3", nss, vid);
            rw.removeName(cx, GET_TOKEN, "wvar2", cx.publicNamespace());
            System.out.println("rw define/remove ok");
        });

        System.out.println("ascres slot probe done");
    }
}
