package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    trace(new Helper().greet());
    trace("done");
  }
}
}
include "Helper.as";
