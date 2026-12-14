package {
public class BinaryOps {
    public function ops(a:int, b:int, o:Object):void {
        var r:Number;
        r = a + b;
        r = a - b;
        r = a * b;
        r = a / b;
        r = a % b;
        r = a & b;
        r = a | b;
        r = a ^ b;
        r = a << 2;
        r = a >> 2;
        r = a >>> 2;
        var bo:Boolean;
        bo = a < b;
        bo = a > b;
        bo = a <= b;
        bo = a >= b;
        bo = a == b;
        bo = a != b;
        bo = a === b;
        bo = a !== b;
        bo = a && b;
        bo = a || b;
        bo = a in o;
        bo = a is int;
        bo = a as Number;
        r = (a, b);
        trace(r, bo);
    }
}
}
