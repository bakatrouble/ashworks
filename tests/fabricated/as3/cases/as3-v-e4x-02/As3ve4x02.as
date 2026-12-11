package {
import flash.display.Sprite;
public class As3ve4x02 extends Sprite {
public function As3ve4x02() {
default xml namespace = "http://e/x";
var x:XML = <a xmlns="http://e/x"><b>1</b></a>;
trace(x.b.length());
}
}
}
