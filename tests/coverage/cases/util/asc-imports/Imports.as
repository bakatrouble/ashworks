package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.EventDispatcher;
    import flash.utils.getQualifiedClassName;

    public class Imports extends Sprite {
        public function Imports() {
            var e:Event = new Event("custom");
            var d:EventDispatcher = new EventDispatcher();
            d.addEventListener("custom", function (ev:Event):void { trace(ev.type); });
            d.dispatchEvent(e);
            trace(getQualifiedClassName(e));
        }
    }
}
