package {
public class Un {
    public function f(o:Object, xml:XML):Number {
        use decimal;
        var d = 1.5m;
        d++;
        ++d;
        d--;
        --d;
        var i:int = 1;
        i++;
        ++i;
        i--;
        --i;
        const B:Boolean = true;
        const S:String = "s";
        const U:uint = 7;
        var t1:String = typeof B;
        var t2:String = typeof S;
        var t3:String = typeof U;
        var t4:String = typeof 1;
        var t5:String = typeof "x";
        var t6:String = typeof undefined;
        var a1:String = "" + xml.@a;
        var a2:String = "" + xml;
        var a3:String = String(xml.kid);
        return Number(d) + i + t1.length + t2.length + t3.length + a1.length + a2.length + a3.length;
    }
    public function loops(n:int):int {
        var sum:int = 0;
        while (true) { sum++; if (sum > 3) break; }
        while (false) { sum++; }
        do { sum++; } while (true);
        do { sum++; } while (false);
        while (!(n < 0)) { n--; if (n < 0) break; }
        while (!(n >= 10)) { n++; }
        while (!(n > 5)) { n++; }
        while (!(n <= 5)) { n--; }
        for (var j:int = 0; j < 3; j++) { if (j == 1) continue; sum += j; }
        switch (n) { case 1: sum++; break; default: break; }
        lbl: while (n > 0) { n--; continue lbl; }
        return sum;
    }
}
}
