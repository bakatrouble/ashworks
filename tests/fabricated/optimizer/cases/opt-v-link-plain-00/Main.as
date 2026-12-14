package {
 public class Main extends Base {
  public function Main() { trace(run()); }
  override public function run():int { return super.run() + 1; }
 }
}
