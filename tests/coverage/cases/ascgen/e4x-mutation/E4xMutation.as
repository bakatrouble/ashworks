package {
public class E4xMutation {
    public function run():void {
        var ns:Namespace = new Namespace("urn:e4x");
        default xml namespace = ns;
        var x:XML = <root><child id="1">a</child><child id="2">b</child></root>;
        x.@id = "root";
        x.child[0].@id = "9";
        x.child[1] = <child id="3">c</child>;
        x.ns::extra = "q";
        var d:XMLList = x..ns::*;
        var at:String = x.@id;
        delete x.@id;
        delete x.child[0];
        trace(x.toXMLString(), d.length(), at);
    }
}
}
