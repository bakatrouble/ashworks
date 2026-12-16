package {
public class ConstDefaults {
    public var someVar:int = 1;
    public function a(u:uint = -1):void {}
    public function b(u:uint = 1.5):void {}
    public function c(u:uint = 2.0):void {}
    public function d(i:int = 1.5):void {}
    public function e(i:int = 4294967295):void {}
    public function f(b:Boolean = 1):void {}
    public function g(s:String = 5):void {}
    public function h(a:Array = "x"):void {}
    public function fn(f:Function = 5):void {}
    public function cl(c:Class = 5):void {}
    public function n(num:Number = "x"):void {}
    public function nb(b:Boolean = null):void {}
    public function sn(s:String = null):void {}
    public function nn(num:Number = null):void {}
    public function unk(x:NoSuchType = 1):void {}
    public function badret():NoSuchReturn { return null; }
    public function nonconst(x:int = someVar):void {}
    public function restbad(...rest:String):void {}
    public function restok(...rest:Array):void {}
}
}
