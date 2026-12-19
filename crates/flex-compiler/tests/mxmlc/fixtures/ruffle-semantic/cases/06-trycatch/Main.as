package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    try {
      throw new Error("boom");
    } catch (e:Error) {
      trace("caught:" + e.message);
      trace(e is Error);
      trace(e.name);
    } finally {
      trace("finally");
    }
    try {
      var v:Vector.<int> = new Vector.<int>(2, true);
      v[5] = 1;
    } catch (e:RangeError) {
      trace("range:" + (e is Error));
    }
    try {
      throw 42;
    } catch (e:*) {
      trace("any:" + e);
    }
    trace("after");
  }
}
}
