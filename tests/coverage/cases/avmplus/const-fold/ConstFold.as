package {
public class ConstFold {
    public static const A:int = 1 + 2 * 3 - 4 / 2;
    public static const B:int = (1 << 4) | (8 >> 1) ^ 3;
    public static const C:uint = 0xFFFFFFFF >>> 8;
    public static const D:Number = 1.5e2 + 0.25 - 3.0;
    public static const E:Boolean = (1 < 2) && !(3 >= 4) || (5 == 5);
    public static const F:String = "a" + "b" + 1 + true;
    public static const G:int = A + B + C + (D > 0 ? 1 : 0);
    private const H:int = -A + +B;
    public function value():int { return G + H; }
}
}
