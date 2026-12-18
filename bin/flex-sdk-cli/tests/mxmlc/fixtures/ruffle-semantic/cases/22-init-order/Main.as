package {
import flash.display.Sprite;
public class Main extends Sprite {
  { trace("main-block"); }
  public static var seed:int = traceStatic();
  public function Main() {
    super();
    trace("main-ctor-1");
    var a:A = new A();
    var b:B = new B();
    trace("main-ctor-2");
  }
  private static function traceStatic():int { trace("main-static"); return 1; }
}
}
class A {
  { trace("a-block"); }
  public function A() { trace("a-ctor"); }
}
class B {
  { trace("b-block"); }
  public static var bseed:int = traceStatic();
  public function B() { trace("b-ctor"); }
  private static function traceStatic():int { trace("b-static"); return 1; }
}
