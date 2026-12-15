package {
    [Managed]
    public class GenextAccessors implements IManagedFace {
        [Associable]
        private var _face:Object;

        [Managed(mode="association")]
        public var assoc:Object;

        [Managed(mode="hierarchical")]
        public var hier:Object;

        [Managed(mode="manual")]
        public var manual:Object;

        public function get face():Object {
            return _face;
        }

        public function set face(value:Object):void {
            _face = value;
        }

        [Managed]
        public function get computed():Object {
            return assoc;
        }

        [Managed]
        public function set computed(value:Object):void {
            assoc = value;
        }

        public function GenextAccessors() {
        }
    }
}
