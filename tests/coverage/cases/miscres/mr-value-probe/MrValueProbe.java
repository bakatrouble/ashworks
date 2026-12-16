import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;

import flash.css.StyleCondition;
import flash.css.StyleRule;
import flash.css.StyleSheet;
import flash.graphics.images.JPEGImage;
import flash.swf.SwfFormatException;
import flash.swf.SwfUtils;
import flash.swf.Tag;
import flash.swf.TagHandler;
import flash.util.Base64;
import flash.util.StringJoiner;

import flex2.compiler.as3.binding.ArrayElementWatcher;
import flex2.compiler.as3.binding.DataBindingInfo;
import flex2.compiler.as3.binding.InterfaceInfo;
import flex2.compiler.as3.binding.XMLWatcher;
import flex2.compiler.config.SystemPropertyConfigurator;
import flex2.compiler.mxml.InvalidStateAttributeUsage;
import flex2.compiler.mxml.InvalidStateSpecificValue;
import flex2.compiler.mxml.Token;
import flex2.compiler.util.MxmlCommentUtil;

import macromedia.asc.util.DenselyPackedDecimal;
import macromedia.asc.util.IntegerPool;
import macromedia.asc.util.NumericConversions;
import macromedia.asc.util.StringPrintWriter;

public class MrValueProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static class SimpleTag extends Tag {
        private final Tag ref;
        SimpleTag(int code, Tag ref) { super(code); this.ref = ref; }
        public void visit(TagHandler h) { }
        protected Tag getSimpleReference() { return ref; }
    }

    public static void main(String[] args) throws Exception {
        // StringJoiner: implicit ctor + all join overloads/arms
        t(() -> new StringJoiner());
        t(() -> StringJoiner.join(new Object[] {"a", "b", "c"}, ","));
        t(() -> StringJoiner.join(new Object[] {"a", "b"}, null));
        t(() -> StringJoiner.join(new Object[] {"a", "b"}, ",", new StringJoiner.ItemQuoter()));
        t(() -> StringJoiner.join(new Object[0], ","));
        t(() -> StringJoiner.join(Arrays.asList("x", "y"), "-"));
        t(() -> StringJoiner.join(Arrays.asList("x", "y"), null, new StringJoiner.ItemQuoter()));
        Map<String, String> m = new HashMap<String, String>();
        m.put("k", "v");
        t(() -> StringJoiner.join(m.entrySet(), ",", new StringJoiner.MapEntryItemWithColon()));
        t(() -> StringJoiner.join(m.entrySet(), ",", new StringJoiner.MapEntryItemWithEquals()));

        // utility-class ctors and no-arg exception ctor
        t(() -> new SwfUtils());
        t(() -> new SwfFormatException());
        t(() -> new SwfFormatException("fmt"));
        t(() -> new IntegerPool());
        t(() -> new DenselyPackedDecimal());
        t(() -> new NumericConversions());
        t(() -> new SystemPropertyConfigurator());
        t(() -> new MxmlCommentUtil());
        t(() -> MxmlCommentUtil.commentToXmlComment(" plain comment @see Foo "));

        // InvalidState* message ctors
        t(() -> new InvalidStateSpecificValue("badState"));
        t(() -> new InvalidStateAttributeUsage("badAttr"));

        // Tag reference iterator: exhausted next() and remove() arms
        Tag self = new SimpleTag(7, null);
        t(() -> {
            Iterator<Tag> it = self.getReferences();
            it.hasNext();
            try { it.next(); } catch (NoSuchElementException expected) { }
            try { it.remove(); } catch (UnsupportedOperationException expected) { }
        });
        Tag other = new SimpleTag(9, null);
        Tag holder = new SimpleTag(8, other);
        t(() -> {
            Iterator<Tag> it = holder.getReferences();
            if (it.hasNext()) { it.next(); }
            try { it.next(); } catch (NoSuchElementException expected) { }
        });

        // binding value objects
        t(() -> new InterfaceInfo("foo.Bar").toString());
        t(() -> {
            DataBindingInfo info = new DataBindingInfo(null);
            info.getBindingExpressions();
            List<flex2.compiler.mxml.rep.BindingExpression> list =
                new ArrayList<flex2.compiler.mxml.rep.BindingExpression>();
            info.setBindingExpressions(list);
            info.getBindingExpressions();
        });
        t(() -> {
            XMLWatcher parent = new XMLWatcher(1, "prop");
            ArrayElementWatcher child = new ArrayElementWatcher(2, null, null);
            parent.addChild(child);
            child.shouldWriteSelf();
            child.shouldWriteChildren();
        });

        // Base64 streaming encoder flush with a pending partial block
        t(() -> {
            Base64.Encoder enc = new Base64.Encoder(64);
            enc.encode(new byte[] { 65 });
            enc.flush();
            enc.encode(new byte[] { 65, 66, 67, 68 });
            enc.flush();
        });

        // StringPrintWriter.toString
        t(() -> {
            StringPrintWriter w = new StringPrintWriter();
            w.print("hi");
            w.toString();
            w.str();
        });

        // mxml (JavaCC) Token toString
        t(() -> new Token(1, "img").toString());
        t(() -> Token.newToken(2).toString());

        // FontSet anonymous-cache fetch on a miss
        t(() -> {
            flash.fonts.FontSet fonts = new flash.fonts.FontSet(4);
            try { fonts.get(42); }
            catch (UnsupportedOperationException expected) { }
        });

        // flash.css residuals
        t(() -> new StyleCondition("element", "div").toString());
        t(() -> new StyleRule(null, "probe.css", 3).toString());
        t(() -> new StyleSheet().getType());

        System.out.println("MrValueProbe done");
    }
}
