package {
public class IndexedInc {
    public var arr:Array = [1,2,3];
    public var map:Object = {k:5};
    public var i:int = 0;
    public function run():void {
        var a:int = arr[0]++;
        var b:int = ++arr[1];
        var c:int = arr[i]--;
        var d:int = --arr[i];
        var e:int = map["k"]++;
        var f:int = ++map.k;
        var g:int = map[i]++;
        trace(a,b,c,d,e,f,g);
    }
}
}
