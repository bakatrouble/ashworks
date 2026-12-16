/** Package-level description for the example package. */
package com.example
{
    /**
     * A widget thing.
     * @see com.example.Widgetable
     * @since 1.0
     */
    public final class Widget extends com.example.Base implements com.example.Widgetable
    {
        /** The title. */
        public var title:String;

        /** No access modifier (internal by default). */
        var plain:int;

        /** Hidden state. */
        private var secret:int;

        /** Multiplied bindings. */
        public var a:int, b:int = 5;

        /** The maximum count. */
        public static const MAX:int = 1;

        /** Label @return the shown text */
        public function get label():String { return title; }

        public function set label(v:String):void {}

        /** Creates a widget.
         * @param label the label text
         */
        public function Widget(label:String, count:int = 5) {}

        /** Do it.
         * @param n the count
         * @return the total
         */
        public function doIt(n:int, rest:String = "hi", ...more):int { return n; }

        /** Helper for subclasses. */
        protected function helper():void {}

        /** @private */
        public function sneaky():void {}

        /** Bound value. */
        [Bindable]
        public var bound:String = "hello";
    }

    /** An interface. */
    public interface Widgetable extends com.example.BaseIface
    {
        /** Render it. */
        function render():void;
    }

    /** Top-level function. */
    public function topFunc(x:int):void {}

    /** Top-level variable. */
    public var topVar:int;
}
