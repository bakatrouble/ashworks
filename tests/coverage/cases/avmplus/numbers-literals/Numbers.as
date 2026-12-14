package {
public class Numbers {
    public function literals():void {
        var a:int = 0;
        var b:int = 127;
        var c:int = -2147483648;
        var d:int = 2147483647;
        var e:uint = 4294967295;
        var f:uint = 0xFFFFFFFF;
        var g:uint = 0x7FFFFFFF;
        var h:Number = 1.5;
        var i:Number = -0.0;
        var j:Number = 1e10;
        var k:Number = 1e-10;
        var l:Number = 0x10;
        var m:Number = 9007199254740993;
        var n:Number = 3.14159265358979323846;
        var o:Number = 1.7976931348623157e308;
        var p:Number = 4.9e-324;
        var q:int = 0000123;
        var r:uint = 0xFFFFFFFFFFFF;
        trace(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r);
    }
}
}
