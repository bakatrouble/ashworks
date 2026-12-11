package {
/** Package-adjacent class doc: summary line.
 *  Longer description with <b>bold</b> and unclosed <i>italic.
 *  Inline code {@code var x:int = 1;} and a link {@link String#length}.
 *  Bad link {@link NoSuchClass#nope} and unclosed {@code oops.
 *  <pre>var y = 2;
 *  trace(y);</pre>
 *  A table: <table><tr><td>a</td></tr></table>
 *  Stray tag @unknownTag and multi café 中文 text.
 *  @see flash.utils.getTimer
 *  @example Example: <listing>var z = 3;</listing>
 *  @default "hi"
 */
[Bindable]
public class MuDocCrlf {
    /** Field doc.
     *  @default 42
     *  @inspectable
     */
    public var count:int = 42;
    /** Getter doc.
     *  @return the name
     */
    public function get label():String { return "x"; }
    /** Setter doc.
     *  @param v the value
     */
    public function set label(v:String):void {}
    /** Method doc.
     *  @param input the input @param dup duplicate param tag
     *  @return an XMLList or null
     *  @private
     *  @throws Error never
     *  {@inheritDoc}
     *  @copy String#length
     *  @eventType flash.events.Event.CHANGE
     */
    public function go(input:String):XMLList { return null; }
    /**
     */
    public function emptyDoc():void {}
    /**one-liner*/
    public function oneLiner():void {}
}
}
