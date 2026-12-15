package {
public class LoopsCompare {
    public function run():int {
        var n:int = 5, i:int, s:int = 0;
        var o:Object = {a:1,b:2,c:3};
        var v:Vector.<int> = new <int>[4,5,6];
        for (i = 0; i < n; i++) s += i;
        while (i <= n) { s += i; i++; }
        do { s -= i; i++; } while (i > n);
        for (i = 0; i != n; i++) s += 2;
        for (var k:* in o) s += int(o[k]);
        for each (var e:int in v) s += e;
        var strict:Boolean = (i === n);
        if (i !== 0) s++;
        return s + (strict?1:0);
    }
}
}
