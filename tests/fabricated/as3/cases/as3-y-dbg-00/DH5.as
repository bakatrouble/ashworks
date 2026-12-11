package {
public class DH5 {
public static const S:String = "s";
private var base:int;
public function DH5(x:int = 3) { base = x; }
public function go(y:int):int {
var t:int = base + y;
try {
t += 1;
} catch (e:Error) {
t -= 1;
} finally {
t += 10;
}
return t;
}
}
}
