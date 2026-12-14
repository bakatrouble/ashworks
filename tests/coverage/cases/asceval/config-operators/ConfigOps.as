package {
public class ConfigOps {
    public function run():String {
        var s:String = "";
        if (CFG::I + 2 == 6) s += "a";
        if (CFG::I - 1 > 0) s += "b";
        if (CFG::I * 2 >= 8) s += "c";
        if (CFG::I / 2 <= 2) s += "d";
        if (CFG::I % 2 == 0) s += "e";
        if ((CFG::I & 3) == 0) s += "f";
        if ((CFG::I | 4) == 4) s += "g";
        if ((CFG::I ^ 1) == 5) s += "h";
        if ((CFG::I << 1) == 8) s += "i";
        if ((CFG::I >> 1) == 2) s += "j";
        if ((CFG::I >>> 1) == 2) s += "k";
        if (CFG::B && CFG::S == "on") s += "l";
        if (CFG::B || CFG::N != 3.5) s += "m";
        if (!CFG::B) s += "n";
        if (CFG::S < "z") s += "o";
        if (CFG::N > 3.0) s += "p";
        if (CFG::I === 4) s += "q";
        if (CFG::I !== 5) s += "r";
        if (CFG::U == 4294967295) s += "s";
        if (CFG::S + "!" == "on!") s += "t";
        return s;
    }
}
}
