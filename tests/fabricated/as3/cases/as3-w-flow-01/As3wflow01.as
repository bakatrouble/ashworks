package {
import flash.display.Sprite;
public class As3wflow01 extends Sprite {
public function As3wflow01() {
var a:int = 1, b:int = 2, c:int = 3;
var r:String = a > b ? "g" : b > c ? "m" : "s";
var s:int = (a, b, c);
var ok:Boolean = (a < b) && (b < c) || (a == c);
trace(r + ":" + s + ":" + ok);
}
}
}
