package {
  public class Expr {
    private var f:Function;
    public function Expr() {}
    public function ops(a:int, b:int, s:String, o:Object):* {
      var x:* = a + b - a * b / (a % b || 1);
      x = (a == b) ? (a != b ? a : b) : (a === b ? 1 : 0);
      x = a < b && b > a || a <= b || b >= a;
      x = (a & b) | (a ^ b) << 1 >> 1 >>> 1;
      x = !a || ~b || typeof s || delete o.p || void a;
      x = a++ + --b + (s as String) + (o is Object);
      x += 1; x -= 2; x *= 3; x /= 4; x %= 5; x &= 6; x |= 7; x ^= 8; x <<= 1; x >>= 1; x >>>= 1;
      x = [1, 2, a + b, {p: s, q: [3, 4]}];
      x = {a: 1, "b": 2, c: function(z:int):int { return z * 2; }};
      f = function(...rest):* { return rest.length; };
      return f(a, b) + new Object().toString() + o["p"] + o.p + this.f;
    }
  }
}
