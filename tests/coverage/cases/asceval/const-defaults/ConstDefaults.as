package {
public class ConstDefaults implements I {
    public static const K:int = 10;
    public function m(a:int = K):int { return a; }
    public function n(b:String = "x", c:Number = 1, d:Boolean = false, e:Object = null):String {
        return b + c + d + e;
    }
    public function o(...rest):void { trace(rest.length); }
}
}
