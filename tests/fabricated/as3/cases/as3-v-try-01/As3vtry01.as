package {
import flash.display.Sprite;
public class As3vtry01 extends Sprite {
public function As3vtry01() {
try {
try { throw 7; } finally { trace("in"); }
} catch (e:*) { trace("out:" + e); }
}
}
}
