package {
public class Acc {
private var _v:int;
public static var count:int = 0;
public function get val():int { return _v; }
public function set val(x:int):void { _v = x; count++; }
}
}
