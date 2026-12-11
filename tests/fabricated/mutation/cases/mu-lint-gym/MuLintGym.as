package {
import flash.utils.getTimer;
public class MuLintGym {
    public namespace NS1;
    NS1 var nsv:String = "q";
    private var vec:Vector.<int> = new <int>[1, 2, 3];
    private var doc:XML = <r><i id="1">t</i><e/></r>;
    [Deprecated(message="old", replacement="go")]
    public function old():String { return "o"; }
    public function MuLintGym() { super(); }
    public function go(n:int, ...rest):String {
        var s:String = "v";
        var dup:int = 1;
        var dup:int = dup + 1;
        go;
        var dyn:Object = {};
        delete dyn.x;
        var p:* = (s);
        var pl:* = (1, 2);
        var q:* = (((1)));
        var ee:XML = <r/>;
        var w:int = 0;
        while (w < 3) { w++; if (w == 2) { continue; } }
        do { w--; } while (w > 0);
        for each (var r in rest) { s += r; }
        try { throw new Error("x"); } catch (e:Error) { s += e.message; } finally { s += "!"; }
        var f:XMLList = doc..i.(@id == "1");
        var g:* = doc.*;
        default xml namespace = new Namespace("http://x/y");
        var h:QName = new QName("a");
        var qi:* = NS1::nsv;
        with (this) { s += "w"; }
        label1: for (var i:int = 0; i < 2; i++) { if (i) { continue label1; } break; }
        ;
        var box:Object = 5;
        var u:* = -n;
        var v:* = n++;
        var t:* = (n > 0) ? "y" : "n";
        var bin:* = (n + 1) * (n - 1) / 2 % 3;
        var cmp:* = (n === 1) && (n !== 2) || !(n < 0);
        var bits:* = (n << 1) | (n >> 1) | (n >>> 1) ^ n;
        var inst:* = (this is MuLintGym);
        var coer:* = n as int;
        var sup:* = super.toString();
        var re:RegExp = /ab+c/gi;
        var tm:Number = getTimer();
        s += ("lit").length + [1,2][0] + {a:1}.a;
        old();
        include "frag.as";
        use namespace NS1;
        s += nsv;
        return s + dup + p + pl + q + ee + w + f + g + h + qi + u + v + t + bin + cmp + bits + inst + coer + sup + vec + re.source + tm + box;
    }
}
}
