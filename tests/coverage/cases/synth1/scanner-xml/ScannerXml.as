package {
public class ScannerXml {
    public function dynName(tagName:String):XML {
        return <{tagName} attr="v"><child>text</child></{tagName}>;
    }
    public function attrExpr(v:String):XML {
        return <a b={v} c="str" d='sq'><inner/></a>;
    }
    public function markup():XML {
        return <root><!-- a - b --><![CDATA[x < y]]><?pi data?><ns:kid xmlns:ns="urn:x">t</ns:kid></root>;
    }
    public function names():XML {
        return <my-tag xmlns:ns="urn:x" ns:attr="1"><ns:child/></my-tag>;
    }
    public function badAttr(v:String):XML {
        return <a b=123/>;
    }
    public function badTrail():XML {
        return <a-/>;
    }
    public function badName():XML {
        return <1bad/>;
    }
}
}
