package {
public class MuAsIncludeMissing {
    public function MuAsIncludeMissing() {}
    public function run():String { return "hi"; }
    private var count:int = 0;
    public function add(a:int, b:int = 2, ...rest):int {
        var s:String = "a\tb\nc";
        if (a > 0) { count += a; } else { count -= 1; }
        for (var i:int = 0; i < 3; i++) { count += i; }
        return count + b;
    }
}include "no-such-file.as";
}
}
