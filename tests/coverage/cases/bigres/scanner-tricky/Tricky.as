package {
    /**
     * Doc comment with @param and a fake {@code <b>tag</b>} plus
     * nested * stars and a / slash.
     * @param x the input
     */
    public class Tricky {
        public var $dollar:int = 0;
        public var _under:String = "u";
        public var \u0061bcID:int = 5;
        public function tricky(a:Number, b:Number):Number {
            // line comment with */ and /* nested-looking markers and "quotes"
            /* block comment with // line marker and "string" and 'char' */
            /**/ var q1:int = 1; /**/ var q2:int = 2;
            var s1:String = "escapes: \n \t \r \\ \" \' \b \f \v \0 \x41 \u0041 \u{1F600}";
            var s2:String = 'single \'quoted\' \u00e9';
            var s3:String = "a" +
                "b";
            var n1:Number = 0X1F + 0xabcdef + 0777 + 12345678901234567890;
            var n2:Number = 1e+10 + 1E-10 + .5e2 + 5.e-2 + 0.5;
            var r2:Number = a / b / 2;
            var r3:Number = a/b;
            var re:RegExp = /a\/b/gi;
            var re2:RegExp = /x/ instanceof RegExp ? /y+/ : /z/;
            var xml:XML = <root><!-- comment --><![CDATA[raw <> text]]><?pi data?><kid a="v" b='w'>{s1}</kid></root>;
            var xml2:XML = <root xmlns:p="urn:p"><p:kid/></root>;
            var desc:String = xml..kid.@a;
            var star:String = xml.*;
            var pred:String = xml.kid.(a == "1");
            var nsTest:Object = { "class": 1, "function": 2, "var": 3 };
            var kw:int = nsTest["class"] + nsTest["function"];
            /*+CONFIG::DEBUG*/ var dbg:int = 1; /*+CONFIG::DEBUG*/
            var /*inline*/ mid:int = 3;
            var chain:Number = (a + (b * (2 - (1 / (4 + q1)))));
            var lt:int = a < b ? 1 : 2;
            var gt:int = a > b ? 1 : 2;
            var both:int = (a < b && b > 0) ? 1 : 2;
            var divAssign:Number = a;
            divAssign /= b;
            var afterRe:int = a / 2;
            var idTest:int = $dollar + \u0061bcID + q1 + q2 + mid + dbg;
            trace(s1, s2, s3, n1, n2, r2, r3, re, re2, xml, xml2, desc, star, pred, kw);
            return chain + lt + gt + both + divAssign + afterRe + idTest + xml.length();
        }
        public function divRegex(a:Object):Number {
            var x:Number = 10;
            var y:Number = x / 2 / 5;
            var z:RegExp = /a\/b/;
            var w:Number = (x) / 2;
            var v:Number = z.source.length + y + w;
            return v;
        }
    }
}
