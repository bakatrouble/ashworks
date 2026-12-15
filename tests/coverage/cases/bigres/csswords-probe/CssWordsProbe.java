import flash.css.Descriptor;
import flash.css.StyleParserErrorTranslator;

/** Direct probe: every LexicalUnits token code branch of
 * StyleParserErrorTranslator.getUserFriendlyErrror plus the two literal
 * message branches, and every color-name branch of Descriptor.convertColorName. */
public class CssWordsProbe
{
    public static void main(String[] args)
    {
        int translated = 0;
        for (int i = -5; i < 400; i++)
        {
            String msg = "Unexpected token: " + i + " (see LexicalUnits).";
            String out = StyleParserErrorTranslator.getUserFriendlyErrror(msg);
            if (out != null && !out.equals(msg)) translated++;
        }
        String[] specials = {
            "Unexpected token: x (see LexicalUnits).",
            "Unexpected token:",
            "Unexpected token: 9999999999 (see LexicalUnits).",
            "Invalid identifier start character: _.",
            "character",
            "identifier.character",
            "something else entirely",
            "",
        };
        for (String s : specials)
        {
            StyleParserErrorTranslator.getUserFriendlyErrror(s);
        }
        try
        {
            StyleParserErrorTranslator.getUserFriendlyErrror(null);
        }
        catch (Exception expected)
        {
            // null input NPEs inside startsWith; caught by the translator? no - record only
        }

        String[] colors = {
            "black", "blue", "green", "gray", "silver", "lime", "olive", "white",
            "yellow", "maroon", "magenta", "navy", "red", "purple", "teal",
            "fuchsia", "aqua", "cyan", "haloGreen", "haloBlue", "haloOrange",
            "haloSilver", "BLACK", "Blue", "GrEeN", "HALOORANGE", "grey",
            "orange", "pink", "transparent", "", "b", "halo", "haloPurple",
        };
        int converted = 0;
        for (String c : colors)
        {
            if (Descriptor.convertColorName(c) != null) converted++;
        }
        System.out.println("translated=" + translated + " converted=" + converted);
    }
}
