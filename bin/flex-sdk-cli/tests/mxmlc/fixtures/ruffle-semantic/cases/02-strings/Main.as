package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var s:String = "Hello, World";
    trace(s.length);
    trace(s.toUpperCase());
    trace(s.toLowerCase());
    trace(s.substr(7, 5));
    trace(s.substring(0, 5));
    trace(s.indexOf("o"));
    trace(s.lastIndexOf("o"));
    trace(s.charAt(1));
    trace(s.charCodeAt(1));
    trace("a,b,c".split(",").join("-"));
    trace("abc".replace("b", "X"));
    trace(String.fromCharCode(65, 66));
    trace("n=" + 42 + "," + true + "," + null);
    trace(undefined);
    trace("x" < "y");
  }
}
}
