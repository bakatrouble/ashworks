package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var lit:Vector.<int> = new <int>[7, 8];
    trace(lit.join("-"));
    var v:Vector.<int> = new Vector.<int>();
    v.push(2); v.push(1);
    v.sort(function(a:int, b:int):int { return a - b; });
    trace(v.join(","));
    trace("done");
  }
}
}
