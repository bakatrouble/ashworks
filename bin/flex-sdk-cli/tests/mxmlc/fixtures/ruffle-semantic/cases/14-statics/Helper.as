package {
public class Helper {
  private static var _init:int = markStatic();
  public static var count:int = 10;
  public function Helper() {}
  private static function markStatic():int { trace("helper-static"); return 0; }
  public static function tag():String { return "helper"; }
  public static function bump():void { count++; }
}
}
