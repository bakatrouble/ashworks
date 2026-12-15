package {
    config namespace CFG;
    CFG const A:int = 1 + 2 * 3;
    CFG const M:int = 10 - 4;
    CFG const D:int = 9 / 2;
    CFG const R:int = 9 % 4;
    CFG const S:String = "x" + "y";
    CFG const T:String = "n=" + 5;
    CFG const T2:String = 5 + "x";
    CFG const B:Boolean = true && false;
    CFG const B2:Boolean = !true;
    CFG const B3:Boolean = !0;
    CFG const B4:Boolean = !"";
    CFG const CMP:Boolean = CFG::A > 5;
    CFG const CMP2:Boolean = "abc" < "abd";
    CFG const CMP3:Boolean = 5 == "5";
    CFG const CMP4:Boolean = true == 1;
    CFG const CMP5:Boolean = "x" == "x";
    CFG const SH:int = 1 << 3;
    CFG const USH:uint = 16 >>> 2;
    CFG const BW:int = (6 & 3) | (8 ^ 1);
    CFG const INFCMP:Boolean = 1e999 > 0;
    CONFIG const DC:int = 5 % 2;
public class CfgFold {
    public function run():String {
        var s:String = "";
        if (CFG::A == 7) s += "a";
        if (CFG::S == "xy") s += "b";
        if (CFG::CMP) s += "c";
        if (CONFIG::DC == 1) s += "d";
        return s;
    }
}
}
