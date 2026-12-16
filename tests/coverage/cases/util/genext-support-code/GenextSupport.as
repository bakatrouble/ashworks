package {
    /**
     * Managed class with an interface-declared accessor and doc comments.
     */
    [Managed]
    public class GenextSupport implements IConflict {
        /** documented backing property */
        [Managed(mode="association")]
        private var _uid:String;

        [Managed(mode="hierarchical")]
        public var first:Object;

        [Managed(mode="manual")]
        public var second:Object;

        [Managed]
        public var third:Object;

        public function get uid():String {
            return _uid;
        }

        public function set uid(value:String):void {
            _uid = value;
        }

        public function GenextSupport() {
        }
    }
}
