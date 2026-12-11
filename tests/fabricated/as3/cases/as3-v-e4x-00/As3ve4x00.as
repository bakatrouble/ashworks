package {
import flash.display.Sprite;
public class As3ve4x00 extends Sprite {
public function As3ve4x00() {
var x:XML = <a><b id="1">hi</b><b id="2">yo</b></a>;
trace(x.b.length() + ":" + x.b[0].@id + ":" + x..b.length());
}
}
}
