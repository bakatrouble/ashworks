package {
    import flash.utils.*;
    namespace ns1 = "urn:bigres:ns1";
    public class Rich {
        public static var counter:int = 0;
        private var _value:Number = 0;
        ns1 var tagged:String = "ns";
        public function get value():Number { return _value; }
        public function set value(v:Number):void { _value = v; }
        [Bindable(event="valueChange")]
        public function ops(a:int, b:int, c:Number, s:String, o:Object):Number {
            use decimal;
            use int;
            use uint;
            use rounding half_up;
            use precision 10;
            var d1 = 1.5m;
            var d2 = 2.25m;
            var i1:int = a + b;
            var i2:int = a - b;
            var i3:int = a * b;
            var n1:Number = c / 2;
            var n2:Number = c % 3;
            var sh1:int = a << 2;
            var sh2:int = a >> 2;
            var sh3:uint = uint(a) >>> 2;
            var bit1:int = a & b;
            var bit2:int = a | b;
            var bit3:int = a ^ b;
            var u1:int = -a;
            var u2:int = ~a;
            var u3:Boolean = !false;
            var p1:int = +a;
            var cmp1:Boolean = a < b;
            var cmp2:Boolean = a <= b;
            var cmp3:Boolean = a > b;
            var cmp4:Boolean = a >= b;
            var cmp5:Boolean = a == b;
            var cmp6:Boolean = a != b;
            var cmp7:Boolean = o === null;
            var cmp8:Boolean = o !== null;
            var log1:Boolean = cmp1 && cmp2 || cmp3;
            var kin:Boolean = "x" in o;
            var kis:Boolean = o is Object;
            var kas:Object = o as Object;
            var ty:String = typeof o;
            var vd:Object = void(a);
            a++;
            ++a;
            b--;
            --b;
            var ce:int = (a, b);
            delete o.x;
            delete o.ns1::tagged;
            var dec = d1 + d2;
            var sub = d1 - d2;
            var mul = d1 * d2;
            var div = d1 / d2;
            var vec:Vector.<int> = new Vector.<int>([1, 2, 3]);
            var nestedVec:Vector.<Vector.<String>> = new Vector.<Vector.<String>>();
            var arr:Array = [1, "two", [3.0], { k: vec }];
            var obj:Object = { a: 1, b: arr, c: { d: true } };
            var re:RegExp = /ab+c/gi;
            var fx:XML = <root a="1"><child>text</child>{comment}</root>;
            var fxl:XMLList = fx.child + fx..@a + fx.*;
            default xml namespace = new Namespace("urn:bigres:fx");
            ns1::tagged = s + fxl.length;
            var sup:Object = super.toString();
            var fn:Function = function(x:int, ...rest):int { return x + rest.length; };
            var clo:int = fn(i1, i2, i3);
            var bound:Function = fn.call(null, i1);
            var applied:int = fn.apply(null, [i1]);
            function inner(x:int):int { return x * 2; }
            var inl:int = inner(i2);
            return i1 + i2 + i3 + n1 + n2 + sh1 + sh2 + sh3 + bit1 + bit2 + bit3
                + u1 + u2 + p1 + ce + clo + inl + bound.length + applied
                + Number(dec) + Number(sub) + Number(mul) + Number(div)
                + (log1 ? 1 : 0) + (kin ? 1 : 0) + vec.length + arr.length;
        }
        public function flow(n:int):int {
            var sum:int = 0;
            var i:int;
            for (i = 0; i < n; i++) { sum += i; }
            for (i = n; i >= 0; i--) { sum -= i; }
            while (sum < 100) { sum++; }
            while (sum > 0) { sum--; }
            do { sum++; } while (sum < 5);
            do { sum++; } while (sum <= 20);
            do { sum++; } while (sum >= 5);
            do { sum++; } while (sum > 5);
            do { sum++; } while (sum == 5);
            do { sum++; } while (sum != 5);
            do { sum++; } while (sum === 5);
            do { sum++; } while (sum !== 5);
            do { sum++; } while (false);
            do { sum++; } while (true);
            if (n < 1) sum += 1; else if (n > 2) sum += 2; else sum += 3;
            if (n == 0) sum++; if (n != 0) sum++; if (n === 0) sum++; if (n !== 0) sum++;
            if (n <= 0) sum++; if (n >= 0) sum++; if (n < 0) sum++; if (n > 0) sum++;
            if (!false) sum++; if (true) sum++; if (false) sum++;
            outer: for (i = 0; i < 3; i++) {
                inner: for (var j:int = 0; j < 3; j++) {
                    if (j == 1) continue outer;
                    if (j == 2) break outer;
                    if (j == 0) continue inner;
                    if (j == 0) break inner;
                }
            }
            switch (n) {
                case 0: sum += 1; break;
                case 1:
                case 2: sum += 2; break;
                default: sum += 3;
            }
            var arr:Array = [1, 2, 3];
            for each (var v:int in arr) { sum += v; }
            for (var k:String in { a: 1 }) { sum++; }
            with ({ x: 1 }) { sum += x; }
            try { throw new Error("x"); } catch (e:Error) { sum += 1; } finally { sum += 2; }
            try { sum++; } catch (e1:Error) { sum += 1; } catch (e2:TypeError) { sum += 2; }
            var t:int = n > 0 ? n : -n;
            return sum + t;
        }
        public function nums():Number {
            use decimal;
            var a:Number = 0x7fffffff;
            var bb:Number = 2147483648;
            var cc:uint = 4294967295;
            var dd:Number = 1e308;
            var ee:Number = 5e-324;
            var ff:Number = 0.1;
            var gg = 123456789012345678901234567890m;
            var hh = 1e100m;
            var jj = 010i;
            var kk = 42u;
            var ll = 3.5d;
            var mm = 0m;
            var nn = 1E-6176m;
            var pp:int = 010;
            var qq:Number = .5;
            var rr:Number = 5.;
            return a + bb + cc + dd + ee + ff + Number(gg) + Number(hh)
                + jj + kk + ll + Number(mm) + Number(nn) + pp + qq + rr;
        }
        public function assigns(a:int, o:Object):int {
            a += 1; a -= 1; a *= 2; a /= 2; a %= 2;
            a <<= 1; a >>= 1; a >>>= 1; a &= 1; a |= 1; a ^= 1;
            o.x = a; o["y"] += 1; o.ns1::tagged = a;
            var arr:Array = [0];
            arr[0] += a;
            return a + arr[0];
        }
        public function consts():int {
            const A:int = 1 + 2 * 3 - 4 / 2;
            const B:int = 1 << 4 | 2 & 3 ^ 5;
            const C:Boolean = 1 < 2 && 3 >= 3 || false;
            const D:String = "a" + "b";
            const E:Number = 1.5 % 0.4;
            const F:int = ~A + -B;
            const G:Boolean = typeof A == "number";
            const H:int = C ? A : B;
            return A + B + (C ? 1 : 0) + E + F + H + D.length;
        }
    }
    interface RichIface {
        function ifaceMethod(x:int):int;
        function get ifaceProp():int;
    }
    class RichImpl extends Rich implements RichIface {
        override public function assigns(a:int, o:Object):int { return super.assigns(a, o) + 1; }
        public function ifaceMethod(x:int):int { return x; }
        public function get ifaceProp():int { return 7; }
        public function set ifaceProp(v:int):void {}
    }
}
