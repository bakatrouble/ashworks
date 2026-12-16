package com.example
{
    /** Base class doc. */
    public class Base
    {
        /** Base field. */
        public var f:int;

        /** Base method.
         * @param x the x
         * @return base result
         */
        public function m(x:int):String { return ""; }

        /** Base getter. */
        public function get g():String { return ""; }
        public function set g(v:String):void {}

        /** Hidden base. @private */
        public function h():void {}
    }
}
