package {
public class Flow {
    public function loops(n:int):int {
        var sum:int = 0;
        var i:int;
        for (i = 0; i < n; i++) {
            if (i == 3) continue;
            sum += i;
        }
        while (n > 0) {
            n--;
            if (n == 2) break;
        }
        do { sum++; } while (sum < 5);
        for (var k:String in { a: 1, b: 2 }) { sum++; }
        for each (var v:int in [1, 2, 3]) { sum += v; }
        outer: for (i = 0; i < 3; i++) {
            inner: for (var j:int = 0; j < 3; j++) {
                if (j == 1) continue outer;
                if (j == 2) break outer;
            }
        }
        switch (n) {
            case 0: sum += 1; break;
            case 1:
            case 2: sum += 2; break;
            default: sum += 3;
        }
        var t:int = n > 0 ? n : -n;
        try {
            throw new Error("x");
        } catch (e:Error) {
            sum += 1;
        } finally {
            sum += 2;
        }
        return sum + t;
    }
}
}
