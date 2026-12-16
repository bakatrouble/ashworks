package {
public class ParserPrimary {
    public function a():void {
        var x:* = private;
        var y:* = public;
        var z:* = protected;
        var c:int = (1, 2);
        trace(x, y, z, c);
    }
    public function b():void {
        var p:* = package;
        trace(p);
    }
}
}
