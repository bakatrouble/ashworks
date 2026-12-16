package {
public class FlowFuncCommon {
    public var defVal:int = 7;
    public function named():void {
        var fact:Function = function f(n:int):int { return n <= 1 ? 1 : n * f(n - 1); };
        trace(fact(5));
    }
    public function inWith():void {
        var holder:Object = {innerVal: 42};
        with (holder) {
            var wf:Function = function():int { return innerVal; };
            trace(wf());
        }
    }
    public function inCatch():void {
        try { throw new Error("boom"); } catch (e:Error) {
            var cf:Function = function():String { return e.message; };
            trace(cf());
        }
    }
    public function withDef(x:int = this.defVal):int { return x; }
    public function shadowArgs(arguments:Array):int { return arguments.length; }
    public function useArgs():void {
        var arguments:Array = [1, 2];
        trace(arguments.length);
    }
}
}
