package {
public class FlowClassErrors {
    public var a:SubUnknown;
    public var b:SubFinal;
    public var c:SubIface;
    public var d:ImplClass;
    public var e:ImplUnknown;
    public var f:DupImpl;
    public function FlowClassErrors():void {
        trace(new SubUnknown(), new SubFinal(), new SubIface(), new ImplClass(), new ImplUnknown(), new DupImpl());
    }
}
}
