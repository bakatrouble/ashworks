package {
public class FlowIfaceErrors {
    public function FlowIfaceErrors():void {
        var a:IBase = new WrongSig();
        var b:IBase = new MissingImpl();
        var c:IGetter = new GetterVsMethod();
        var d:IBad = null;
        trace(a, b, c, d, IBad, IBase);
    }
}
}
