import macromedia.asc.embedding.CompilerHandler;
import macromedia.asc.embedding.avmplus.RuntimeConstants;
import macromedia.asc.parser.IdentifierNode;
import macromedia.asc.parser.UseRoundingNode;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.ObjectValueWrapper;
import macromedia.asc.util.ByteList;
import macromedia.asc.util.NumberUsage;

/** Residual AS3 embedding/parser/type utility paths. */
public class AscEmbedProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        call("runtime-types", () -> {
            int[] types = {
                RuntimeConstants.TYPE_boolean, RuntimeConstants.TYPE_number,
                RuntimeConstants.TYPE_string, RuntimeConstants.TYPE_null,
                RuntimeConstants.TYPE_int, RuntimeConstants.TYPE_double,
                RuntimeConstants.TYPE_type, RuntimeConstants.TYPE_object,
                RuntimeConstants.TYPE_none, RuntimeConstants.TYPE_bool,
                RuntimeConstants.TYPE_void, RuntimeConstants.TYPE_function,
                RuntimeConstants.TYPE_array, RuntimeConstants.TYPE_decimal,
                RuntimeConstants.TYPE_uint, RuntimeConstants.TYPE_xml, 0, 12345
            };
            for (int t : types) RuntimeConstants.typeToString(t);
        });

        call("runtime-ops", () -> {
            for (int slot = -80; slot <= 4; slot++) {
                RuntimeConstants.getUnaryOp(slot);
                RuntimeConstants.getBinaryOp(slot);
            }
            RuntimeConstants.getUnaryOp(1000);
            RuntimeConstants.getBinaryOp(1000);
        });

        call("compiler-handler", () -> {
            CompilerHandler h = new CompilerHandler();
            h.warning("f.as", 1, 2, "msg", "src", 3);
            h.warning("f.as", 1, 2, "msg", "src");
            h.error("f.as", 1, 2, "msg", "src", 3);
            h.error("f.as", 1, 2, "msg", "src");
            h.warning2("f.as", 1, 2, "msg", "src");
            h.error2("f.as", 1, 2, "msg", "src");
            h.findPackage("a.b.C");
            h.loadPackages("f.as");
            h.importFile("f.as");
            h.exit(0);
            ByteList bytes = new ByteList();
            bytes.add((byte) 1);
            h.writeBytes("ignored.swf", bytes);
            h.findFileInclude("dir", "f.as");
        });

        call("objectvaluewrapper", () -> {
            ObjectValueWrapper w = new ObjectValueWrapper(new ObjectValue());
            w.removeName(null, 0, "x", null);
            w.hasName(null, 0, "x", null);
            w.hasNameUnqualified(null, "x", 0);
            w.hasNames(null, 0, "x", null);
            w.get(null, "x", null);
            w.defineName(null, 0, "x", null, 0);
            w.getNamesAndCreate();
            w.defineNames(null, 0, "x", null, 0);
            w.getSlot(null, 0);
            w.getSlotIndex(null, 0, "x", null);
            w.getImplicitIndex(null, 0, 0);
            w.getOverloadIndex(null, 0, null);
            w.getOverloadIndex(null, 0, null, null);
            w.proto();
            w.getType(null);
            w.isDynamic(); w.isFinal();
            w.isInterface(); w.canEarlyBind();
            w.getNames(); w.getValue(); w.setValue("v"); w.hasValue();
            w.booleanValue(); w.setPackage(true); w.isPackage();
        });

        call("useroundingnode", () -> {
            String[] modes = {"HALF_EVEN", "DOWN", "FLOOR", "UP", "CEILING", "HALF_UP", "HALF_DOWN", "OTHER"};
            for (String mode : modes) {
                UseRoundingNode n = new UseRoundingNode(
                    new IdentifierNode("id", 0), new IdentifierNode(mode, 0));
                n.mode = NumberUsage.round_HALF_EVEN;
                n.toString();
            }
            new UseRoundingNode(null, null).toString();
        });

        System.out.println("asc embed probe done");
    }
}
