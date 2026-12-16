package {
public class ConfigContainers {
    [Bindable]
    CFG::B public var removed:int = 1;
    [Bindable]
    public var kept:int = 2;
    public function run():String {
        var s:String = "";
        if (CFG::S == "on" && !CFG::B) s += "d";
        if (CFG::I + 1 == 4) s += "e";
        return s;
    }
}
}
