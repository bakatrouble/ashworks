package flowprobe {
    public class FlowRich {
        public function flow(x:int):int {
            var total:int = 0;
            for (var i:int = 0; i < x; i++) {
                if (i % 2 == 0) { continue; }
                total += i;
            }
            while (total > 100) { total -= 10; if (total < 0) break; }
            do { total++; } while (total < 5);
            for (var k:String in {a:1, b:2}) { total++; }
            for each (var v:int in [1,2,3]) { total += v; }
            switch (x) {
                case 0: total = 1; break;
                case 1: total = 2; break;
                default: total = 3; break;
            }
            try {
                if (x < 0) throw new Error("neg");
            } catch (e:Error) {
                total = -1;
            } finally {
                total++;
            }
            with ({m: 4}) { total += m; }
            labeled: for (var j:int = 0; j < 3; j++) {
                if (j == 1) continue labeled;
                if (j == 2) break labeled;
            }
            return total;
        }
    }
}
