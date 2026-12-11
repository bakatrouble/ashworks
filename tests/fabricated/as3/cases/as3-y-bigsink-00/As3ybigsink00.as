package {
import flash.display.Sprite;
public class As3ybigsink00 extends Sprite {
public function As3ybigsink00() {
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
var isnt2:Boolean = (o is Object) && !(o is String); n += isnt2 ? 1 : 0;
var swv:int = a % 4; switch (swv) { case 0: n += 1; break; case 1: case 2: n += 2; break; default: n += 3; }
var q:int = 0; while (q < 3) { q++; if (q == 2) continue; } n += q;
for each (var xv:XML in x.b) { n += xv.text().length(); }
n += Math.abs(-a) + Math.ceil(b) + Math.floor(b) + Math.pow(2, 3);
n = int(b); b = Number(s.length); s = String(a); var bl:Boolean = Boolean(a);
var arr2:Array = arr.concat([9, 8]); n += arr2.length;
with (o) { n += p; }
s += "!"; s = s.split("i").join("-"); n = s.charCodeAt(0);
var inf2:Boolean = !isFinite(1 / 0); n += inf2 ? 1 : 0;
var sp2:Array = "a1b2c3".split(/\d/); n += sp2.length;
if (a > b) { n = 1; } else if (a < b) { n = 2; } else { n = 3; }
function inner1(p:int = 7):int { return p * 2; } n += inner1();
var af2:Function = function named2(z:int):int { return z + 1; }; n += af2(1);
var vv2:Vector.<Number> = new Vector.<Number>(); vv2.push(b); n += vv2[0];
var u2:* = void 0; n += (u2 === undefined) ? 1 : 0;
var nl:Namespace = new Namespace("http://e/z"); n += 1;
try { throw new Error("e" + n); } catch (er:Error) { n += 100; } finally { n += 1000; }
var asv2:Object = o as Object; n += (asv2 != null) ? 1 : 0;
var dv:Number = 7 / 2; var md2:int = 7 % 3; n += dv + md2;
o.r = a; delete o.q; n = ("p" in o) ? 1 : 0;
var x2:XML = new XML("<r><i>5</i></r>"); n += x2.i.text().length();
var sl:Array = arr.slice(0, 2); n += sl.length;
var iife:int = (function():int { return 42; })(); n += iife;
var cm2:int = (a, b, 7); n += cm2;
n += (sp is Sprite) ? 1 : 0; n += (sp as Sprite != null) ? 1 : 0;
t = null; n += (t == null) ? 1 : 0;
with (o) { n += p; }
n += parseInt("17") + parseFloat("2.5");
var bw2:int = (a & 6) | (a ^ 3); n += bw2;
var up:String = s.toUpperCase(); var lo2:String = up.toLowerCase(); n += lo2.length;
var o2:Object = {x: a, y: [1, {z: 2}]}; n += o2.y[1].z; for (var kk:String in o2) { n += kk.length; }
var oo:Object = new Object(); oo.k = new Array(1, 2); n += oo.k.length;
re.lastIndex = 0; var m:Object = re.exec("aaab"); n = (m == null) ? 0 : m[0].length;
switch (s) { case "hi": n += 1; break; case "hi!": n += 2; break; default: n += 4; }
var dt:Date = new Date(); n += (dt.getTime() > 0) ? 1 : 0;
var fn2:Function = dbl; n += fn2(21);
var dd:Date = new Date(2021, 11, 30, 23, 59, 59); n += dd.getHours();
arr.push(a); arr.pop(); arr.splice(0, 1); arr.sort(); n = arr.length;
n = (a, b, 42); var c2:int = (a > 1 && b < 9) || (s == "hi") ? 5 : 6; n += c2;
var cond:Boolean = !(a == b) && ~(a) != 0; n += cond ? 1 : 0;
n += (this.x + this.y) > 0 ? 0 : 1;
function dbl(z:int):int { return z * 2; } n += dbl(a);
var al:XMLList = x.*; n += al.length();
var oc2:int = 010 + 020; n += oc2;
try { var tv:int = int("x"); n += tv; } catch (er2:Error) { n -= 1; }
n += (typeof s == "string") ? 1 : 0; n += (typeof t == "undefined") ? 1 : 0;
var s2:String = "a,b,c"; var parts:Array = s2.split(","); n += parts.join("|").length;
delete x.b[1]; n += x.b.length();
var ex2:Number = 2e3 + 1E-2; n += ex2;
n += Math.round(b * 10) + Math.ceil(1.1) + Math.abs(-3);
var nan2:Boolean = isNaN(b / 0); n += nan2 ? 1 : 0;
var rp:String = "abc".replace(/b/, "B"); n += rp.length;
var del3:Boolean = delete o.p; n += del3 ? 1 : 0;
switch (a % 3) { case 0: n += 1; break; case 1: case 2: n += 2; break; }
re.lastIndex = 2; n += re.lastIndex;
var jn:String = arr.join("|"); n += jn.length;
var nm2:String = x.name().localName; n += nm2.length;
var st:String = x.toXMLString(); n += st.length;
var vv:Vector.<String> = new Vector.<String>(); vv.push("a"); n += vv.length;
trace(a + b + s + n);
}
}
}
