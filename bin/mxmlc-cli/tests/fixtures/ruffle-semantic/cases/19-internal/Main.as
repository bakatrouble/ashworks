package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var s:Shape = new Circle(3);
    trace(s.describe());
    trace(s.area());
    trace(s is Shape);
    trace(s is Circle);
    var d:Derived = new Derived();
    trace(d.who());
    trace(d is Base);
    trace(d is Derived);
    trace("done");
  }
}
}
interface Shape {
  function area():Number;
  function describe():String;
}
class Circle implements Shape {
  private var r:Number;
  public function Circle(r:Number) { this.r = r; }
  public function area():Number { return 3 * r * r; }
  public function describe():String { return "circle" + r; }
}
class Derived extends Base {
  public function Derived() { super(); }
  override public function who():String { return "derived"; }
}
