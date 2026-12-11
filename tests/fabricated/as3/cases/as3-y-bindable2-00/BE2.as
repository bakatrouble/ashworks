package {
import flash.events.Event;
import flash.events.EventDispatcher;
public class BE2 extends EventDispatcher {
[Bindable(event="change")]
public var v:int = 0;
[Bindable(event="change")]
public static var sv:int = 1;
private var _w:int;
[Bindable(event="change")]
public function get w():int { return _w; }
public function set w(x:int):void { _w = x; dispatchEvent(new Event("change")); }
}
}
