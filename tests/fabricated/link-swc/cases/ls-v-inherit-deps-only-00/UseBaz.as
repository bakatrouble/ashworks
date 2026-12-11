package {
  import com.beta.Baz;
  public class UseBaz {
    public function UseBaz() {
      var z:Baz = new Baz();
      trace(z.greet("zoe"));
    }
  }
}
