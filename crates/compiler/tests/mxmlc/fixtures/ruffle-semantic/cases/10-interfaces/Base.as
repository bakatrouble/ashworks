package {
public class Base {
  public function Base() {}
  public function who():String { return "base"; }
  public function callWho():String { return "via:" + this.who(); }
}
}
