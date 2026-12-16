package {
public class XmlOps {
    public function run():void {
        default xml namespace = new Namespace("http://example.com/ns");
        var x:XML =
            <root xmlns="http://example.com/ns">
                <child a="1">one</child>
                <child a="2">two</child>
            </root>;
        var desc:XMLList = x..child;
        var children:XMLList = x.child;
        var attrs:XMLList = x.@a;
        var wildcard:XMLList = x.*;
        var named:XMLList = x.child.(@a == "1");
        delete x.child[0];
        var ns:Namespace = x.namespace();
        trace(desc.length(), children.length(), attrs.length(),
              wildcard.length(), named.length(), ns.uri);
    }
}
}
