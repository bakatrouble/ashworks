package {
import flash.display.Sprite;
public class As3ve4x01 extends Sprite {
public function As3ve4x01() {
var x:XML = <a><b>3</b><b>7</b></a>;
var f:XMLList = x.b.(text() == "7");
trace(f.length());
}
}
}
