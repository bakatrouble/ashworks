package widgets
{
    import mx.core.UIComponent;
    import flash.events.Event;

    [Style(name="widgetTintColor", type="uint", format="Color", inherit="no")]
    [Event(name="ready", type="flash.events.Event")]
    public class FancyButton extends UIComponent
    {
        [Embed(source="../assets/pixel.png")]
        public static var Pixel:Class;

        [Bindable]
        public var label:String = "OK";

        private var _accent:uint = 0x336699;

        public function FancyButton()
        {
            addEventListener(Event.ADDED_TO_STAGE, onAdded);
        }
        private function onAdded(e:Event):void
        {
            dispatchEvent(new Event("ready"));
        }
        public function set widgetTintColor(v:uint):void { _accent = v; }
        public function get widgetTintColor():uint { return _accent; }
    }
}
