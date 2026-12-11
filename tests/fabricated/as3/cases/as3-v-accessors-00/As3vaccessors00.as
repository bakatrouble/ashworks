package {
import flash.display.Sprite;
public class As3vaccessors00 extends Sprite {
public function As3vaccessors00() {
var o:Acc = new Acc();
o.val = 7;
trace(o.val + ":" + Acc.count);
}
}
}
