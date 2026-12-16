package {
public class Base {
    public var prop:int = 3;
    public function Base() { prop = 5; }
    public function get val():int { return prop; }
    public function set val(v:int):void { prop = v; }
    public function ping():String { return "base"; }
}
}
