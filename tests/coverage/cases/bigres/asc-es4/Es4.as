package {
public class Es4 {
    public function forms():Number {
        use decimal;
        use int;
        use double;
        use Number;
        use rounding half_up;
        use precision 34;
        var a = 1m;
        var b = 1.5m;
        var c = .5m;
        var d = 5.m;
        var e = 1e3m;
        var f = 1E-3m;
        var h = 12345678901234567890m;
        var i = 1d;
        var j = 2.5d;
        var k = 7i;
        var l = 9u;
        var m = 0m;
        var n = -0m;
        var o = 1E+6176m;
        var p = 1E-6176m;
        var q = 9999999999999999999999999999999999m;
        return Number(a + b + c + d + e + f + h + i + j + k + l + m + n + o + p + q);
    }
    public function usages():Number {
        use uint;
        var a = 4294967295;
        var b = 0xffffffff;
        var c = 1u;
        return a + b + c;
    }
    public function ints():int {
        use int;
        var a = 2147483647;
        var b = 0x7fffffff;
        var c = 010;
        var d = 5i;
        var e = a + b + c + d;
        var f = e * 2 - 1;
        return f;
    }
    public function doubles():Number {
        use double;
        var a = 1.5;
        var b = 1e10;
        var c = 3d;
        return a + b + c;
    }
    public function plain():Number {
        use Number;
        var a = 1.5;
        var b = 2;
        return a + b;
    }
    public function roundings(x:Number):Number {
        use rounding half_even;
        var a = x + 1.5m;
        use rounding half_down;
        var b = x + 2.5m;
        use rounding down;
        var c = x + 3.5m;
        use rounding up;
        var d = x + 4.5m;
        use rounding floor;
        var e = x + 5.5m;
        use rounding ceiling;
        var f = x + 6.5m;
        use rounding half_up;
        var g = x + 7.5m;
        return Number(a + b + c + d + e + f + g);
    }
    public function precisions():Number {
        use decimal;
        use precision 1;
        var a = 1.2345m;
        use precision 9;
        var b = 1.2345m;
        var c = 1.2345m;
        use precision 34;
        var d = 1.2345m;
        use precision 10;
        var e = 1.2345m;
        return Number(a + b + c + d + e);
    }
    public function constFold():Number {
        use decimal;
        const A = 1.5m + 2.5m;
        const B = 3m * 4m - 1m / 2m;
        const C = 10m % 3m;
        const D:int = 7 + 8;
        const E:uint = 0xffffffff;
        const F = -1.5m;
        const G:Boolean = 1.5m < 2.5m;
        return Number(A + B + C + D + E + F) + (G ? 1 : 0);
    }
    public function intFold():int {
        use int;
        const A:int = 010 + 0x10;
        const B:int = 5i * 2;
        return A + B;
    }
}
}
