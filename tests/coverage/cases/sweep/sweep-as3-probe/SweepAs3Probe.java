import flex2.compiler.as3.binding.ClassInfo;
import flex2.compiler.as3.reflect.MetaData;
import flex2.compiler.util.QName;
import macromedia.asc.parser.MetaDataEvaluator.KeyValuePair;
import macromedia.asc.parser.MetaDataEvaluator.KeylessValue;
import macromedia.asc.semantics.Value;

/** Direct driver for residual AS3 reflection/binding value-class branches. */
public class SweepAs3Probe {
    public static void main(String[] args) {
        macromedia.asc.semantics.MetaData node = new macromedia.asc.semantics.MetaData();
        node.id = "Bindable";
        node.values = new Value[] {
            new KeyValuePair("key", "val"),
            new KeylessValue("plain"),
            null
        };
        MetaData md = new MetaData(node);
        boolean b = "Bindable".equals(md.getID()) && md.count() == 3;
        b &= "key".equals(md.getKey(0));       // KeyValuePair key
        b &= md.getKey(1) == null;             // KeylessValue -> null
        b &= md.getKey(2) == null;             // other -> null (line 72)
        b &= "val".equals(md.getValue(0));     // KeyValuePair value
        b &= "plain".equals(md.getValue(1));   // KeylessValue value
        b &= md.getValue(2) == null;           // other -> null (line 107)
        b &= "val".equals(md.getValue("key"));
        b &= md.getValue("absent") == null;
        b &= md.getValueMap().size() == 1;
        try { md.getKey(-1); b = false; } catch (ArrayIndexOutOfBoundsException e) { }
        try { md.getValue(-1); b = false; } catch (ArrayIndexOutOfBoundsException e) { }

        ClassInfo ci = new ClassInfo("com.foo.Widget");
        b &= "com.foo.Widget".equals(ci.getClassName());
        ci.addSkinPart("label", Boolean.TRUE);
        ci.addSkinPart("icon", Boolean.FALSE);
        b &= ci.getSkinParts(Boolean.TRUE) != null;
        b &= ci.getSkinParts(Boolean.FALSE) != null;
        ci.addVariable(new QName("count"));
        b &= ci.definesVariable("count");
        b &= ci.getImports() != null && ci.getFunctionNames() != null;
        if (!b) throw new AssertionError();
    }
}
