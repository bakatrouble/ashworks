package {
public class Impl implements IMid, IExtra {
private var _n:String;
private var _p:int;
public function base():String { return "b"; }
public function get myProp():int { return _p; }
public function set myProp(v:int):void { _p = v; }
public function getName():String { return _n; }
public function setName(s:String):void { _n = s; }
public function extra():int { return 1; }
}
}
