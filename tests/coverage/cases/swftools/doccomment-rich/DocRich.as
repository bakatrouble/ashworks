package richdoc {
    /**
     * Class &lt;doc&gt; with "quotes" and 'apostrophes' & ampersands.
     * @private
     * @internal
     * @mxmlc
     * @langversion 3.0
     * @playerversion Flash 10
     * @see richdoc.DocRich
     * @param first one
     * @return the value
     */
    [Bindable]
    [Event(name="change", type="flash.events.Event")]
    [Style(name="color", type="uint")]
    [Effect(name="fade", event="fadeIn")]
    [SkinStates("up,down,over")]
    [Deprecated(message="old")]
    [Exclude]
    [DefaultProperty("label")]
    public class DocRich {
        /** field with xml chars */
        public var text:String = "<a>&\"'";
        /** number field */
        public var n:Number = 12.5;
        /** null field */
        public var z:* = null;
        private var hidden:int = 3;
        /**
         * Method doc.
         * @param items vector items
         * @return result
         */
        public function compute(items:Vector.<int>):Vector.<int> {
            if (items.length > 0) { return items; }
            return null;
        }
    }
}
