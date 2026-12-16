package
{
    import mx.core.UIComponent;

    public class MyComp extends UIComponent
    {
        private var _label:String;
        [Bindable] public function get label():String { return _label; }
        public function set label(value:String):void { _label = value; }
        [Bindable] public var amount:Number;
        [Bindable] public var flag:Boolean;
        public function MyComp() { super(); }
    }
}
