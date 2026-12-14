package {
    [Bindable(event="changed")]
    [Custom(1, true, "s", -2.5, null)]
    [Alternate]
public class MetaAttrs {
    [Bindable]
    public var value:int = 1;
    [Inspectable(defaultValue="x", enumeration="a,b,c")]
    public var mode:String = "a";
    [Deprecated(replacement="run")]
    public function old():int { return value; }
    public function run():int { return old(); }
}
}
