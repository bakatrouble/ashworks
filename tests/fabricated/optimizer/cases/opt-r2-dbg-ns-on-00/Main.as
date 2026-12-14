package { import flash.display.Sprite; public class Main extends Sprite {
 public namespace ns; ns function f():void { trace(1); }
 public function Main() { ns::f(); }
} }
