import macromedia.asc.util.*;
import java.math.RoundingMode;

/** Direct exercise of Decimal128 parsing/construction/conversion under JaCoCo. */
public class DecimalParseProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) {
        final Decimal128Context ctx = new Decimal128Context(20, RoundingMode.HALF_UP);
        final String[] literals = {
            "0", "123", "-123", "+123", ".5", "-0.5", "123.456",
            "1E+100", "1E-100", "1.2345678901234567890123456789012345",
            "NaN", "SNaN", "NaN123", "SNaN987654321", "+NaN", "-NaN",
            "Infinity", "+Infinity", "-Infinity", "Inf", "-Inf",
            "-0", "++1", "--1", "S1", "SS1", "S+1", "S-1",
            "SInfinity", "SNan", "snan", "sNaN123",
            "NaN1a", "InfinityX", "1a2", "abc", "1.2.3",
            "NaN1234567890123456789012345678901234"
        };
        call("string-ctors", () -> {
            for (String s : literals) {
                try {
                    Decimal128 d = new Decimal128(s);
                    d.toString();
                    d.toEngineeringString();
                    try { d.intValue(); } catch (Throwable t) { }
                    try { d.longValue(); } catch (Throwable t) { }
                    d.doubleValue();
                    d.isNaN(); d.isQNaN(); d.isSNaN(); d.isFinite(); d.isNegative();
                    d.hashCode();
                } catch (Throwable t) {
                    System.out.println("skip literal " + s + " " + t.getClass().getSimpleName());
                }
            }
        });
        call("string-ctors-ctx", () -> {
            for (String s : new String[]{"123.456", "-2.5", "NaN", "Infinity"}) {
                Decimal128 d = new Decimal128(s, ctx);
                d.toString(); d.doubleValue();
            }
        });
        call("chararray-ctors", () -> {
            for (String s : new String[]{"7.25", "SNaN", "Infinity", "x"}) {
                Decimal128 d = new Decimal128(s.toCharArray());
                d.toString();
                Decimal128 e = new Decimal128(s.toCharArray(), ctx);
                e.toString();
            }
        });
        call("int-ctors", () -> {
            for (int v : new int[]{0, 5, -7, Integer.MAX_VALUE, Integer.MIN_VALUE}) {
                Decimal128 d = new Decimal128(v);
                d.toString(); d.intValue(); d.longValue(); d.doubleValue();
                Decimal128 e = new Decimal128(v, ctx);
                e.toString();
            }
        });
        call("long-ctors", () -> {
            for (long v : new long[]{0L, 9L, -11L, Long.MAX_VALUE, Long.MIN_VALUE}) {
                Decimal128 d = new Decimal128(v);
                d.toString(); d.intValue(); d.longValue(); d.doubleValue();
                Decimal128 e = new Decimal128(v, ctx);
                e.toString();
            }
        });
        call("double-ctors", () -> {
            for (double v : new double[]{0.0, 1.5, -2.5, Double.NaN,
                                         Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY}) {
                Decimal128 d = new Decimal128(v);
                d.toString(); d.doubleValue();
                Decimal128 e = new Decimal128(v, ctx);
                e.toString();
            }
        });
        call("constant-flags", () -> {
            Decimal128.ZERO.toString(); Decimal128.NEGZERO.toString();
            Decimal128.ONE.toString(); Decimal128.NEG1.toString();
            Decimal128.NaN.toString(); Decimal128.INFINITY.toString();
            Decimal128.NEGINFINITY.toString();
            Decimal128.NaN.isNaN(); Decimal128.NaN.isQNaN();
            new Decimal128("SNaN").isSNaN();
            Decimal128.INFINITY.isFinite(); Decimal128.NEGZERO.isNegative();
            Decimal128.NaN.hashCode();
        });
    }
}
