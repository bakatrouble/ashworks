package {
import flash.display.Sprite;
public class Main extends Sprite {
  public function Main() {
    super();
    trace(Math.floor(3.7));
    trace(Math.ceil(3.2));
    trace(Math.round(2.5));
    trace(Math.round(-2.5));
    trace(Math.max(1, 9, 4));
    trace(Math.min(1, 9, 4));
    trace(Math.abs(-7));
    trace(Math.pow(2, 10));
    trace(Number("3.5") + 1);
    trace((3.14159).toFixed(2));
    trace((255).toString(16));
    trace(parseInt("42px", 10));
    trace(parseFloat("2.5x"));
    trace(isNaN(Number("zz")));
    trace(isFinite(1 / 0));
    trace(int("12"));
    trace(uint(-1));
  }
}
}
