package lib {
    [Bindable]
    public class Bindable {
        public var a:String = "a";
        [Bindable] public var b:int = 1;
        private var _c:String = "c";
        [Bindable] public function get c():String { return _c; }
        public function set c(v:String):void { _c = v; }
    }
}
