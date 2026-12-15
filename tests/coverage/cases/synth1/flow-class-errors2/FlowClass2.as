package {
public class FlowClass2 {
    public var ca:CircA;
    public var cb:CircB;
    public var fs:FwdSub;
    public function FlowClass2():void {
        var a:CircA = new CircA();
        var b:CircB = new CircB();
        var f:FwdSub = new FwdSub();
        trace(a, b, f);
    }
    public function m():void {
        class InnerNested { public var iv:int; }
        trace(InnerNested);
    }
}
}
