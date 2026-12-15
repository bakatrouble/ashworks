package {
public class ConstBinary {
    public static const IMOD0:int = 5 % 0;
    public static const IDIV:int = 5 / 2;
    public static const U0:uint = 5 / 0;
    public static const UMOD0:uint = 5 % 0;
    public function m(a:int, b:int, u:uint, v:uint, s:String, x:XML):void {
        var i1:int = a + b;
        var i2:int = a - b;
        var i3:int = a * b;
        var i4:int = a / b;
        var i5:int = a % b;
        var i6:int = a << b;
        var i7:int = a >> b;
        var i8:int = a & b;
        var i9:int = a | b;
        var i10:int = a ^ b;
        var u1:uint = u + v;
        var u2:uint = u * v;
        var u3:uint = u / v;
        var u4:uint = u % v;
        var u5:uint = u - v;
        var cmp1:Boolean = (null == a);
        var cmp2:Boolean = (a == null);
        var cmp3:Boolean = (s == a);
        var cmp4:Boolean = (x == "str");
        var cmp5:Boolean = (a == s);
        var cmp6:Boolean = (null == true);
        trace(i1, i2, i3, i4, i5, i6, i7, i8, i9, i10, u1, u2, u3, u4, u5, cmp1, cmp2, cmp3, cmp4, cmp5, cmp6);
    }
}
}
