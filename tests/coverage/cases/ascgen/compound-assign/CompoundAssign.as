package {
public class CompoundAssign {
    public var p:int = 1;
    public var arr:Array = [1,2];
    public function run():void {
        var x:int = 5;
        x += 2; x -= 1; x *= 3; x /= 2; x %= 4;
        x &= 7; x |= 8; x ^= 3; x <<= 2; x >>= 1; x >>>= 1;
        p += x; p -= 1; arr[0] += p; arr[1] *= 2;
        trace(x, p, arr[0], arr[1]);
    }
}
}
