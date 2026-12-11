package {
  import com.acme.Bar;
  import com.acme.Foo;
  public class Main {
    public function Main() {
      var f:Foo = new Foo();
      var b:Bar = new Bar();
      trace(f.hello("bob") + b.twice("al"));
    }
  }
}
