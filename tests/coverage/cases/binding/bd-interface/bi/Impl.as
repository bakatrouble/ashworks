package bi {
    [Bindable] public class Impl extends Base implements IValue {
        public var other:String = "o";
        public function get value():String { return other; }
    }
}
