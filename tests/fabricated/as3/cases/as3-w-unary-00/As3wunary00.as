package {
import flash.display.Sprite;
public class As3wunary00 extends Sprite {
public function As3wunary00() {
var o:Object = {p: 5};
var t1:String = typeof o;
var t2:String = typeof typeof 1;
var u:int = -o.p;
var v:int = +o.p;
var w:int = ~o.p;
var b:Boolean = !o.p;
var vv:* = void o.p;
var pre:int = ++o.p;
var post:int = o.p++;
trace(t1 + ":" + t2 + ":" + u + ":" + pre + ":" + post + ":" + (vv === undefined));
}
}
}
