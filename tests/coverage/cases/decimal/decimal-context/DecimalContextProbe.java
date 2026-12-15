import macromedia.asc.util.*;
import java.math.RoundingMode;

/** Direct exercise of Decimal128Context and Decimal128 scale/rounding edges. */
public class DecimalContextProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) {
        call("context-config", () -> {
            Decimal128Context c = new Decimal128Context();
            System.out.println(c.getPrecision() + " " + c.getRoundingMode());
            c.setPrecision(10); c.setPrecision(34);
            c.setPrecision(1); c.setPrecision(20);
            c.setRoundingMode(RoundingMode.DOWN);
            c.setRoundingMode(RoundingMode.FLOOR);
            c.setRoundingMode(RoundingMode.CEILING);
            c.setRoundingMode(RoundingMode.HALF_UP);
            c.setRoundingMode(RoundingMode.HALF_EVEN);
            System.out.println(c.getPrecision() + " " + c.getRoundingMode());
            Decimal128Context d = new Decimal128Context(12, RoundingMode.UP);
            System.out.println(d.getPrecision() + " " + d.getRoundingMode());
            d.setPrecision(12);
            d.setRoundingMode(RoundingMode.UP);
        });
        call("bad-precision", () -> {
            Decimal128Context c = new Decimal128Context();
            c.setPrecision(0);
        });
        call("bad-precision-high", () -> {
            Decimal128Context c = new Decimal128Context();
            c.setPrecision(35);
        });
        call("scale-overflow", () -> {
            // scale > MAXSCALE (6176)
            for (String s : new String[]{"1E-6200", "-1E-6200", "0E-6200",
                                         "123456789012345678901234567890E-6180"}) {
                Decimal128 d = new Decimal128(s);
                System.out.println(s + " -> " + d + " " + d.doubleValue());
            }
        });
        call("scale-underflow", () -> {
            // scale < MINSCALE (-6111), default HALF_EVEN -> infinity
            for (String s : new String[]{"1E+6200", "-1E+6200", "1E+6120", "0E+6200"}) {
                Decimal128 d = new Decimal128(s);
                System.out.println(s + " -> " + d);
            }
        });
        call("scale-underflow-rounding", () -> {
            // FLOOR/CEILING/DOWN keep the largest finite magnitude instead of infinity
            RoundingMode[] modes = {RoundingMode.FLOOR, RoundingMode.CEILING, RoundingMode.DOWN};
            for (RoundingMode mode : modes) {
                Decimal128Context c = new Decimal128Context(34, mode);
                Decimal128 p = new Decimal128("1E+6200", c);
                Decimal128 n = new Decimal128("-1E+6200", c);
                System.out.println(mode + " " + p + " " + n);
            }
        });
        call("remainder-precision", () -> {
            Decimal128Context small = new Decimal128Context(10, RoundingMode.HALF_EVEN);
            Decimal128 a = new Decimal128("10.5"), b = new Decimal128("3");
            Decimal128 r = a.remainder(b, small);
            System.out.println(r);
            Decimal128Context down = new Decimal128Context(12, RoundingMode.DOWN);
            System.out.println(a.remainder(b, down));
        });
        call("arith-with-context", () -> {
            Decimal128Context c = new Decimal128Context(12, RoundingMode.HALF_UP);
            Decimal128 a = new Decimal128("1.23456789012345", c);
            Decimal128 b = new Decimal128("7", c);
            System.out.println(a.add(b, c) + " " + a.subtract(b, c)
                + " " + a.multiply(b, c) + " " + a.divide(b, c));
        });
    }
}
