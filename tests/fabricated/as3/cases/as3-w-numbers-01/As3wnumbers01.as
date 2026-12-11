package {
import flash.display.Sprite;
public class As3wnumbers01 extends Sprite {
public function As3wnumbers01() {
var a:int = int.MAX_VALUE;
var b:uint = uint.MAX_VALUE;
var c:Number = 7 % 3;
var d:int = 1;
d += 2; d -= 1; d *= 5; d /= 2; d %= 4; d <<= 1; d >>= 1; d >>>= 1; d &= 6; d |= 1; d ^= 3;
trace(a + ":" + b + ":" + c + ":" + d);
}
}
}
