package {
import flash.display.Sprite;
public class As3ybindable200 extends Sprite {
public function As3ybindable200() {
var b:BE2 = new BE2();
b.addEventListener("change", function(e:*):void { trace("got"); });
b.v = 5;
b.w = 6;
trace(b.v + ":" + BE2.sv);
}
}
}
