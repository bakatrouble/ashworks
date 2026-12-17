package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var s:Shape = new Circle(3);
    trace(s.describe());
    trace(s is Shape);
    trace(s is Circle);
    trace(s is Square);
    trace(s is Object);
    var sq:Shape = new Square(4);
    trace(sq.describe());
    trace(totalArea());
    var d:Derived = new Derived();
    trace(d.viaSuper());
    trace(d.callWho());
    trace(d is Base);
  }
  private function totalArea():Number {
    var shapes:Array = [new Circle(1), new Square(2)];
    var t:Number = 0;
    for each (var sh:Shape in shapes) t += sh.area();
    return t;
  }
}
}
