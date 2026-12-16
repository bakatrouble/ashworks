package {
public class WithAndLabels {
    public function run():int {
        var o:Object = {a:1,b:2,c:3};
        var s:int = 0;
        with (o) {
            a = 10;
            s += a + b;
        }
        outer: for (var i:int=0; i<4; i++) {
            inner: for (var j:int=0; j<4; j++) {
                if (j == 1) continue outer;
                if (i == 2) break outer;
                s += i*j;
            }
        }
        var k:int = 0;
        lab: while (true) { k++; if (k>2) break lab; }
        return s + o.a + k;
    }
}
}
