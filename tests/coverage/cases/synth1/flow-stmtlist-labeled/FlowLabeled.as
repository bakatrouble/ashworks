package {
public class FlowLabeled {
    public function m():void {
        lbl: var a:int = 1;
        lbl3: function inner():int { return a; }
        trace(inner());
    }
}
}
