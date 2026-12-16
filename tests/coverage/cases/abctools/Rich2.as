package cov {
  [Embed(source="y.png")]
  public class Rich2 extends Object implements IFace {
    private var _n:Number = 1.5e300;

    public var slots:Vector.<int> = new Vector.<int>(3, true);
    public function Rich2() { super(); }
    public function ifaceMethod():void {}
    public function typedOps(b:Object, o:Object, x:XML):* {
      var i:int = b.readByte();
      b.writeByte(i); b.writeInt(i); b.writeDouble(_n);
      var v:* = o["dyn"];
      o["dyn"] = v;
      var t:* = (x..tag).@name;
      var c:Boolean = (o is Rich2);
      var s:String = o as String;
      var z:* = typeof o;
      var q:* = v in o;
      i++; i--; ++i; --i;
      _n = -_n; _n = !c; _n = ~i;
      return [i, v, t, c, s, z, q];
    }
    public function callOps(f:Function, o:Object, ...rest):void {
      f.apply(o, rest);
      f.call(o, 1, 2);
      o.ifaceMethod();
      var C:Class = Rich2;
      var inst:* = new C();
      rest.push(inst);
    }
    public function labelOps(a:int):int {
      var r:int = 0;
      outer: for (var i:int=0;i<10;i++) {
        for (var j:int=0;j<10;j++) { if (j==a) break outer; r += i*j; }
      }
      return r;
    }
  }
  interface IFace { function ifaceMethod():void; }
}
