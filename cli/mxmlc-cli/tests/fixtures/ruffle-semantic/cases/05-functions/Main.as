package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    trace(greet("Bob"));
    trace(greet("Bob", "!"));
    trace(fib(10));
    trace(add.apply(null, [20, 22]));
    trace(add.call(null, 1, 2));
    var mul:Function = function(a:int, b:int):int { return a * b; };
    trace(mul(6, 7));
    trace(withDefault());
  }
  private function greet(name:String, punct:String = "."):String {
    return "Hi " + name + punct;
  }
  private function fib(n:int):int {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
  }
  private function add(a:int, b:int):int { return a + b; }
  private function withDefault(x:int = 41):int { return x + 1; }
}
}
