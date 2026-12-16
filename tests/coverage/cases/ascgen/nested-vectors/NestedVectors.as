package {
public class NestedVectors {
    public var grid:Vector.<Vector.<int>> = new Vector.<Vector.<int>>();
    public var fixed:Vector.<int> = new <int>[1,2,3];
    public function run():void {
        var row:Vector.<int> = new <int>[4,5];
        grid.push(row);
        grid.push(new <int>[6]);
        var v:* = grid[0][1];
        grid[0][0] = 9;
        fixed.splice(1,1);
        var list:Vector.<String> = Vector.<String>(["a","b"]);
        trace(v, grid.length, fixed.length, list.length);
    }
}
}
