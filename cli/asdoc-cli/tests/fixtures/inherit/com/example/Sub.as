package com.example
{
    /**
     * Sub class doc.
     * @inheritDoc
     */
    public class Sub extends Base
    {
        /**
         * Sub method.
         * @inheritDoc
         */
        override public function m(x:int):String { return ""; }

        /** @inheritDoc */
        override public function get g():String { return ""; }

        /** @inheritDoc */
        override public function set g(v:String):void {}

        /**
         * Own doc.
         * @inheritDoc
         */
        public function extra(y:int):void {}
    }
}
