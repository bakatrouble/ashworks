import mx.controls.Label;
public var plain:String = 'x';
public function get computed():String { return plain; }
public function bad():void { var x:int = notDeclared; }
