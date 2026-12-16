package {
public class IsAsTypeof {
    public function run(v:*):void {
        var a:Boolean = v is String;
        var b:* = v as Number;
        var c:String = typeof(v);
        var d:Boolean = "a" in {a:1};
        var e:Boolean = v is Array && v as Array != null;
        var f:Boolean = (v is int) || (v is uint) || (v is Number);
        trace(a,b,c,d,e,f);
    }
}
}
