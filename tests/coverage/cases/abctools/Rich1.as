package cov {
  [Embed(source="x.png")]
  public class Rich1 {
    private static const SI:int = 7;
    private static const SU:uint = 4000000000;
    private static const SD:Number = 3.14159;
    public var v:String = "hello";
    public function Rich1(a:int = 3) { v = "ctor" + a; }
    public function arithmetic(x:int, y:int):Number {
      var z:Number = x + y;
      z = x - y; z = x * y; z = x / y; z = x % y;
      z = (x << 2) | (y & 7) ^ (x >>> 1);
      return z;
    }
    public function control(a:int):int {
      var r:int = 0;
      if (a > 0) r = 1; else if (a < 0) r = -1;
      for (var i:int = 0; i < a; i++) r += i;
      while (r > 100) r -= 100;
      do { r++; } while (r < 0);
      switch (a) { case 1: r = 11; break; case 2: r = 22; break; default: r = 33; }
      try { throw new Error("x"); } catch (e:Error) { r = 99; } finally { r++; }
      return r;
    }
    public function objects():void {
      var o:Object = { a: 1, b: "two" };
      var arr:Array = [1, 2, 3];
      var f:Function = function(n:int):int { return n * 2; };
      o.p = arr[0];
      delete o.a;
      for (var k:String in o) { arr.push(k); }
      for each (var v2:* in arr) { o.q = v2; }
      f(3);
    }
    public function names(d:XML):String {
      var q:QName = new QName("http://x", "local");
      return d.@attr + q.localName;
    }
  }
}
