package {
public class FlowNestedIface {
    public function m():void {
        interface InnerIface { function ii():void; }
        trace(InnerIface);
    }
}
}
