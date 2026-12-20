package {
public class Derived extends Base {
  public function Derived() { super(); }
  override public function who():String { return "derived"; }
  public function viaSuper():String { return super.who(); }
}
}
