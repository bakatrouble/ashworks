package {
public class LintWarn {
    public function run(x:int):int {
        var y:int = 0;
        if (y = x) y++;
        while (x > 0) { x--; if (x == 2) break; }
        return y;
    }
}
}
