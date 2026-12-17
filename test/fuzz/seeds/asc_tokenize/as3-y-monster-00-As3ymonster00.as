package {
import flash.display.Sprite;
public class As3ymonster00 extends Sprite {
public function As3ymonster00() {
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
function inner2(...r2:Array):int { return r2.length; } n += inner2(1, 2, 3, 4);
for each (var xv:XML in x.b) { n += xv.text().length(); }
n += Math.round(b * 10) + Math.ceil(1.1) + Math.abs(-3);
switch (s) { case "hi": n += 1; break; case "hi!": n += 2; break; default: n += 4; }
outer: for (var i2:int = 0; i2 < 3; i2++) { for (var j:int = 0; j < 3; j++) { if (j > i2) continue outer; n++; } }
var swv:int = a % 4; switch (swv) { case 0: n += 1; break; case 1: case 2: n += 2; break; default: n += 3; }
var fn2:Function = dbl; n += fn2(21);
n += parseInt("17") + parseFloat("2.5");
var re2:RegExp = new RegExp("b+", "g"); var mm2:Object = re2.exec("abb"); n += (mm2 == null) ? 0 : 1;
var i3:int = ++a + --b + a++ + b--; n += i3;
var nan2:Boolean = isNaN(b / 0); n += nan2 ? 1 : 0;
var cond:Boolean = !(a == b) && ~(a) != 0; n += cond ? 1 : 0;
(function(z:int):void { n += z; })(9);
n = (a > 0) ? ((b > 0) ? 10 : 20) : 30;
n += (typeof s == "string") ? 1 : 0; n += (typeof t == "undefined") ? 1 : 0;
var oo:Object = new Object(); oo.k = new Array(1, 2); n += oo.k.length;
var vv2:Vector.<Number> = new Vector.<Number>(); vv2.push(b); n += vv2[0];
var xl:XMLList = new XMLList("<a>1</a><a>2</a>"); n += xl.length();
var dt:Date = new Date(); n += (dt.getTime() > 0) ? 1 : 0;
var del3:Boolean = delete o.p; n += del3 ? 1 : 0;
var s2:String = "a,b,c"; var parts:Array = s2.split(","); n += parts.join("|").length;
var dv:Number = 7 / 2; var md2:int = 7 % 3; n += dv + md2;
try { try { throw 7; } catch (ei:int) { n += ei; } } catch (eo:*) { n += 1; }
var af2:Function = function named2(z:int):int { return z + 1; }; n += af2(1);
var o2:Object = {x: a, y: [1, {z: 2}]}; n += o2.y[1].z; for (var kk:String in o2) { n += kk.length; }
var ix:int = arr.indexOf(2); n += ix;
var hx:int = 0x10 + 0x20; n += hx;
n = int(b); b = Number(s.length); s = String(a); var bl:Boolean = Boolean(a);
try { var tv:int = int("x"); n += tv; } catch (er2:Error) { n -= 1; }
v.push(a); v.push(4); n = v.indexOf(4); v.splice(0, 1);
n += (sp is Sprite) ? 1 : 0; n += (sp as Sprite != null) ? 1 : 0;
for (var i:int = 0; i < 4; i++) { n += i; if (i == 2) break; }
try { throw new Error("e" + n); } catch (er:Error) { n += 100; } finally { n += 1000; }
var ex2:Number = 2e3 + 1E-2; n += ex2;
var up:String = s.toUpperCase(); var lo2:String = up.toLowerCase(); n += lo2.length;
var dd:Date = new Date(2021, 11, 30, 23, 59, 59); n += dd.getHours();
var sl:Array = arr.slice(0, 2); n += sl.length;
var at:XMLList = x.b.@id; n += at.length();
with (o) { n += p; }
n += (this.x + this.y) > 0 ? 0 : 1;
n += arguments.length;
t = null; n += (t == null) ? 1 : 0;
a += 2; b *= a; n = a % 3; a <<= 1; a >>>= 1; a ^= b;
with (o) { n += p; }
var mx:Number = Math.max(a, b, 9); var mn:Number = Math.min(a, b, -9); n += mx + mn;
re.lastIndex = 2; n += re.lastIndex;
var ag2:int = arguments.length; n += ag2;
var vv:Vector.<String> = new Vector.<String>(); vv.push("a"); n += vv.length;
o.r = a; delete o.q; n = ("p" in o) ? 1 : 0;
var rp:String = "abc".replace(/b/, "B"); n += rp.length;
var st:String = x.toXMLString(); n += st.length;
n += Math.abs(-a) + Math.ceil(b) + Math.floor(b) + Math.pow(2, 3);
n = (a, b, 42); var c2:int = (a > 1 && b < 9) || (s == "hi") ? 5 : 6; n += c2;
var q:int = 0; while (q < 3) { q++; if (q == 2) continue; } n += q;
if (a > b) { n = 1; } else if (a < b) { n = 2; } else { n = 3; }
var qn:QName = new QName("n"); n += (qn.localName == "n") ? 1 : 0;
function dbl(z:int):int { return z * 2; } n += dbl(a);
for (var k:String in o) { n += k.length; }
var al:XMLList = x.*; n += al.length();
var xx:XML = new XML("<r/>"); n += xx.children().length();
var inf2:Boolean = !isFinite(1 / 0); n += inf2 ? 1 : 0;
var ch2:String = String.fromCharCode(65, 66); n += ch2.length;
var bw2:int = (a & 6) | (a ^ 3); n += bw2;
for each (var e:int in arr) { n += e; }
delete x.b[0]; x.c = "nv"; n += x.c.length();
var isnt2:Boolean = (o is Object) && !(o is String); n += isnt2 ? 1 : 0;
var vvs:String = v.join(","); n += vvs.length;
s += "!"; s = s.split("i").join("-"); n = s.charCodeAt(0);
re.lastIndex = 0; var m:Object = re.exec("aaab"); n = (m == null) ? 0 : m[0].length;
switch (a % 3) { case 0: n += 1; break; case 1: case 2: n += 2; break; }
n = x.b.length(); n = x..b.length(); n = x.b.(text() == "t1").length();
var ins:Boolean = (2 in arr); n += ins ? 1 : 0;
var nl:Namespace = new Namespace("http://e/z"); n += 1;
var cl:Function = function(p1:int, ...r:Array):int { var tt:int = p1; for each (var ri:int in r) tt += ri; return tt; }; n += cl(1, 2, 3);
delete x.b[1]; n += x.b.length();
var nm2:String = x.name().localName; n += nm2.length;
var sh2:int = a << 2 >> 1 >>> 1; n += sh2;
var arr2:Array = arr.concat([9, 8]); n += arr2.length;
var oc2:int = 010 + 020; n += oc2;
function rec(z:int):int { if (z <= 0) return 0; return z + rec(z - 1); } n += rec(4);
var u2:* = void 0; n += (u2 === undefined) ? 1 : 0;
var w2:int = 0; do { w2++; } while (w2 < 2); n += w2;
var jn:String = arr.join("|"); n += jn.length;
var sp2:Array = "a1b2c3".split(/\d/); n += sp2.length;
var iife:int = (function():int { return 42; })(); n += iife;
var stx:String = "x" + a + "y" + b; n += stx.length;
o.deep = {z: [1, 2, {w: 3}]}; n += o.deep.z[2].w;
var x2:XML = new XML("<r><i>5</i></r>"); n += x2.i.text().length();
var cm2:int = (a, b, 7); n += cm2;
var er2:Error = new Error("m", 5); n += er2.errorID;
n = d.getFullYear() + d.getMonth(); b = Math.max(a, b) + Math.floor(1.9);
x.appendChild(<e>9</e>); n += x.e.length();
var sq:Number = Math.sqrt(16); n += sq;
label1: { n += 1; if (a > 100) break label1; n += 2; }
var asv2:Object = o as Object; n += (asv2 != null) ? 1 : 0;
trace(a + b + s + n);
}
}
}
