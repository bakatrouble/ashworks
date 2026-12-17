package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var x:XML = <root><item id="1">alpha</item><item id="2">beta</item></root>;
    trace(x.children().length());
    trace(x.item[0].toString());
    trace(x.item[1].attribute("id").toString());
    trace(x.item[1].text().toString());
    var list:XMLList = x.item;
    trace(list.length());
    trace(list[0] + "," + list[1]);
    x.item[0].appendChild(<extra>z</extra>);
    trace(x.item[0].children().length());
    trace(x.name().toString());
    var y:XML = new XML("<a><b>hi</b></a>");
    trace(y.b.text().toString());
  }
}
}
