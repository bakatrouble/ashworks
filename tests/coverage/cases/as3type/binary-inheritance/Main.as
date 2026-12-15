package {
  import lib.*;
  public class Main extends Base implements IBase {
    public function Main() { super(); }
    override public function run():String { return "main"; }
    public function extra():String { return "extra"; }
  }
}
