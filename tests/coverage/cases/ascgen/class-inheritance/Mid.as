package {
public class Mid implements IRoot {
    protected var _n:int = 2;
    public static var COUNT:int = 0;
    public function Mid(n:int=2) { _n = n; COUNT++; }
    public function size():int { return _n; }
    public function get label():String { return "mid"; }
}
}
