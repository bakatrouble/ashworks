package {
  import mx.resources.ResourceManager;
  public class Main {
    public function Main() {
      var s:String = ResourceManager.getInstance().getString("probeBundle", "greeting");
    }
  }
}
