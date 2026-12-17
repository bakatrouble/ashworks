package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var a:Array = [7, 8, 9];
    var v1:Vector.<int> = Vector.<int>(a);
    trace(v1.length);
    trace(v1[0]);
    trace(v1[1]);
    trace(v1.join("-"));
    var v2:Vector.<int> = new Vector.<int>(a);
    trace(v2.length);
    var v3:Vector.<int> = new Vector.<int>(2);
    trace(v3.length);
    trace(v3[0]);
    var vs:Vector.<String> = Vector.<String>(["x", "y"]);
    trace(vs.length);
    trace(vs[1]);
    trace("done");
  }
}
}
