import macromedia.asc.embedding.avmplus.ClassBuilder;
import macromedia.asc.embedding.avmplus.GlobalBuilder;
import macromedia.asc.embedding.avmplus.InstanceBuilder;
import macromedia.asc.embedding.avmplus.PackageBuilder;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.QName;
import macromedia.asc.semantics.TypeValue;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.Namespaces;
import static macromedia.asc.parser.Tokens.*;

/** Residual avmplus builder paths: PackageBuilder.build delegation,
 *  GlobalBuilder es4_numerics decimal overloads + not-in-package
 *  ExplicitCall, and the single-namespace / intrinsic branches of
 *  InstanceBuilder and ClassBuilder that the flow analyzer never calls
 *  (it always passes a Namespaces set on a non-intrinsic builder). */
public class AscresBuilderProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + t.getMessage()); }
    }

    static Namespaces nsSet(Context cx) {
        Namespaces ns = new Namespaces();
        ns.push_back(cx.publicNamespace());
        return ns;
    }

    public static void main(String[] args) throws Exception {
        ObjectValue.init(); // statics (internalNamespace etc.) the embedding compiler sets up
        final Context cx = new Context(new ContextStatics());
        final Namespaces nss = nsSet(cx);
        final ObjectValue pub = cx.publicNamespace();
        final TypeValue type = cx.objectType();

        call("package-builder-build", () -> {
            PackageBuilder pb = new PackageBuilder(new QName(pub, "probe.pkg"));
            ObjectValue ob = new ObjectValue();
            pb.build(cx, ob);
            System.out.println("package built slots ok");
            System.out.println("package Variable=" + pb.Variable(cx, ob));
            System.out.println("package Method=" + pb.Method(cx, ob, "pm", nss));
            pb.is_intrinsic = true;
            System.out.println("package intrinsic Variable=" + pb.Variable(cx, ob));
        });

        call("global-builder-es4", () -> {
            ContextStatics statics = new ContextStatics();
            statics.es4_numerics = true;
            Context cx4 = new Context(statics);
            GlobalBuilder gb = new GlobalBuilder();
            ObjectValue ob = new ObjectValue();
            gb.build(cx4, ob); // first build: globalPrototype created + initGlobalObject with decimal overloads
            System.out.println("es4 global built");
            GlobalBuilder gb2 = new GlobalBuilder();
            ObjectValue ob2 = new ObjectValue();
            gb2.build(cx4, ob2); // second build: prototype already exists
            System.out.println("es4 global rebuilt");
        });

        call("global-explicit-call", () -> {
            GlobalBuilder gb = new GlobalBuilder(); // is_in_package = false
            ObjectValue ob = new ObjectValue();
            gb.build(cx, ob);
            cx.statics.use_static_semantics = true;
            int id = gb.ExplicitCall(cx, ob, "gfn", nss, type, false, false, -1, 5, 6);
            System.out.println("gfn slot=" + id);
            int id2 = gb.ExplicitCall(cx, ob, "gfn2", nss, type, false, false, -1, -1, -1);
            System.out.println("gfn2 slot=" + id2);
            cx.statics.use_static_semantics = false;
            int id3 = gb.ExplicitCall(cx, ob, "gfn3", nss, type, false, false, -1, 5, -1);
            System.out.println("gfn3 slot=" + id3);
            gb.is_in_package = true;
            int id4 = gb.ExplicitCall(cx, ob, "gfn4", nss, type, false, false, -1, -1, -1);
            System.out.println("gfn4 slot=" + id4);
            System.out.println("global Method inpkg=" + gb.Method(cx, ob, "gm", nss));
            gb.is_in_package = false;
            System.out.println("global Method nopkg=" + gb.Method(cx, ob, "gm2", nss));
        });

        call("instance-builder", () -> {
            QName qn = new QName(pub, "Foo");
            InstanceBuilder ib = new InstanceBuilder(qn);
            ObjectValue ob = new ObjectValue();
            ib.build(cx, ob);
            System.out.println("ib Variable=" + ib.Variable(cx, ob));
            System.out.println("ib Method=" + ib.Method(cx, ob, "im", nss, false));
            System.out.println("ib ExplicitVar ns=" + ib.ExplicitVar(cx, ob, "iv1", pub, type, -1));
            System.out.println("ib ExplicitVar nss=" + ib.ExplicitVar(cx, ob, "iv2", nss, type, -1));
            System.out.println("ib ExplicitVar full=" + ib.ExplicitVar(cx, ob, "iv3", pub, type, -1, -1, -1));
            System.out.println("ib ExplicitVar nssfull=" + ib.ExplicitVar(cx, ob, "iv4", nss, type, -1, -1, -1));
            System.out.println("ib ExplicitGet ns=" + ib.ExplicitGet(cx, ob, "ig1", pub, type, false, false, -1, -1, -1));
            System.out.println("ib ExplicitGet nss=" + ib.ExplicitGet(cx, ob, "ig2", nss, type, false, false, -1, -1, -1));
            System.out.println("ib ExplicitSet ns=" + ib.ExplicitSet(cx, ob, "is1", pub, type, false, false, -1, -1, -1));
            System.out.println("ib ExplicitSet nss=" + ib.ExplicitSet(cx, ob, "is2", nss, type, false, false, -1, -1, -1));
            System.out.println("ib ExplicitCall ns=" + ib.ExplicitCall(cx, ob, "ic1", pub, type, false, false, -1, -1, -1));
            System.out.println("ib ExplicitCall nss=" + ib.ExplicitCall(cx, ob, "ic2", nss, type, false, false, -1, -1, -1));
            ib.ImplicitCall(cx, ob, 36, type, 2, -1, -1);
            System.out.println("ib ImplicitCall ok");
        });

        call("instance-builder-intrinsic", () -> {
            QName qn = new QName(pub, "Bar");
            InstanceBuilder ib = new InstanceBuilder(qn);
            ObjectValue ob = new ObjectValue();
            ib.build(cx, ob);
            ib.is_intrinsic = true;
            System.out.println("ib intrinsic Variable=" + ib.Variable(cx, ob));
            System.out.println("ib intrinsic Method=" + ib.Method(cx, ob, "im", nss, false));
            System.out.println("ib intrinsic ExplicitVar=" + ib.ExplicitVar(cx, ob, "iv", pub, type, -1, -1, -1));
            System.out.println("ib intrinsic ExplicitVarNss=" + ib.ExplicitVar(cx, ob, "ivn", nss, type, -1, -1, -1));
            System.out.println("ib intrinsic ExplicitGet=" + ib.ExplicitGet(cx, ob, "ig", nss, type, false, false, -1, -1, -1));
            System.out.println("ib intrinsic ExplicitSet=" + ib.ExplicitSet(cx, ob, "is", nss, type, false, false, -1, -1, -1));
            System.out.println("ib intrinsic ExplicitCall=" + ib.ExplicitCall(cx, ob, "ic", nss, type, false, false, -1, -1, -1));
            InstanceBuilder ib2 = new InstanceBuilder(qn);
            ib2.basebui = ib; // intrinsic basebuilder branch
            ObjectValue ob2 = new ObjectValue();
            ib2.build(cx, ob2);
            System.out.println("ib base-intrinsic ExplicitGet=" + ib2.ExplicitGet(cx, ob2, "bg", pub, type, false, false, -1, -1, -1));
            System.out.println("ib base-intrinsic ExplicitVar=" + ib2.ExplicitVar(cx, ob2, "bv", pub, type, -1, -1, -1));
            System.out.println("ib base-intrinsic ExplicitCall=" + ib2.ExplicitCall(cx, ob2, "bc", pub, type, false, false, -1, -1, -1));
        });

        call("class-builder", () -> {
            QName qn = new QName(pub, "Baz");
            ClassBuilder cb = new ClassBuilder(qn, null, null);
            ObjectValue ob = new ObjectValue();
            cb.build(cx, ob);
            System.out.println("cb Variable=" + cb.Variable(cx, ob));
            System.out.println("cb Method=" + cb.Method(cx, ob, "cm", nss, false));
            System.out.println("cb ExplicitVar ns=" + cb.ExplicitVar(cx, ob, "cv1", pub, type, -1));
            System.out.println("cb ExplicitVar nsfull=" + cb.ExplicitVar(cx, ob, "cv2", pub, type, -1, -1, -1));
            System.out.println("cb ExplicitVar nss=" + cb.ExplicitVar(cx, ob, "cv3", nss, type, -1));
            System.out.println("cb ExplicitVar nssfull=" + cb.ExplicitVar(cx, ob, "cv4", nss, type, -1, -1, -1));
            int cgId = cb.ExplicitGet(cx, ob, "cg", nss, type, false, false);
            System.out.println("cb ExplicitGet=" + cgId);
            cb.ImplicitCall(cx, ob, cgId, type, 2, -1, -1);
            System.out.println("cb ImplicitCall ok");
            System.out.println("cb ExplicitSet ns=" + cb.ExplicitSet(cx, ob, "cs1", pub, type, false, false, -1));
            System.out.println("cb ExplicitSet nss=" + cb.ExplicitSet(cx, ob, "cs2", nss, type, false, false, -1));
            System.out.println("cb ExplicitCall=" + cb.ExplicitCall(cx, ob, "cc", nss, type, false, false, -1, -1, -1));
        });

        call("class-builder-intrinsic", () -> {
            QName qn = new QName(pub, "Qux");
            ClassBuilder cb = new ClassBuilder(qn, null, null);
            ObjectValue ob = new ObjectValue();
            cb.build(cx, ob);
            cb.is_intrinsic = true;
            System.out.println("cb intrinsic Variable=" + cb.Variable(cx, ob));
            System.out.println("cb intrinsic Method=" + cb.Method(cx, ob, "cm", nss, false));
            System.out.println("cb intrinsic Method arg=" + cb.Method(cx, ob, "cm2", nss, true));
            System.out.println("cb intrinsic ExplicitVar=" + cb.ExplicitVar(cx, ob, "cv", pub, type, -1, -1, -1));
            System.out.println("cb intrinsic ExplicitVarNss=" + cb.ExplicitVar(cx, ob, "cvn", nss, type, -1, -1, -1));
            System.out.println("cb intrinsic ExplicitGet=" + cb.ExplicitGet(cx, ob, "cg", nss, type, false, false, -1, -1, -1));
            System.out.println("cb intrinsic ExplicitSet=" + cb.ExplicitSet(cx, ob, "cs", nss, type, false, false, -1, -1, -1));
            System.out.println("cb intrinsic ExplicitCall=" + cb.ExplicitCall(cx, ob, "cc", nss, type, false, false, -1, -1, -1));
            ClassBuilder cb2 = new ClassBuilder(qn, null, null);
            cb2.basebui = cb;
            ObjectValue ob2 = new ObjectValue();
            cb2.build(cx, ob2);
            System.out.println("cb base-intrinsic ExplicitVar=" + cb2.ExplicitVar(cx, ob2, "bv", pub, type, -1, -1, -1));
            System.out.println("cb base-intrinsic ExplicitCall=" + cb2.ExplicitCall(cx, ob2, "bc", nss, type, false, false, -1, -1, -1));
        });

        System.out.println("ascres builder probe done");
    }
}
