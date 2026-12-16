package {
import flash.utils.Dictionary;
public class QualifiedAccess {
    public namespace pub = "http://example.com/pub";
    public namespace priv = "http://example.com/priv";
    pub var slot:int = 1;
    priv var privSlot:String = "p";
    public var holder:Object = {};
    public function run():void {
        pub::slot = 10;
        priv::privSlot = "q";
        holder[pub::slot] = "v";
        pub::[priv::privSlot] = 3;
        var a:int = pub::slot;
        var b:String = priv::privSlot;
        var c:* = holder[pub::slot];
        var q:* = pub::[priv::privSlot];
        trace(a, b, c, q);
    }
}
}
