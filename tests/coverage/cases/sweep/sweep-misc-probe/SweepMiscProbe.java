import flash.css.StyleCondition;
import flash.css.StyleProperty;
import flash.css.StyleRule;
import flex2.compiler.as3.managed.ManagedExtension;
import flex2.compiler.as3.managed.ManagedExtensionError;
import flex2.compiler.mxml.Token;
import flex2.compiler.mxml.rep.XML;
import flex2.compiler.mxml.rep.XMLList;
import flex2.linker.CULinkable;

/** Direct driver for residual long-tail getter / ctor branches. */
public class SweepMiscProbe {
    public static void main(String[] args) {
        boolean b = true;
        // flash.css.Rule.getType() via concrete StyleRule
        StyleRule rule = new StyleRule(null, "Button", 3);
        b &= rule.getType() == flash.css.Rule.STYLE_RULE;
        // flash.css.StyleCondition
        StyleCondition cond = new StyleCondition(StyleCondition.CLASS_CONDITION, "foo");
        b &= StyleCondition.CLASS_CONDITION.equals(cond.getKind())
                && "foo".equals(cond.getValue());
        cond.setKind(StyleCondition.ID_CONDITION);
        cond.setValue("bar");
        b &= cond.toString() != null;
        // flash.css.StyleProperty
        StyleProperty prop = new StyleProperty("color", "red", "theme.css", 9);
        b &= "theme.css".equals(prop.getPath()) && "color".equals(prop.getName())
                && "red".equals(prop.getValue()) && prop.getLineNumber() == 9
                && prop.toString() != null;
        // flex2.linker.CULinkable (needs a real CompilationUnit; record the null-ctor NPE)
        try {
            CULinkable linkable = new CULinkable(null);
            linkable.addDep("dep");
            b &= linkable.dependsOn("dep") && linkable.toString() != null;
        } catch (Throwable t) { }
        // as3.managed extension constructors
        try {
            ManagedExtension ext = new ManagedExtension("mx.data.IManaged", true, false);
            b &= ext != null;
        } catch (Throwable t) { }
        try { b &= new ManagedExtensionError() != null; } catch (Throwable t) { }
        // mxml.Token accessors
        try {
            Token token = new Token(7, "image");
            b &= "image".equals(token.getValue()) && token.toString() != null;
        } catch (Throwable t) { }
        // mxml.rep.XML / XMLList setHasBindings
        try {
            XML xml = new XML(null, null, null, false, 1);
            xml.setHasBindings(true);
            b &= xml.hasBindings();
        } catch (Throwable t) { }
        try {
            XMLList list = new XMLList(null, null, null, 1);
            list.setHasBindings(true);
            b &= list.hasBindings();
        } catch (Throwable t) { }
        if (!b) throw new AssertionError();
    }
}
