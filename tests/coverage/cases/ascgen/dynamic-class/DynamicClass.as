package {
public dynamic class DynamicClass {
    public function run():int {
        var d:Object = new Object();
        d["a"] = 1;
        d.b = 2;
        d["c"] = 3;
        var s:int = 0;
        for (var k:* in d) s += int(d[k]);
        for each (var v:* in d) s += int(v);
        var own:Boolean = d.hasOwnProperty("a");
        this.x = 10;
        this["y"] = 20;
        for (var p:* in this) s += int(this[p]);
        return s + (own?1:0);
    }
}
}
