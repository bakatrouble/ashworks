import macromedia.asc.util.BitSet;
import macromedia.asc.util.NumberUsage;

/** Residual AS3 utility paths: NumberUsage and BitSet. */
public class AscUtilProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        call("numberusage-rounding", () -> {
            NumberUsage nu = new NumberUsage();
            for (int i = 0; i <= 7; i++) {
                nu.set_rounding(i);
                nu.fromDecNumberRounding(i);
            }
            nu.get_java_roundingMode();
            nu.get_rounding();
        });

        call("numberusage-usage", () -> {
            NumberUsage nu = new NumberUsage();
            for (int u = 0; u <= 6; u++) {
                nu.set_usage(u);
                nu.get_usage(); nu.get_floating_usage();
            }
            nu.set_precision(0); nu.get_precision();
            nu.set_precision(34); nu.encode(); nu.is_default();
            nu.set_usage(NumberUsage.use_decimal);
            nu.set_rounding(NumberUsage.round_HALF_UP);
            nu.set_precision(16); nu.encode(); nu.is_default();
        });

        call("numberusage-copy", () -> {
            NumberUsage base = new NumberUsage();
            base.set_usage(NumberUsage.use_int);
            base.set_rounding(NumberUsage.round_DOWN);
            base.set_precision(20);
            NumberUsage copy = new NumberUsage(base);
            copy.get_usage(); copy.get_rounding(); copy.get_precision();
            copy.get_floating_usage(); copy.encode();
            // The encoded-int constructor is commented out in the SDK source.
        });

        call("bitset-set-get", () -> {
            BitSet a = BitSet.set(null, 5, true);
            BitSet.get(a, 5); BitSet.get(a, 70); BitSet.get(null, 3);
            BitSet b = BitSet.set(a, 70, false);
            BitSet.set(b, 70, true);
            BitSet.set(b, 3, false);
            BitSet.count(b); BitSet.and_count(a, b);
        });

        call("bitset-and-or-xor", () -> {
            BitSet a = BitSet.set(null, 1, true);
            BitSet b = BitSet.set(null, 70, true);
            BitSet.and(a, b); BitSet.and(b, a); BitSet.and(null, a);
            BitSet.or(a, b); BitSet.or(b, a); BitSet.or(a, null); BitSet.or(null, a);
            BitSet.xor(a, b); BitSet.xor(b, a); BitSet.xor(null, a);
        });

        call("bitset-copy-reset-equals", () -> {
            BitSet a = BitSet.set(null, 2, true);
            BitSet copy = BitSet.copy(a);
            BitSet.copy(null);
            BitSet.reset_set(null, null, a);
            BitSet.reset_set(copy, a, null);
            BitSet.reset_set(copy, a, b());
            BitSet.set(null, a);
            BitSet.set(null, null);
            a.equals(copy); a.equals("not a bitset");
            BitSet.equals(a, copy); BitSet.equals(a, null);
            a.hashCode();
        });

        call("bitset-tostring-nextset", () -> {
            BitSet a = BitSet.set(null, 3, true);
            BitSet.set(a, 130, true);
            a.toString();
            BitSet.nextSetBit(a, 0); BitSet.nextSetBit(a, 4);
            BitSet.nextSetBit(a, 200); BitSet.nextSetBit(null, 0);
            BitSet.nextSetBitOld(a, 0); BitSet.nextSetBitOld(a, 131);
            BitSet.isEmpty(a); BitSet.isEmpty(null);
        });

        System.out.println("asc util probe done");
    }

    static BitSet b() { return BitSet.set(null, 9, true); }
}
