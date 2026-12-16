namespace nsx = "urn:bigres:script";
use namespace nsx;

var gnum:int = 1;
var gunc;
var gstr:String = "global";
const GCONST:int = 42;
gnum += topFn(2);
gunc = gnum * 2;

function topFn(x:int):int {
    var local:int = x + gnum;
    return local;
}

var xml:XML = <root><kid>text</kid></root>;
default xml namespace = nsx;
var desc:String = xml..kid.text();
var arr:Array = [gnum, gstr, topFn(gnum)];
for each (var v:Object in arr) { gstr += v; }
trace(gnum, gstr, desc, GCONST);
