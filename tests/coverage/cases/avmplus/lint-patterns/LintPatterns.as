package {
public class LintPatterns {
    public function assignInCondition(x:int):int {
        var y:int = 0;
        if (y = x) { y++; }
        while (y = x) { break; }
        return y;
    }

    public function fallthrough(x:int):int {
        switch (x) {
            case 0: x += 1;
            case 1: x += 2;
            default: return x;
        }
    }

    public function loose(a:Object, b:Object):Boolean {
        return a == b != null;
    }

    public function missingReturn(x:int):* {
        if (x > 0) return x;
    }
}
}
