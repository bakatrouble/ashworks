package {
  public class Flow {
    public function Flow() {}
    public function run(x:int):int {
      var r:int = 0;
      if (x > 0) { r = 1; } else if (x < 0) { r = -1; } else { r = 0; }
      for (var i:int = 0; i < x; i++) { if (i == 3) continue; r += i; }
      while (r < 10) { r++; }
      do { r--; } while (r > 5);
      for (var k:String in {a:1, b:2}) { r += int(k.length); }
      for each (var v:int in [1,2,3]) { r += v; }
      outer: for (var j:int = 0; j < 3; j++) {
        switch (j) { case 0: r++; break; case 1: case 2: r += 2; break; default: break outer; }
      }
      try { throw new Error("x"); }
      catch (e:Error) { r += e.message.length; }
      finally { r++; }
      return r;
    }
  }
}
