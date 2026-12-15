package {
public class TryFinallyControl {
    public function f():int {
        var x:int = 0;
        try { x = 1; throw new Error("e"); }
        catch (e:TypeError) { x = 2; }
        catch (e:Error) { x = 3; throw e; }
        finally { x += 10; }
        return x;
    }
    public function g():int {
        var s:int = 0;
        for (var i:int=0; i<3; i++) {
            try { if (i==1) continue; s += i; }
            finally { s += 100; }
        }
        try { return s; }
        finally { s += 1000; }
    }
    public function h():int {
        var s:int = 0;
        try { var o:* = null; o.m(); }
        catch (e:*) { return -1; }
        finally { s = 42; }
        return s;
    }
    public function run():void { trace(f(), g(), h()); }
}
}
