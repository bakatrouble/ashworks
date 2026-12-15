package {
public class VectorTypeArgs {
    public var a:Vector.<int> = new <int>[1,2,3];
    public var b:Vector.<*> = new <*>[1,"x",null];
    public var c:Vector.<Vector.<String>> = new Vector.<Vector.<String>>();
    public var d:Vector.<Number>;
    public function run():void {
        var star:Vector.<*> = new <*>[a];
        c.push(new <String>["p","q"]);
        d = new Vector.<Number>(2, true);
        d[0] = 1.5;
        trace(a.length, b.length, c.length, d.length, star.length);
    }
}
}
