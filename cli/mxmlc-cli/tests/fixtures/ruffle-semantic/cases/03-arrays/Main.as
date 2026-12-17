package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var a:Array = [3, 1, 2];
    a.push(4);
    trace(a.length);
    trace(a.join(","));
    a.sort(Array.NUMERIC);
    trace(a.join(","));
    trace(a.pop());
    trace(a.shift());
    trace(a.slice(0, 2).join("/"));
    trace(a.indexOf(2));
    trace(a.concat([9, 8]).join(" "));
    var words:Array = ["pear", "apple", "fig"];
    words.sort();
    trace(words.join(","));
    trace([1, [2, 3], 4].length);
    trace([1, [2, 3], 4][1][0]);
  }
}
}
