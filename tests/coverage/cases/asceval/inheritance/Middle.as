package {
    public class Middle extends Base implements IB {
        private var x:int = 3;
        public function b():String { return "b" + p() + tag; }
        override public function a():int { return super.a() + x; }
    }
}
