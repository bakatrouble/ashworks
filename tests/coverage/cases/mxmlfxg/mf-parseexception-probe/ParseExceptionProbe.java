package flex2.compiler.mxml;

/** Direct exercise of the generated MXML ParseException escape/constructor code. */
public class ParseExceptionProbe {
    public static void main(String[] args) {
        String special = "a\tb\nc\rd\"e'f\\g\bf\fi";
        System.out.println("escaped=" + ParseException.add_escapes(special));

        ParseException p1 = new ParseException();
        ParseException p2 = new ParseException("simple");

        Token t = Token.newToken(1, "identifier");
        t.beginLine = 7;
        t.beginColumn = 12;
        t.next = Token.newToken(0, "<EOF>");
        int[][] expected = {{0}, {1}};
        String[] image = {"<EOF>", "identifier", "number", "extra"};
        ParseException p3 = new ParseException(t, expected, image);

        System.out.println((p1.getMessage() == null ? 0 : 1)
                + (p2.getMessage() == null ? 0 : 1)
                + (p3.getMessage() == null ? 0 : 1));
    }
}
