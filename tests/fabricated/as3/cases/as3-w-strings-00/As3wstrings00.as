package {
import flash.display.Sprite;
public class As3wstrings00 extends Sprite {
public function As3wstrings00() {
var s:String = "A\x41\n\t\"q\"\\\u0041";
trace(s.length + ":" + s.charAt(0) + ":" + s.charCodeAt(1));
}
}
}
