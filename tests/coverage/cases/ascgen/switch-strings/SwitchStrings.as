package {
public class SwitchStrings {
    public function run(key:String, n:int):int {
        var s:int = 0;
        switch (key) {
            case "a": s += 1;
            case "b": s += 2; break;
            case "c": s += 3; break;
            default: s += 10;
        }
        switch (n) {
            case 1: case 2: s *= 2; break;
            default:
                switch (n) { case 7: s = 99; break; default: s = -1; }
        }
        return s;
    }
}
}
