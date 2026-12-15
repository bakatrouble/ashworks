package {
public class GetterSetter {
    private var _v:int = 1;
    public static var sv:int = 2;
    public function GetterSetter() { _v = 3; }
    public function get readOnly():int { return _v; }
    public function set writeOnly(v:int):void { _v = v; }
    public static function get sval():int { return sv; }
    public static function set sval(v:int):void { sv = v; }
    public function run():void {
        writeOnly = 9;
        GetterSetter.sval = 11;
        trace(readOnly, GetterSetter.sval);
    }
}
}
