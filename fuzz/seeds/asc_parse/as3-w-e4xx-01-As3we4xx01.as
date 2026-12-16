package {
import flash.display.Sprite;
public class As3we4xx01 extends Sprite {
public function As3we4xx01() {
var x:XML = <a><b>1</b></a>;
delete x.b[0];
x.c = "new";
x.appendChild(<d>4</d>);
trace(x.c + ":" + x.d + ":" + x..*.length());
}
}
}
