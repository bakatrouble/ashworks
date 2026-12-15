package {
public class CodegenDesc extends CGBase {
    public function m(xml:XML, dyn:Object):void {
        trace(xml..bp);
        trace(xml..a::b);
        delete dyn.x;
        var lv:int = 1;
        var delRes:Boolean = delete lv;
        delete lv;
        trace(delRes);
    }
    public function badSuper():void {
        delete super..bp;
    }
}
}
