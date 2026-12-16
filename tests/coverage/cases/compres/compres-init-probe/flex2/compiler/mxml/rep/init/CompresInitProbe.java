package flex2.compiler.mxml.rep.init;

import flex2.compiler.mxml.lang.StandardDefs;
import macromedia.asc.parser.NodeFactory;

public class CompresInitProbe {
    static class BadName extends NamedInitializer {
        BadName() { super(null, 0, StandardDefs.getStandardDefs("4.0")); }
        public String getName() { return "not-valid"; }
        public String getValueExpr() { return "1"; }
        public flex2.compiler.mxml.reflect.Type getLValueType() { return null; }
    }
    public static void main(String[] args) {
        System.out.println("expr=" + new BadName().generateAssignExpr(new NodeFactory(null),
            new java.util.HashSet<String>(), false, null, null));
    }
}
