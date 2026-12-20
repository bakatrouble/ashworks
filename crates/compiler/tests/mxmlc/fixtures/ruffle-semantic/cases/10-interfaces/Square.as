package {
public class Square implements Shape {
  private var side:Number;
  public function Square(side:Number) { this.side = side; }
  public function area():Number { return side * side; }
  public function describe():String { return "square side=" + side; }
}
}
