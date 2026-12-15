import java.util.HashMap;
import macromedia.asc.embedding.LintEvaluator;

/** Direct probe: LintEvaluator.parseEnabledWarningsFile branches over staged
 * EnabledWarnings.xml variants (absolute + relative paths, relative to the
 * case workdir where the xml files are staged). */
public class LintProbe
{
    public static void main(String[] args)
    {
        String[] files = {
            "warnings-valid.xml",
            "warnings-disabled.xml",
            "warnings-multi.xml",
            "warnings-noenabled.xml",
            "warnings-early-end.xml",
            "warnings-noend.xml",
            "warnings-blank.xml",
            "warnings-empty.xml",
            "warnings-missing.xml",
        };
        for (String f : files)
        {
            try
            {
                HashMap<Integer, Boolean> map = LintEvaluator.parseEnabledWarningsFile(f);
                System.out.println(f + " ok size=" + map.size());
            }
            catch (Exception ex)
            {
                System.out.println(f + " ex=" + ex.getClass().getSimpleName());
            }
        }
    }
}
