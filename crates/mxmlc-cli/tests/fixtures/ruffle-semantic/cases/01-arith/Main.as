package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    trace(7 / 2);
    trace(7 % 3);
    trace(-7 % 3);
    trace(1 / 0);
    trace(-1 / 0);
    trace(0 / 0);
    trace(2 * 3 + 4);
    trace(10 - 2 - 3);
    trace(1 << 5);
    trace(255 >> 4);
    trace(5 & 3);
    trace(5 | 3);
    trace(5 ^ 3);
    trace(~5);
    trace(-5 > -10);
    trace(0.1 + 0.2);
    var s:int = 0;
    for (var i:int = 0; i < 5; i++) s += i * i;
    trace(s);
    var u:uint = 4294967295;
    trace(u + 1);
    trace(int(3.99));
    trace(int(-3.99));
  }
}
}
