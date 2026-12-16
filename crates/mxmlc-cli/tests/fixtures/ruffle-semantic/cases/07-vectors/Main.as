package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    var vi:Vector.<int> = new Vector.<int>();
    vi.push(3); vi.push(1); vi.push(2);
    trace(vi.length);
    trace(vi.join("-"));
    var sum:int = 0;
    for each (var n:int in vi) sum += n;
    trace(sum);
    var vs:Vector.<String> = new Vector.<String>();
    vs.push("a"); vs.push("b");
    trace(vs.length + ":" + vs[1]);
    trace(vi is Vector);
    trace(vi is Array);
    trace(typeof vi);
    var vf:Vector.<Number> = new Vector.<Number>(2);
    trace(vf[0]);
    trace(vf.length);
    trace(vi.indexOf(1));
    trace(vi.join(","));
  }
}
}
