package {
  [ProbeMeta("class")]
  public class Main extends Base implements IFace {
    [ProbeMeta("member")]
    public var value:int = 3;
    public function Main() { super(); }
    override public function run():String { return "main:" + value; }
    public function get computed():String { return run(); }
  }
}
