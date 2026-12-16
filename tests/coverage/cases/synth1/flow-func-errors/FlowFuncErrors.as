package {
public class FlowFuncErrors {
    public final virtual function a():void {}
    public static virtual function b():void {}
    public static override function c():void {}
    public static dynamic function d():void {}
    private function FlowFuncErrors():void {}
    public function noBody():void;
    public native function nat():void {}
    public static final function fin():void {}
    public function nested():void {
        function get nestedAcc():int { return 1; }
        trace(nestedAcc);
    }
}
}
