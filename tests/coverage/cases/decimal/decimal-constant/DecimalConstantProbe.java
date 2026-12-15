import macromedia.asc.util.*;

/** Direct exercise of DecimalNumberConstant and NumericConversions. */
public class DecimalConstantProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) {
        call("decimal-constant", () -> {
            for (Decimal128 v : new Decimal128[]{new Decimal128("3.75"), new Decimal128("-9"),
                                                  new Decimal128("1E+40")}) {
                DecimalNumberConstant c = new DecimalNumberConstant(v);
                System.out.println(c.decimalValue() + " " + c.doubleValue()
                    + " " + c.intValue() + " " + c.uintValue()
                    + " " + c.number_type() + " " + c.toString());
            }
        });
        call("decimal-constant-special", () -> {
            for (Decimal128 v : new Decimal128[]{Decimal128.NaN, Decimal128.INFINITY}) {
                DecimalNumberConstant c = new DecimalNumberConstant(v);
                try { c.intValue(); } catch (Throwable t) { System.out.println("skip intValue"); }
                try { c.uintValue(); } catch (Throwable t) { System.out.println("skip uintValue"); }
                c.doubleValue(); c.toString(); c.decimalValue();
            }
        });
        call("numeric-conversions", () -> {
            double[] vals = {Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY,
                0.0, -0.0, 1.9, -1.9, 2147483647.0, 2147483648.0, -2147483648.0,
                -2147483649.0, 4294967295.0, 4294967296.0, 4294967297.0,
                1.0E20, -1.0E20, 0.5, -0.5, 123.999};
            for (double d : vals) {
                System.out.println(d + " -> " + NumericConversions.toUint32(d)
                    + " / " + NumericConversions.toInt32(d));
            }
        });
    }
}
