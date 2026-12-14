package {
public class LintCalls {
    public function run():void {
        var a:Boolean = new Boolean();
        var b:Number = new Number("");
        var x:* = new XML();
        var arr:Array = Array("1");
        var d:Date = new Date();
        var y:* = d.getYear();
        var q:* = Object(null);
        trace(a, b, x, arr, y, q);
    }
}
}
