package {
public class ParserKeywordIdents {
    public var get:int = 1;
    public var set:String = "s";
    public function run(o:Object):void {
        trace(o.get, o.set, o.namespace);
        trace(get, set);
    }
}
}
