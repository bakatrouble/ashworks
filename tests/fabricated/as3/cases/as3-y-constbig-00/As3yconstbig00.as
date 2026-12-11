package {
import flash.display.Sprite;
public class As3yconstbig00 extends Sprite {
public function As3yconstbig00() {
const A:int = 2 * 3 + 4 * 5 - 6 / 2;
const B:Number = (1.5 + 2.5) * 3 - 4 / 8;
const C:String = "a" + "b" + "c" + "d";
const D:Boolean = (1 < 2) && (3 > 4) || !(5 == 6);
const E:int = 0xFF + 010 + 10;
const F:int = 1 << 4 | 3 & 7 ^ 2;
const G:int = -5 + +3 + ~0;
const H:Boolean = true ? false : true;
const K:int = A + E + F + G;
const AA:Array = [1, 2, 3];
const OO:Object = {a: 1};
const XX:XML = <a><b>1</b></a>;
trace(A + B + C + D + E + F + G + H + K + AA.length + OO.a + XX.b);
}
}
}
