import macromedia.asc.embedding.avmplus.ClassBuilder;
import macromedia.asc.embedding.avmplus.Features;
import macromedia.asc.embedding.avmplus.GlobalBuilder;
import macromedia.asc.embedding.avmplus.InstanceBuilder;
import macromedia.asc.parser.AttributeListNode;
import macromedia.asc.parser.IdentifierNode;
import macromedia.asc.parser.StatementListNode;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.semantics.ParameterizedName;
import macromedia.asc.util.ContextStatics;
import macromedia.asc.util.Multinames;
import macromedia.asc.util.Names;
import macromedia.asc.util.Namespaces;
import macromedia.asc.util.ObjectList;
import macromedia.asc.util.ProfileController;

/** Residual AS3 long-tail utility/model paths. */
public class AscLongtailProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        call("multinames", () -> {
            Multinames m = new Multinames();
            Namespaces ns = new Namespaces();
            m.put("a", ns); m.get("a"); m.get("missing");
            m.containsKey("a"); m.containsKey("missing");
            m.containsValue(ns); m.size(); m.keySet(); m.values(); m.entrySet();
            m.firstKey(); m.lastKey(); m.headMap("b"); m.tailMap("a"); m.subMap("a", "z");
            Multinames other = new Multinames();
            other.put("b", ns);
            m.putAll(other);
            m.remove("a"); m.remove("missing"); m.clear();
        });

        call("profile-controller", () -> {
            ProfileController.isInitialized();
            ProfileController.setProfiler("none");
            ProfileController.setProfiler("bad-name");
            ProfileController.newPhase("probe");
            ProfileController.startCPUProfiling(false);
            ProfileController.startAllocationRecording();
            ProfileController.captureSnapshot();
            ProfileController.annotateSnapshot("x", "y");
        });

        call("context-statics", () -> {
            ContextStatics cs = new ContextStatics();
            cs.getNextSlotID();
            ContextStatics.getTargetAVM(0);
            cs.setAbcVersion(16);
            cs.pushExpectedSlotID(5);
            ContextStatics.getRequiredUseNamespaces(0);
            cs.getNamespace("x", (byte) 0);
            cs.removeNamespace("x");
            cs.reuse();
            cs.clear();
            ContextStatics.useVerboseErrors = true;
            ContextStatics.omitTrace = true;
            new ContextStatics();
        });

        call("names", () -> {
            Names n = new Names();
            n.size(); n.dump();
            n.containsKey("x", 0); n.exist("x", 0);
            n.get("x", 0); n.getName(0); n.getNamespace(0);
            n.getSlot(0); n.getType(0); n.hasNext(0);
            Names.getTypeFromKind(0);
            n.get("x", null, 0);
            n.put("x", null, 0, 0);
            n.containsKey("x", 0);
            Names other = new Names();
            n.putAll(other);
            Names.EMPTY_NAMES.size();
        });

        call("parameterized-name", () -> {
            ObjectValue ov = new ObjectValue();
            ParameterizedName p = new ParameterizedName(ov, "name", new ObjectList());
            p.getNamePart(); p.toString(); p.hashCode(); p.equals(p); p.equals("no");
            ParameterizedName q = new ParameterizedName(new ObjectList(), ov, "name");
            q.toString(); q.hashCode();
        });

        call("statement-attribute-nodes", () -> {
            StatementListNode sl = new StatementListNode(new IdentifierNode("item", 0));
            sl.isStatementList(); sl.last(); sl.first(); sl.countVars();
            sl.definesCV(); sl.voidResult(); sl.was_empty = true; sl.has_pragma = true;
            sl.toString(); sl.getGenBits(); sl.getKillBits();
            AttributeListNode al = new AttributeListNode(new IdentifierNode("attr", 0), 1);
            al.isAttribute(); al.isLabel(); al.pos();
            al.hasAttribute("attr"); al.hasUserNamespace();
            al.setUserNamespace(new ObjectValue()); al.getUserNamespace();
            al.toString();
        });

        call("features-and-builders", () -> {
            Features f = new Features();
            f.toString();
            new GlobalBuilder();
            new InstanceBuilder(null);
            new ClassBuilder(null, null, null);
        });

        call("objectvalue", () -> {
            ObjectValue a = new ObjectValue();
            ObjectValue b = new ObjectValue("b", (macromedia.asc.semantics.TypeValue) null);
            ObjectValue c = new ObjectValue("c", (macromedia.asc.semantics.TypeInfo) null);
            ObjectValue d = new ObjectValue((macromedia.asc.semantics.TypeValue) null);
            a.booleanValue(); a.canEarlyBind(); a.compareTo(b);
            a.getNames(); a.getValue(); a.hasValue(); a.toString();
            a.isDynamic(); a.isFinal(); a.getNamespaceKind();
            b.getNames(); c.getNames(); d.getNames();
        });

        System.out.println("asc longtail probe done");
    }
}
