import flex2.compiler.mxml.gen.CodeFragmentList;
import flex2.compiler.mxml.gen.TextGen;
import flex2.compiler.mxml.rep.Script;
import java.util.Arrays;

/** Direct driver for CodeFragmentList and TextGen generation helpers. */
public class SweepGenProbe {
    public static void main(String[] args) {
        CodeFragmentList list = new CodeFragmentList();
        list.add("one", 1);
        list.add("a", "b", 2);
        list.add("a", "b", "c", 3);
        list.add("a", "b", "c", "d", 4);
        list.add("a", "b", "c", "d", "e", 5);
        list.add(0, "lead", 6);
        list.add(new Script("script", 7));
        list.add((Script) null);  // null Script -> false branch
        CodeFragmentList seeded = new CodeFragmentList("seed", 8);
        boolean b = list.size() >= 7 && seeded.size() == 1;

        TextGen tg = new TextGen();
        String sep = TextGen.toSepList(Arrays.asList("x", "y").iterator(), ",");
        String comma = TextGen.toCommaList(Arrays.asList("p", "q").iterator());
        String pref = TextGen.prefix(Arrays.asList("mx", "controls").iterator(), ".");
        String stripped = TextGen.stripParens("(expr)");
        String quoted = TextGen.quoteWord("word");
        b &= sep != null && comma != null && pref != null;
        b &= stripped != null && quoted != null && tg != null;
        if (!b) throw new AssertionError();
    }
}
