package {
public class XmlNames {
    public function run():void {
        var x:XML = <root xmlns="urn:a" id="1"><child a="1">one</child><child a="2">two</child></root>;
        var q:XML = <ns:tag xmlns:ns="urn:b" ns:attr="v"/>;
        var e:String = x.@a;
        var wildcard:XMLList = x..*;
        var pred:XMLList = x.child.(@a == "1");
        var dyn:XML = <dyn>{x.@a}</dyn>;
        var n:Namespace = x.namespace("ns");
        default xml namespace = new Namespace("urn:a");
        trace(e, q, wildcard, pred, dyn, n.uri);
    }
}
}
