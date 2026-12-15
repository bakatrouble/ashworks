import macromedia.asc.embedding.avmplus.Features;

/** Features <clinit> default branch (lines 189-190: !ES4 && !AS3 sets AS3/E4X)
 *  plus the explicit constructor. Runs in its own JVM with no feature system
 *  properties set, complementing features-probe (which sets them all). */
public class AscresFeaturesPlainProbe {
    public static void main(String[] args) {
        Features f = new Features();
        System.out.println("plain HAS_NONIDENTFIELDNAMES=" + Features.HAS_NONIDENTFIELDNAMES
            + " f=" + (f != null));
        System.out.println("ascres features plain probe done");
    }
}
