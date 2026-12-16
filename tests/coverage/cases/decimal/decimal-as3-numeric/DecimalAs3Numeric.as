package {
    public class DecimalAs3Numeric {
        public function compute(a:Number, b:int, c:uint):Number {
            var sum:Number = a * b + c - 0.5;
            var text:String = sum.toString();
            var back:Number = Number(text);
            var asInt:int = int(back);
            var asUint:uint = uint(back);
            var mod:Number = back % 7;
            var div:Number = back / 3;
            var neg:Number = -sum;
            var tiny:Number = 1e-300;
            var huge:Number = 1e300;
            return sum + asInt + asUint + mod + div + neg + tiny + huge;
        }

        public static function main():void {
            var d:DecimalAs3Numeric = new DecimalAs3Numeric();
            trace(d.compute(1.25, 3, 4));
            trace(d.compute(-2.5, -7, 9));
        }
    }
}
