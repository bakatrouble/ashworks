package bn {
    [Bindable] public class Priv {
        [Bindable] private var hidden:String = "h";
        [Bindable] protected function get guarded():String { return hidden; }
    }
}
