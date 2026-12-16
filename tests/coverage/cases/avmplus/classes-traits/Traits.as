package {
    [Custom("value")]
    public class Traits extends Base implements IFace {
        public static const LIMIT:int = 10;
        private var _value:int = 0;
        protected var label:String = "x";
        internal var tag:uint = 1;
        private var secret:Number = 2.5;

        public function Traits(v:int = 0) {
            super();
            _value = v;
        }

        public function get value():int { return _value; }
        public function set value(v:int):void { _value = v; }

        private function reveal():Number { return secret; }
        public static function helper():int { return LIMIT; }

        override public function describe():String {
            return label + tag + reveal() + helper();
        }
    }
}
