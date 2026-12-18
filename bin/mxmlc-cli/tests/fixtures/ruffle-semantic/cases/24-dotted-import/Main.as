package {
import flash.display.Sprite;
import helpers.Util;
import helpers.*;
public class Main extends Sprite {
  public function Main() {
    super();
    trace(helpers.Util.make());
    trace(helpers.Other.make());
    trace("done");
  }
}
}
