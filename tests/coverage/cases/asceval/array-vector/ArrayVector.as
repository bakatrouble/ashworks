package {
public class ArrayVector {
    public static const ITEMS:Array = [1, 2, [3, 4], , {a: 1, "b": 2}];
    public var vec:Vector.<int> = new <int>[1, 2, 3];
    public var nested:Vector.<Vector.<String>> = new Vector.<Vector.<String>>();
    public function run():* {
        var a:Array = [];
        var b:Array = [1, 2,];
        var c:Object = {x: 1, y: [2, 3], "z": {k: 4}};
        var d:Vector.<uint> = new <uint>[1, 2];
        vec.push(4);
        nested.push(new <String>["a", "b"]);
        return [a, b, c, d, ITEMS, vec, nested];
    }
}
}
