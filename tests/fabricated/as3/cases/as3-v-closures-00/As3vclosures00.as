package {
import flash.display.Sprite;
public class As3vclosures00 extends Sprite {
public function As3vclosures00() {
var fns:Array = [];
for (var i:int = 0; i < 3; i++) {
(function(n:int):void { fns.push(function():int { return n * 2; }); })(i);
}
var g:Function = function(a:int, ...rest:Array):int { var t:int = a; for each (var x:int in rest) t += x; return t; };
trace(fns[1]() + ":" + g(1, 2, 3) + ":" + helpers.Util.run(g, [4, 5]));
}
}
}
