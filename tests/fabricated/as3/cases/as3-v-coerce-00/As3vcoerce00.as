package {
import flash.display.Sprite;
public class As3vcoerce00 extends Sprite {
public function As3vcoerce00() {
var o:Object = "123";
var i:int = int(o);
var n:Number = Number(o);
var s:String = String(i);
var b:Boolean = Boolean(o);
var sp:Sprite = this as Sprite;
trace(i + ":" + n + ":" + s + ":" + b + ":" + (sp is Sprite));
}
}
}
