import macromedia.asc.util.*;
import java.math.RoundingMode;

/** Direct exercise of the Decimal128 <-> IEEE-128 representation path. */
public class DecimalIEEEProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static void roundtrip(String label, Decimal128 d, Decimal128Context ctx) {
        byte[] rep = d.toIEEE();
        byte[] repCtx = d.toIEEE(ctx);
        Decimal128 back = new Decimal128(rep);
        ByteList bl = d.toByteList(null);
        Decimal128 fromList = new Decimal128(bl);
        System.out.println(label + " " + back + " " + rep.length + " " + repCtx.length + " " + fromList);
    }

    public static void main(String[] args) {
        final Decimal128Context ctx = new Decimal128Context(20, RoundingMode.DOWN);
        final String[] values = {
            "0", "-0", "1", "-1", "9", "12", "-123", "999", "1000",
            "1234567890.12345", "1234567890123456789012345678901234",
            "9999999999999999999999999999999999", "8888888888888888888888888888888888",
            "1E+100", "1E-100", "1E+6144", "1E-6176", "0E-7000", "1E+7000", "1E-7000",
            "NaN", "NaN123", "SNaN", "SNaN42", "Infinity", "-Infinity"
        };
        call("ieee-roundtrips", () -> {
            for (String s : values) {
                Decimal128 d = new Decimal128(s);
                roundtrip(s, d, ctx);
                roundtrip(s + "-ctx", d, Decimal128Context.DECIMAL128);
            }
        });
        call("ieee-constants", () -> {
            roundtrip("ZERO", Decimal128.ZERO, ctx);
            roundtrip("NEGZERO", Decimal128.NEGZERO, ctx);
            roundtrip("ONE", Decimal128.ONE, ctx);
            roundtrip("NEG1", Decimal128.NEG1, ctx);
            roundtrip("NaN", Decimal128.NaN, ctx);
            roundtrip("INF", Decimal128.INFINITY, ctx);
            roundtrip("NINF", Decimal128.NEGINFINITY, ctx);
        });
        call("ieee-bad-length", () -> {
            new Decimal128(new byte[0]);
        });
        call("ieee-zero-rep", () -> {
            byte[] z = new byte[16];
            Decimal128 d = new Decimal128(z);
            d.toString(); d.doubleValue();
        });
        call("ieee-crafted-reps", () -> {
            // Infinity (combo 0x1E), NaN (0x1F), sNaN, and a finite topDigit>=8
            byte[] inf = Decimal128.INFINITY.toIEEE();
            byte[] nan = Decimal128.NaN.toIEEE();
            byte[] snan = new Decimal128("SNaN7").toIEEE();
            byte[] bigLead = new Decimal128("9E+100").toIEEE();
            for (byte[] rep : new byte[][]{inf, nan, snan, bigLead}) {
                Decimal128 d = new Decimal128(rep);
                d.toString(); d.toIEEE(ctx);
            }
            // Negative infinity / negative NaN sign bit
            Decimal128 ninf = new Decimal128(new byte[]{(byte)0xF8, 0, 0, 0, 0, 0, 0, 0,
                                                        0, 0, 0, 0, 0, 0, 0, 0});
            ninf.toString();
        });
        call("dpd-tables", () -> {
            for (int v : new int[]{0, 7, 8, 9, 80, 100, 500, 800, 999}) {
                short dpd = DenselyPackedDecimal.Bin2DPD((short)v);
                DenselyPackedDecimal.DPD2Bin(dpd);
            }
        });
    }
}
