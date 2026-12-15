package {
public class Counter {
  private var _value:int;
  public function Counter(v:int) { this._value = v; }
  public function get value():int { return this._value; }
  public function set value(v:int):void { this._value = v < 0 ? 0 : v; }
  public function increment():void { this._value++; }
  public function describe():String { return "counter=" + this._value; }
}
}
