package {
public class BadDescAssign extends CGBase {
    public function badAssign(xml:XML):void {
        xml..bp = "x";
    }
}
}
