package {
public class Circle implements Shape {
  private var r:Number;
  public function Circle(r:Number) { this.r = r; }
  public function area():Number { return 3 * r * r; }
  public function describe():String { return "circle r=" + r; }
}
}
