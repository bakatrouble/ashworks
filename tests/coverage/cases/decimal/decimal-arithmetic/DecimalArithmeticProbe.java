import macromedia.asc.util.*;

/** Direct exercise of Decimal128 arithmetic and comparison operations. */
public class DecimalArithmeticProbe {
    interface Op { void run() throws Exception; }

    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static void binary(String label, Decimal128 a, Decimal128 b) {
        System.out.println(label + " "
            + a.add(b) + " " + a.subtract(b) + " " + a.multiply(b)
            + " " + a.divide(b) + " " + a.remainder(b));
    }

    public static void main(String[] args) {
        final Decimal128 Z = Decimal128.ZERO, NZ = Decimal128.NEGZERO;
        final Decimal128 O = Decimal128.ONE, M = Decimal128.NEG1;
        final Decimal128 N = Decimal128.NaN, S = new Decimal128("SNaN5");
        final Decimal128 I = Decimal128.INFINITY, NI = Decimal128.NEGINFINITY;

        call("finite", () -> {
            binary("pos", new Decimal128("1.25"), new Decimal128("4"));
            binary("neg", new Decimal128("-7.5"), new Decimal128("2"));
            binary("small", new Decimal128("0.1"), new Decimal128("0.3"));
            binary("big", new Decimal128("1E+40"), new Decimal128("3.7"));
            binary("int", new Decimal128(13), new Decimal128(-4));
            binary("long", new Decimal128(123456789L), new Decimal128(7L));
            binary("double", new Decimal128(2.5), new Decimal128(-1.25));
        });
        call("zeros", () -> {
            binary("z+o", Z, O);
            binary("nz-o", NZ, O);
            binary("o+z", O, Z);
            binary("z*z", Z, Z);
            binary("z/0", O, Z);
            binary("0/0", Z, Z);
            binary("-0/+0", NZ, Z);
            binary("o*0", O, Z);
            binary("0*inf", Z, I);
            binary("inf*0", I, Z);
            binary("0%o", Z, O);
            binary("o%0", O, Z);
            binary("0%inf", Z, I);
        });
        call("infinities", () -> {
            binary("i+i", I, I);
            binary("i+ni", I, NI);
            binary("ni+ni", NI, NI);
            binary("o+i", O, I);
            binary("i+o", I, O);
            binary("i-i", I, I);
            binary("i-ni", I, NI);
            binary("o-i", O, I);
            binary("i/o", I, O);
            binary("o/i", O, I);
            binary("i/i", I, I);
            binary("i*ni", I, NI);
            binary("i%i", I, I);
            binary("o%i", O, I);
            binary("i%o", I, O);
        });
        call("nans", () -> {
            binary("n+o", N, O);
            binary("o+n", O, N);
            binary("s+o", S, O);
            binary("o+s", O, S);
            binary("n-n", N, N);
            binary("s*n", S, N);
            binary("n/s", N, S);
            binary("n%o", N, O);
            binary("o%n", O, N);
            binary("n%0", N, Z);
            binary("s%0", S, Z);
            binary("ni%0", NI, Z);
            binary("n.compare", N, O);
            binary("s.compare", S, O);
            binary("inf.compare", I, NI);
        });
        call("abs-and-sign", () -> {
            new Decimal128("-3.5").abs();
            new Decimal128("4.5").abs();
            N.abs(); I.abs(); NI.abs(); NZ.abs();
        });
        call("ordering", () -> {
            Decimal128 a = new Decimal128("1.5"), b = new Decimal128("2.5");
            a.equals(a); a.equals(b); a.greaterThan(b); b.greaterThan(a);
            a.greaterThanOrEqual(a); a.lessThan(b); b.lessThan(a);
            a.lessThanOrEqual(a); a.lessThanOrEqual(b);
            I.greaterThan(O); NI.lessThan(O);
            I.greaterThan(I); NI.lessThan(NI);
            O.greaterThan(NI); O.lessThan(I); O.lessThan(NI);
            O.greaterThan(I); O.lessThanOrEqual(I); O.greaterThanOrEqual(NI);
            N.equals(N); N.lessThan(O);
        });
    }
}
