package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    for (var i:int = 0; i < 5; i++) {
      switch (i % 2) {
        case 0: trace("even" + i); break;
        default: trace("odd" + i);
      }
    }
    var j:int = 0;
    while (j < 3) { trace("w" + j); j++; }
    outer:
    for (var a:int = 0; a < 3; a++) {
      for (var b:int = 0; b < 3; b++) {
        if (b == 1) continue outer;
        trace(a + "-" + b);
      }
    }
    do { trace("do-once"); } while (false);
  }
}
}
