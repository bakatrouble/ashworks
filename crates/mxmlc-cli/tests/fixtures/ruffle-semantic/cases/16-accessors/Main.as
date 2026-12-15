package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var c:Counter = new Counter(5);
    trace(c.value);
    c.value = 9;
    trace(c.value);
    c.increment();
    trace(c.value);
    trace(c.describe());
    trace(c is Counter);
  }
}
}
