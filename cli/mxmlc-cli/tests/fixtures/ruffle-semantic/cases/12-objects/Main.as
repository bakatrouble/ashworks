package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var o:Object = new Object();
    o.alpha = 1;
    o.beta = 2;
    trace(o.alpha + o.beta);
    trace(o.missing);
    trace("alpha" in o);
    var keys:Array = [];
    for (var k:String in o) keys.push(k);
    keys.sort();
    trace(keys.join(","));
    delete o.beta;
    trace("beta" in o);
    trace(o.hasOwnProperty("alpha"));
    var p:Point = new Point(3, 4);
    trace(p.length());
    trace(p.x + "," + p.y);
    trace(p.toString());
  }
}
}
