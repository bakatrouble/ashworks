package {
import flash.display.Sprite;
public class As3vlabels00 extends Sprite {
public function As3vlabels00() {
var out:int = 0;
outer: for (var i:int = 0; i < 5; i++) {
inner: for (var j:int = 0; j < 5; j++) {
if (j == 2) continue inner;
if (i == 3) break outer;
out++;
}
}
trace(out);
myLab: trace("done");
}
}
}
