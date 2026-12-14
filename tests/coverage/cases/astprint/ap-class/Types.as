package test.pkg {
  import flash.display.Sprite;
  use namespace myns;
  [Bindable] [Embed(source="x.png")]
  public final class Types extends Sprite implements IFace {
    public static const K:int = 3;
    private namespace myns = "http://example.com/myns";
    internal var iv:String = "i";
    protected var pv:uint = 2;
    public var vec:Vector.<int> = new Vector.<int>();
    public function Types(a:int = 1, ...rest:*) { super(); }
    public function get value():int { return K; }
    public function set value(v:int):void { iv = String(v); }
    override public function toString():String { return "Types"; }
    myns function hidden():void {}
    public interface IFace { function f():void; }
  }
}
