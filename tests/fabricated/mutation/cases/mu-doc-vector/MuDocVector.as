package {
/** Vector docs: {@link Vector.<String>} and {@link flash.utils.Dictionary}.
 *  Escapes: &amp; &lt; &gt; in text, plus <b>bold</b>.
 *  Indexed: Vector.<int> of size 3, see {@link Vector}.
 *  @param v a vector of ints
 *  @return joined string
 *  @see Vector
 */
public class MuDocVector {
    /** Join.
     *  @param v input
     *  @return out
     */
    public function join(v:Vector.<int>):String { return v.join(","); }
}
}
