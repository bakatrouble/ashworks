package {
public class Cond {
    public function run():String {
        var s:String = "";
        if (CONFIG::DEBUG) s += "D";
        if (CONFIG::RELEASE) s += "R";
        if (CONFIG::DEBUG && CONFIG::VERSION > 2) s += "X";
        if (!CONFIG::BAR || CONFIG::BAR == "yes") s += "Y";
        if (CONFIG::VERSION >= 3 && CONFIG::VERSION <= 4) s += "Z";
        var b:Boolean = CONFIG::DEBUG ? true : false;
        return s + b;
    }
}
}
