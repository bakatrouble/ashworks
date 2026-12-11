package {
import flash.display.Sprite;
public class As3wexcept00 extends Sprite {
public function As3wexcept00() {
try {
throw new Custom1("boom");
} catch (e:Custom1) {
trace(e.kind());
} catch (e:Error) {
trace("err:" + e.message);
} finally {
trace("fin");
}
trace(Stack1.run());
}
}
}
