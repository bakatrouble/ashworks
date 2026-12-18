package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var re:RegExp = /(\w+)@(\w+)\.com/;
    var m:Array = re.exec("user@example.com");
    trace(m[0]);
    trace(m[1] + "/" + m[2]);
    trace(m.index);
    trace(re.test("a@b.com"));
    trace(re.test("nope"));
    trace("2026-12-15".replace(/(\d+)-(\d+)-(\d+)/, "$3/$2/$1"));
    trace("aaa".match(/a+/)[0]);
    var re2:RegExp = new RegExp("h.llo", "i");
    trace(re2.test("HELLO"));
    trace("one two".search(/two/));
  }
}
}
