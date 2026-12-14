package {
  public class Hello {
    private var n:int = 7;
    public function Hello() { n = 1; }
    public function add(a:int, b:int):int { return a + b + n; }
  }
}
