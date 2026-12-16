package {
public class ClosuresArguments {
    public function makeAdder(n:int):Function {
        var base:int = n;
        function add(x:int=1, ...rest):int {
            var s:int = base + x;
            for each (var r:* in rest) s += int(r);
            return s;
        }
        return add;
    }
    public function recur(n:int):int {
        if (n <= 0) return 0;
        var f:Function = function(m:int):int { return recur(m-1); };
        return n + f(n) + arguments.length;
    }
    public function run():void {
        var a:Function = makeAdder(5);
        trace(a(), a(2,3,4), recur(3));
    }
}
}
