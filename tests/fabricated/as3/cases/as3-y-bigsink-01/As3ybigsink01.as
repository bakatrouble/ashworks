package {
import flash.display.Sprite;
public class As3ybigsink01 extends Sprite {
public function As3ybigsink01() {
var a:int = 3;
var b:Number = 1.5;
var s:String = "hi";
var o:Object = {p: 1, q: "x"};
var arr:Array = [3, 1, 2];
var v:Vector.<int> = new Vector.<int>();
var x:XML = <a><b id="1">t1</b><b id="2">t2</b></a>;
var re:RegExp = /a+/g;
var d:Date = new Date(2020, 0, 1);
var n:int = 0;
var t:* = undefined;
var sp:Sprite = this;
var s2:String = "a,b,c"; var parts:Array = s2.split(","); n += parts.join("|").length;
var asv2:Object = o as Object; n += (asv2 != null) ? 1 : 0;
var ix:int = arr.indexOf(2); n += ix;
var cl:Function = function(p1:int, ...r:Array):int { var tt:int = p1; for each (var ri:int in r) tt += ri; return tt; }; n += cl(1, 2, 3);
var o2:Object = {x: a, y: [1, {z: 2}]}; n += o2.y[1].z; for (var kk:String in o2) { n += kk.length; }
switch (s) { case "hi": n += 1; break; case "hi!": n += 2; break; default: n += 4; }
var mx:Number = Math.max(a, b, 9); var mn:Number = Math.min(a, b, -9); n += mx + mn;
(function(z:int):void { n += z; })(9);
var ch2:String = String.fromCharCode(65, 66); n += ch2.length;
re.lastIndex = 2; n += re.lastIndex;
for each (var xv:XML in x.b) { n += xv.text().length(); }
var er2:Error = new Error("m", 5); n += er2.errorID;
n = (a > 0) ? ((b > 0) ? 10 : 20) : 30;
for (var k:String in o) { n += k.length; }
n += (this.x + this.y) > 0 ? 0 : 1;
var ex2:Number = 2e3 + 1E-2; n += ex2;
n += Math.abs(-a) + Math.ceil(b) + Math.floor(b) + Math.pow(2, 3);
function dbl(z:int):int { return z * 2; } n += dbl(a);
var u2:* = void 0; n += (u2 === undefined) ? 1 : 0;
n += arguments.length;
var hx:int = 0x10 + 0x20; n += hx;
with (o) { n += p; }
var xl:XMLList = new XMLList("<a>1</a><a>2</a>"); n += xl.length();
a += 2; b *= a; n = a % 3; a <<= 1; a >>>= 1; a ^= b;
n += Math.round(b * 10) + Math.ceil(1.1) + Math.abs(-3);
var sp2:Array = "a1b2c3".split(/\d/); n += sp2.length;
var oc2:int = 010 + 020; n += oc2;
outer: for (var i2:int = 0; i2 < 3; i2++) { for (var j:int = 0; j < 3; j++) { if (j > i2) continue outer; n++; } }
t = null; n += (t == null) ? 1 : 0;
function inner2(...r2:Array):int { return r2.length; } n += inner2(1, 2, 3, 4);
switch (a % 3) { case 0: n += 1; break; case 1: case 2: n += 2; break; }
var nan2:Boolean = isNaN(b / 0); n += nan2 ? 1 : 0;
var sq:Number = Math.sqrt(16); n += sq;
var bw2:int = (a & 6) | (a ^ 3); n += bw2;
var sl:Array = arr.slice(0, 2); n += sl.length;
var vv2:Vector.<Number> = new Vector.<Number>(); vv2.push(b); n += vv2[0];
s += "!"; s = s.split("i").join("-"); n = s.charCodeAt(0);
var af2:Function = function named2(z:int):int { return z + 1; }; n += af2(1);
var sh2:int = a << 2 >> 1 >>> 1; n += sh2;
var cm2:int = (a, b, 7); n += cm2;
o.r = a; delete o.q; n = ("p" in o) ? 1 : 0;
for each (var e:int in arr) { n += e; }
var fn2:Function = dbl; n += fn2(21);
n = x.b.length(); n = x..b.length(); n = x.b.(text() == "t1").length();
re.lastIndex = 0; var m:Object = re.exec("aaab"); n = (m == null) ? 0 : m[0].length;
var at:XMLList = x.b.@id; n += at.length();
var st:String = x.toXMLString(); n += st.length;
var al:XMLList = x.*; n += al.length();
label1: { n += 1; if (a > 100) break label1; n += 2; }
var re2:RegExp = new RegExp("b+", "g"); var mm2:Object = re2.exec("abb"); n += (mm2 == null) ? 0 : 1;
var iife:int = (function():int { return 42; })(); n += iife;
var ag2:int = arguments.length; n += ag2;
var w2:int = 0; do { w2++; } while (w2 < 2); n += w2;
var vvs:String = v.join(","); n += vvs.length;
var rp:String = "abc".replace(/b/, "B"); n += rp.length;
var ins:Boolean = (2 in arr); n += ins ? 1 : 0;
var cond:Boolean = !(a == b) && ~(a) != 0; n += cond ? 1 : 0;
if (a > b) { n = 1; } else if (a < b) { n = 2; } else { n = 3; }
arr.reverse(); n += arr[0];
n += (typeof s == "string") ? 1 : 0; n += (typeof t == "undefined") ? 1 : 0;
trace(a + b + s + n);
}
}
}
