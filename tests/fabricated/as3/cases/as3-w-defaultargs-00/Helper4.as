package {
public class Helper4 {
private var base:int;
public function Helper4(b:int = 4) { base = b; }
public function sum(a:int = 1 + 2, b:int = 5, ...rest:Array):int {
var t:int = a + b;
for each (var x:int in rest) t += x;
return t;
}
public static function stat(s:String = "xy", t:int = 4):String { return s + t; }
}
}
