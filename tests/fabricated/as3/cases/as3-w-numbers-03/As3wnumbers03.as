package {
import flash.display.Sprite;
public class As3wnumbers03 extends Sprite {
public function As3wnumbers03() {
var n:Number = Number("12.5");
var i:int = parseInt("0x10");
trace(n + ":" + i + ":" + isNaN(n) + ":" + isFinite(i) + ":" + String(255));
}
}
}
