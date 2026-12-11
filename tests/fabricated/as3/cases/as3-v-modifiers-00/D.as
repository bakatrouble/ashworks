package {
public dynamic class D {
public static const S:String = "s";
public final function fin():String { return "f"; }
public function a():String { var f:Function = function():String { return "a"; }; return f(); }
}
}
