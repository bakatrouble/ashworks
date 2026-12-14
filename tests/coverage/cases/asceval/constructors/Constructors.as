package {
public class Constructors {
    public static const LIMIT:int = 4;
    private var _v:int;
    public var extra:String;
    public static var shared:Number = 1.5;
    public function Constructors(a:int = 1, b:String = "x", ...rest) {
        super();
        _v = a + LIMIT;
        extra = b + rest.length;
    }
    public function chain():int {
        super.toString();
        return _v;
    }
    public function get value():int { return _v; }
    public function set value(v:int):void { _v = v; }
}
}
