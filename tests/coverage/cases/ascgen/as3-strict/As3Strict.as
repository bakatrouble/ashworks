package {
public class As3Strict {
    public function run(v:String):void {
        var a:String = "x";
        var b:int = a.length;
        var c:Boolean = b > 0;
        trace(v, b, c);
    }
}
}
