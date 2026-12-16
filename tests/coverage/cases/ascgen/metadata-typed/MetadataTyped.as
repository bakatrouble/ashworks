package {
[Bindable]
[Custom(name="x", value=1, flag=true, nested="a,b")]
public class MetadataTyped {
    [Include("public")]
    public var prop:int = 1;
    [Custom(x=2)]
    public function meth(a:int):int { return a; }
    [Bindable(event="change")]
    public function get val():int { return prop; }
}
}
