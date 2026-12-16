package {
public class FlowVarbind {
    public final virtual var a:int;
    native var b:int;
    virtual var c:int;
    public var dup:int = 1;
    public var dup2:int = 2;
    public function dup():void {}
    public function m():void {
        var x;
        var y = 1;
        var u:NoSuchType;
        var d:int = 1;
        var d:int = 2;
        trace(x, y, d);
    }
    public function m2():void {
        var dup:int = 3;
        trace(dup);
    }
}
}
