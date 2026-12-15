import macromedia.asc.embedding.avmplus.Features;

/** Features <clinit> ES3/ES4 branches (lines 201-238): the static feature
 *  flags are initialized from System properties at class load, so the
 *  properties must be set before Features is first touched. This probe runs
 *  in its own JVM (one case = one exec), so setting them first is enough. */
public class AscresFeaturesProbe {
    public static void main(String[] args) {
        System.setProperty("ES3", "1");
        System.setProperty("ES4", "1");
        System.setProperty("AS3", "1");
        System.setProperty("E4X", "1");
        System.out.println("ES3 HAS_NONIDENTFIELDNAMES=" + Features.HAS_NONIDENTFIELDNAMES
            + " HAS_LABELED=" + Features.HAS_LABELEDSTATEMENTS
            + " HAS_REGEXP=" + Features.HAS_REGULAREXPRESSIONS
            + " HAS_RUNTIMECOMPILES=" + Features.HAS_RUNTIMECOMPILES
            + " target=" + Features.TARGET_AVM2);
        System.out.println("ascres features probe done");
    }
}
