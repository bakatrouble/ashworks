package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    trace("ctor");
    trace(Helper.tag());
    trace(Helper.count);
    Helper.bump();
    Helper.bump();
    trace(Helper.count);
  }
}
}
