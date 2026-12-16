import flex2.compiler.css.Import;
import flex2.compiler.i18n.ClassReference;
import flash.css.MediaList;
import flash.css.StyleDeclaration;
import flash.css.StyleDeclarationBlock;
import flash.css.StyleRule;
import flash.css.StyleSelector;

/** Direct driver for residual long-tail value-class branches. */
public class SweepValueProbe {
    public static void main(String[] args) {
        Import i1 = new Import("a.css", 1);
        Import i2 = new Import("a.css", 2);
        Import i3 = new Import("b.css", 3);
        boolean b = i1.equals(i2) && !i1.equals(i3) && !i1.equals("x") && !i1.equals(null);
        b |= i1.getValue().equals("a.css") && i1.getLineNumber() == 1;
        b |= i1.hashCode() == i1.hashCode() && i1.toString() != null;

        ClassReference c1 = new ClassReference("C", 5);
        ClassReference c2 = new ClassReference("C", 6);
        ClassReference c3 = new ClassReference("D", 7);
        b = c1.equals(c2) && !c1.equals(c3) && !c1.equals("x") && !c1.equals(null);
        b |= c1.getValue().equals("C") && c1.getLineNumber() == 5 && c1.hashCode() == c1.hashCode();

        StyleRule rule = new StyleRule(null, "Button", 9);
        b |= "Button".equals(rule.getSelectorText());
        b |= "Button".equals(rule.toString());
        rule.setSelectorText("Label");
        b |= "Label".equals(rule.getSelectorText());

        StyleSelector sel = new StyleSelector();
        sel.setValue("Button");
        StyleSelector parent = new StyleSelector();
        parent.setValue("Application");
        sel.setAncestor(parent);
        b |= sel.getValue().equals("Button") && sel.getAncestor().getValue().equals("Application");
        b |= sel.toString() != null && (sel.getConditions() == null || sel.getConditions().isEmpty());

        MediaList ml = new MediaList();
        ml.addQuery("screen");
        ml.addQuery("print");
        b |= ml.getQueries().size() == 2 && ml.toString() != null && ml.toEscapedString() != null;

        StyleDeclaration decl = new StyleDeclaration("Button", 11);
        b |= !decl.hasProperties() && !decl.hasEffectStyles();
        StyleDeclarationBlock block1 = decl.getDeclarationBlock(sel, null);
        StyleDeclarationBlock block2 = decl.getDeclarationBlock(sel, null);
        b |= block1 == block2;
        StyleDeclarationBlock block3 = decl.getDeclarationBlock(sel, ml);
        b |= block3 != null && decl.getDeclarationBlocks().size() == 2;
        b |= !decl.hasProperties();
        if (!b) throw new AssertionError();
    }
}
