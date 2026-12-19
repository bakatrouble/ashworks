package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var fns:Array = [];
    for (var i:int = 0; i < 3; i++) {
      (function(n:int):void { fns.push(function():int { return n * 10; }); })(i);
    }
    trace(fns[0]() + "," + fns[1]() + "," + fns[2]());
    var counter:int = 0;
    var inc:Function = function():int { return ++counter; };
    trace(inc() + "," + inc() + "," + counter);
    trace(sumAll(1, 2, 3, 4));
    trace(sumAll());
  }
  private function sumAll(...rest:Array):int {
    var t:int = 0;
    for each (var x:int in rest) t += x;
    return t;
  }
}
}
