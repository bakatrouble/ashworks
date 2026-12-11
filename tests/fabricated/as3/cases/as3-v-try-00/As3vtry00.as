package {
import flash.display.Sprite;
public class As3vtry00 extends Sprite {
public function As3vtry00() {
try {
throw new TypeError("t");
} catch (e:TypeError) {
trace("te");
} catch (e:Error) {
trace("e");
} finally {
trace("fin");
}
}
}
}
