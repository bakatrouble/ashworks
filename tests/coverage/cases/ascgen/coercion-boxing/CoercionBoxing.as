package {
public class CoercionBoxing {
    public function run():void {
        var b:Boolean = 1;
        var s:String = 123;
        var n:Number = "3.5";
        var i:int = "42";
        var u:uint = -1;
        var o:Object = 5;
        var d:Number = o as Number;
        var box:Object = new Number(7);
        var un:int = int(box);
        var st:String = String(box);
        var arr:Array = [b,s,n,i,u,o,d,un,st];
        for each (var v:* in arr) trace(typeof(v), v);
    }
}
}
