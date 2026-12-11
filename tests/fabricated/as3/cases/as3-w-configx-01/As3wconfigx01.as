package {
import flash.display.Sprite;
public class As3wconfigx01 extends Sprite {
public function As3wconfigx01() {
if (!CONFIG::A) { trace("na"); } else if (CONFIG::V == "x") { trace("vx"); } else { trace("o"); }
}
}
}
