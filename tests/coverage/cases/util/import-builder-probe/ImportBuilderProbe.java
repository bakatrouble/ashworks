import macromedia.asc.embedding.avmplus.ImportBuilder;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.QName;
import macromedia.asc.semantics.TypeValue;
import macromedia.asc.util.Context;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.Namespaces;

/** Direct driver for the avmplus ImportBuilder slot API. */
public class ImportBuilderProbe {
    static void attempt(String label, Runnable r) {
        try { r.run(); }
        catch (Throwable t) { System.out.println(label + ": " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) {
        Context cx = new Context(new ContextStatics());
        final ImportBuilder ib = new ImportBuilder(new QName(cx.publicNamespace(), "probe"));
        final ObjectValue ob = new ObjectValue();
        final Namespaces ns = new Namespaces();
        final TypeValue type = cx.objectType();

        attempt("build", new Runnable() { public void run() { ib.build(cx, ob); } });
        attempt("Variable", new Runnable() { public void run() { ib.Variable(cx, ob); } });
        attempt("Method", new Runnable() { public void run() { ib.Method(cx, ob, "m", ns, false); } });
        attempt("ExplicitVar", new Runnable() { public void run() {
            ib.ExplicitVar(cx, ob, "v", ns, type, -1);
            ib.ExplicitVar(cx, ob, "v2", ns, type, -1, -1, -1);
        }});
        attempt("ExplicitGet", new Runnable() { public void run() {
            ib.ExplicitGet(cx, ob, "g", ns, type, false, false);
            ib.ExplicitGet(cx, ob, "g2", ns, type, false, false, -1, -1, -1);
        }});
        attempt("ExplicitSet", new Runnable() { public void run() {
            ib.ExplicitSet(cx, ob, "s", ns, type, false, false);
            ib.ExplicitSet(cx, ob, "s2", ns, type, false, false, -1, -1, -1);
        }});
        attempt("ExplicitCall", new Runnable() { public void run() {
            ib.ExplicitCall(cx, ob, "c", ns, type, false, false);
            ib.ExplicitCall(cx, ob, "c2", ns, type, false, false, -1, -1, -1);
        }});
        attempt("Name", new Runnable() { public void run() { ib.Name(cx, 0, "n", null); } });

        // intrinsic early-return branches
        ib.is_intrinsic = true;
        attempt("intrinsic Variable", new Runnable() { public void run() { ib.Variable(cx, ob); } });
        attempt("intrinsic Method", new Runnable() { public void run() { ib.Method(cx, ob, "m", ns, false); } });
        attempt("static-semantics ExplicitCall", new Runnable() { public void run() {
            cx.statics.use_static_semantics = true;
            ib.ExplicitCall(cx, ob, "c3", ns, type, false, false);
        }});
    }
}
