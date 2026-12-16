package {
public class ConstMixed {
    public static const A:uint = (0xFFFFFFFF + 1) - 2;
    public static const B:Number = 1e10 / 3 + -0.5;
    public static const C:String = ("a" + "b") + 3 + true;
    public static const D:Boolean = (1 != 2) && (3 <= 4) || !false;
    public static const E:int = (true ? 7 : 8) + (false ? 1 : 0);
    public static const F:int = ~7 + -(-3) + +2;
    public static const G:int = (5 << 2) | (16 >> 2) ^ 1;
    private static const H:* = null;
    public function value():* { return [A, B, C, D, E, F, G, H]; }
}
}
