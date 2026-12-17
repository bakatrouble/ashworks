package {
import flash.display.Sprite;
public class As3vswitch00 extends Sprite {
public function As3vswitch00() {
var s:String = "c";
var r:int = 0;
switch (s) {
case "a": r = 1; break;
case "b": case "c": r = 2; break;
default: r = 9;
}
switch (2) { case 1: r += 10; break; default: r += 100; }
trace(r);
}
}
}
