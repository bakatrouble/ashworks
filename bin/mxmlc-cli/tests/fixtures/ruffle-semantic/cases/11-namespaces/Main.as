package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var a:Namespace = new Namespace("http://example.com/a");
    var b:Namespace = new Namespace("http://example.com/a");
    trace(a.uri);
    trace(a == b);
    trace(a.toString());
    var q:QName = new QName("http://example.com/a", "thing");
    trace(q.localName);
    trace(q.uri);
    trace(q.toString());
    trace(myNs.uri);
    var m:Namespace = myNs;
    trace(m == myNs);
    trace(m.uri == myNs.uri);
  }
}
}
namespace myNs = "http://example.com/my";
